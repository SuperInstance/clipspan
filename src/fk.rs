//! Forward kinematics over a chain, in interval arithmetic.
//!
//! `SPEC.md` §7 fixes the recursion. Two paths exist and the report says
//! which one ran:
//!
//! * `ChainMode::Interval` — every rotation is an interval matrix built from
//!   the trigonometric enclosures of `trig`, composed with `interval-core`;
//! * `ChainMode::Exact` — every rotation on the chain is an exact rational
//!   rotation (`exact`), composed with `rational-rotations`, and the
//!   position is accumulated exactly and rounded outward once at the end.
//!
//! The exact path is chosen only when every band on the chain is zero and
//! every rotation angle in the declared frame range is a point multiple of
//! 180 in angle Q units. That is rare on real data, and `RESULTS-L5.md`
//! says so.

use bvh_canon::Bvh;
use fidelity_cert::Rational;
use interval_core::Interval;
use pose_band_cert::profile::decimal_to_rational;
use pose_band_cert::{FrameRange, Unit};
use rational_rotations::{Rational as RRational, Rot3};

use crate::bands::AngleBands;
use crate::chain::Chain;
use crate::error::ClipError;
use crate::exact::{axis_rotation, floor_ceil, from_fidelity, is_exact, rot3_matrix};
use crate::qarith::{mul_shr, point, pow2, widen};
use crate::rot::IMat3;
use crate::trig::{sin_cos, MAX_ANGLE_Q};

/// The declared formats a chain is propagated with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// The frames the clipspan covers.
    pub frames: FrameRange,
    /// The unit every position, offset and scale column is read in.
    pub pos_unit: Unit,
    /// The unit every rotation column is read in.
    pub rot_unit: Unit,
}

impl Spec {
    /// The fixed-point width of a position value.
    pub const fn pos_bits(&self) -> u8 {
        self.pos_unit.frac_bits()
    }

    /// The fixed-point width of an angle.
    pub const fn rot_bits(&self) -> u8 {
        self.rot_unit.frac_bits()
    }

    /// How many frames the spec covers.
    pub const fn len(&self) -> u64 {
        self.frames.len()
    }

    /// Whether the spec covers no frame. Always false for a declared range.
    pub const fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

/// Which composition path a chain took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChainMode {
    /// Every rotation was an exact rational rotation.
    Exact,
    /// Every rotation was an interval matrix.
    Interval,
}

impl ChainMode {
    /// A stable name, used in reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            ChainMode::Exact => "exact",
            ChainMode::Interval => "interval",
        }
    }
}

/// What the enclosure cost, measured rather than argued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnclosureCost {
    /// The widest source enclosure over every column and frame read, in the
    /// column's own Q units.
    pub source_width_q: i128,
    /// The widest band margin applied to an angle, in angle Q units.
    pub band_margin_q: i128,
    /// How many column readings were taken.
    pub readings: u64,
}

/// The frame whose end-effector box is widest, and its per-axis widths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Widest {
    /// The frame.
    pub frame: u64,
    /// The box's width on each axis, in position Q units.
    pub widths: [i128; 3],
}

/// The certified boxes of one chain over one frame range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainBoxes {
    /// The frames the boxes cover.
    pub frames: FrameRange,
    /// One box per frame, in frame order, at `2^pos_bits`.
    pub boxes: Vec<[Interval; 3]>,
    /// The hull over every frame, per axis: the clipspan.
    pub span: [Interval; 3],
    /// Which composition path ran.
    pub mode: ChainMode,
    /// What the enclosure cost.
    pub cost: EnclosureCost,
    /// The widest frame, if any frame was read.
    pub widest: Option<Widest>,
}

impl ChainBoxes {
    /// The box of one frame, if it is in range.
    pub fn at(&self, frame: u64) -> Option<&[Interval; 3]> {
        if !self.frames.contains(frame) {
            return None;
        }
        self.boxes.get((frame - self.frames.lo) as usize)
    }

    /// The median per-axis width over the frames, in position Q units.
    pub fn median_widths(&self) -> [i128; 3] {
        let mut out = [0_i128; 3];
        if self.boxes.is_empty() {
            return out;
        }
        for axis in 0..3 {
            let mut widths: Vec<i128> = self
                .boxes
                .iter()
                .map(|b| b[axis].high.saturating_sub(b[axis].low))
                .collect();
            widths.sort_unstable();
            out[axis] = widths[widths.len() / 2];
        }
        out
    }

    /// The clipspan's width on each axis, in position Q units.
    pub fn span_widths(&self) -> [i128; 3] {
        [
            self.span[0].high.saturating_sub(self.span[0].low),
            self.span[1].high.saturating_sub(self.span[1].low),
            self.span[2].high.saturating_sub(self.span[2].low),
        ]
    }
}

fn column_exact(bvh: &Bvh, width: usize, frame: u64, column: usize) -> Result<Rational, ClipError> {
    let index = (frame as usize)
        .checked_mul(width)
        .and_then(|v| v.checked_add(column))
        .ok_or(ClipError::Overflow)?;
    let value = bvh
        .motion
        .values
        .get(index)
        .ok_or(ClipError::BadFrameRange)?;
    Ok(decimal_to_rational(value)?)
}

fn column_enclosure(
    bvh: &Bvh,
    width: usize,
    frame: u64,
    column: usize,
    bits: u8,
) -> Result<Interval, ClipError> {
    let exact = column_exact(bvh, width, frame, column)?;
    Ok(pose_band_cert::stream::enclosure(&exact, bits)?)
}

impl EnclosureCost {
    fn new() -> Self {
        EnclosureCost {
            source_width_q: 0,
            band_margin_q: 0,
            readings: 0,
        }
    }

    fn observe(&mut self, enclosure: Interval) {
        if enclosure.is_empty() {
            return;
        }
        let width = enclosure.high.saturating_sub(enclosure.low);
        if width > self.source_width_q {
            self.source_width_q = width;
        }
        self.readings += 1;
    }
}

/// The certified angle set of one rotation column at one frame: the
/// enclosure of the file's value, widened by the declared band.
fn angle_interval(
    bvh: &Bvh,
    width: usize,
    frame: u64,
    column: usize,
    bands: &AngleBands,
    rot_bits: u8,
    cost: &mut EnclosureCost,
) -> Result<Interval, ClipError> {
    let enclosure = column_enclosure(bvh, width, frame, column, rot_bits)?;
    cost.observe(enclosure);
    let band = bands
        .lookup(column, frame)
        .ok_or(ClipError::Uncovered { column, frame })?;
    let eps_q = band.eps_q()?;
    let margin = eps_q.ceil();
    if margin > MAX_ANGLE_Q {
        return Err(ClipError::AngleRange);
    }
    if margin > cost.band_margin_q {
        cost.band_margin_q = margin;
    }
    widen(enclosure, margin)
}

fn frame_interval(
    bvh: &Bvh,
    width: usize,
    frame: u64,
    chain: &Chain,
    bands: &AngleBands,
    spec: &Spec,
    cost: &mut EnclosureCost,
) -> Result<[Interval; 3], ClipError> {
    let pos_bits = u32::from(spec.pos_bits());
    let rot_bits = spec.rot_bits();
    let one_pos = point(pow2(pos_bits)?)?;

    let mut r_w = IMat3::identity()?;
    let mut s_w = [one_pos; 3];
    let mut p_w = [point(0)?; 3];

    for (index, link) in chain.links.iter().enumerate() {
        let mut t = [point(0)?; 3];
        for (axis, slot) in t.iter_mut().enumerate() {
            let mut value = pose_band_cert::stream::enclosure(&link.offset[axis], spec.pos_bits())?;
            if let Some(column) = link.position[axis] {
                let enclosure = column_enclosure(bvh, width, frame, column, spec.pos_bits())?;
                cost.observe(enclosure);
                value = value.add(enclosure)?;
            }
            *slot = value;
        }

        let mut s_l = [one_pos; 3];
        for (axis, slot) in s_l.iter_mut().enumerate() {
            if let Some(column) = link.scale[axis] {
                let enclosure = column_enclosure(bvh, width, frame, column, spec.pos_bits())?;
                cost.observe(enclosure);
                *slot = enclosure;
            }
        }

        let mut r_l = IMat3::identity()?;
        for (axis, column) in &link.rotation {
            let angle = angle_interval(bvh, width, frame, *column, bands, rot_bits, cost)?;
            let (sin, cos) = sin_cos(angle, rot_bits)?;
            r_l = r_l.compose(&IMat3::about(*axis, cos, sin)?)?;
        }

        if index == 0 {
            p_w = t;
            r_w = r_l;
            s_w = s_l;
        } else {
            let mut scaled = [point(0)?; 3];
            for axis in 0..3 {
                scaled[axis] = mul_shr(s_w[axis], t[axis], pos_bits)?;
            }
            let moved = r_w.apply(&scaled)?;
            for axis in 0..3 {
                p_w[axis] = p_w[axis].add(moved[axis])?;
            }
            r_w = r_w.compose(&r_l)?;
            for axis in 0..3 {
                s_w[axis] = mul_shr(s_w[axis], s_l[axis], pos_bits)?;
            }
        }
    }
    Ok(p_w)
}

fn frame_exact(
    bvh: &Bvh,
    width: usize,
    frame: u64,
    chain: &Chain,
    spec: &Spec,
) -> Result<[Interval; 3], ClipError> {
    let rot_bits = spec.rot_bits();
    let mut r_w = Rot3::identity();
    let mut r_w_m = rot3_matrix(&r_w)?;
    let mut s_w = [RRational::one(); 3];
    let mut p_w = [RRational::zero(); 3];

    for (index, link) in chain.links.iter().enumerate() {
        let mut t = [RRational::zero(); 3];
        for (axis, slot) in t.iter_mut().enumerate() {
            let mut value = from_fidelity(&link.offset[axis])?;
            if let Some(column) = link.position[axis] {
                let exact = column_exact(bvh, width, frame, column)?;
                value = value
                    .add(from_fidelity(&exact)?)
                    .ok_or(ClipError::Overflow)?;
            }
            *slot = value;
        }

        let mut s_l = [RRational::one(); 3];
        for (axis, slot) in s_l.iter_mut().enumerate() {
            if let Some(column) = link.scale[axis] {
                let exact = column_exact(bvh, width, frame, column)?;
                *slot = from_fidelity(&exact)?;
            }
        }

        let mut r_l = Rot3::identity();
        for (axis, column) in &link.rotation {
            let enclosure = column_enclosure(bvh, width, frame, *column, rot_bits)?;
            let rotation = axis_rotation(*axis, enclosure.low, enclosure.high, rot_bits)?
                .ok_or(ClipError::Overflow)?;
            r_l = r_l.compose_checked(rotation).ok_or(ClipError::Overflow)?;
        }

        if index == 0 {
            p_w = t;
            r_w = r_l;
            r_w_m = rot3_matrix(&r_w)?;
            s_w = s_l;
        } else {
            let mut scaled = [RRational::zero(); 3];
            for axis in 0..3 {
                scaled[axis] = s_w[axis].mul(t[axis]).ok_or(ClipError::Overflow)?;
            }
            for (axis, slot) in p_w.iter_mut().enumerate() {
                let mut acc = RRational::zero();
                for k in 0..3 {
                    acc = acc
                        .add(r_w_m[axis][k].mul(scaled[k]).ok_or(ClipError::Overflow)?)
                        .ok_or(ClipError::Overflow)?;
                }
                *slot = slot.add(acc).ok_or(ClipError::Overflow)?;
            }
            r_w = r_w.compose_checked(r_l).ok_or(ClipError::Overflow)?;
            r_w_m = rot3_matrix(&r_w)?;
            for axis in 0..3 {
                s_w[axis] = s_w[axis].mul(s_l[axis]).ok_or(ClipError::Overflow)?;
            }
        }
    }

    let scale = pow2(u32::from(spec.pos_bits()))?;
    let mut out = [point(0)?; 3];
    for (axis, slot) in out.iter_mut().enumerate() {
        let scaled = p_w[axis]
            .mul(RRational::int(scale))
            .ok_or(ClipError::Overflow)?;
        let (low, high) = floor_ceil(&scaled);
        *slot = Interval::new(low, high).map_err(|_| ClipError::Overflow)?;
    }
    Ok(out)
}

/// The first `(column, frame)` on the chain that no band governs.
pub fn coverage_gap(chain: &Chain, bands: &AngleBands, frames: FrameRange) -> Option<(usize, u64)> {
    for column in chain.rotation_columns() {
        let mut frame = frames.lo;
        while frame < frames.hi {
            match bands.lookup(column, frame) {
                None => return Some((column, frame)),
                Some(band) => frame = band.frames.hi,
            }
        }
    }
    None
}

fn decide_mode(
    bvh: &Bvh,
    width: usize,
    chain: &Chain,
    bands: &AngleBands,
    spec: &Spec,
) -> Result<ChainMode, ClipError> {
    for band in bands.set.bands() {
        if !band.eps.is_zero() {
            return Ok(ChainMode::Interval);
        }
    }
    for frame in spec.frames.lo..spec.frames.hi {
        for link in &chain.links {
            for (_, column) in &link.rotation {
                let enclosure = column_enclosure(bvh, width, frame, *column, spec.rot_bits())?;
                if !is_exact(enclosure.low, enclosure.high, spec.rot_bits())? {
                    return Ok(ChainMode::Interval);
                }
            }
        }
    }
    Ok(ChainMode::Exact)
}

/// Propagate one chain over the declared frame range.
pub fn propagate(
    bvh: &Bvh,
    chain: &Chain,
    bands: &AngleBands,
    spec: &Spec,
) -> Result<ChainBoxes, ClipError> {
    if bvh.motion.frames == 0 || chain.links.is_empty() {
        return Err(ClipError::Empty);
    }
    let frames = spec.frames;
    if frames.is_empty() || frames.hi > u64::from(bvh.motion.frames) {
        return Err(ClipError::BadFrameRange);
    }
    let width = bvh.total_channels();
    if width == 0 || bvh.motion.values.len() != width * bvh.motion.frames as usize {
        return Err(ClipError::BadFrameRange);
    }

    let mode = decide_mode(bvh, width, chain, bands, spec)?;
    let mut cost = EnclosureCost::new();
    let mut boxes = Vec::with_capacity(frames.len() as usize);
    let mut span: Option<[Interval; 3]> = None;
    let mut widest: Option<Widest> = None;

    for frame in frames.lo..frames.hi {
        let boxed = match mode {
            ChainMode::Exact => frame_exact(bvh, width, frame, chain, spec)?,
            ChainMode::Interval => {
                frame_interval(bvh, width, frame, chain, bands, spec, &mut cost)?
            }
        };
        let widths = [
            boxed[0].high.saturating_sub(boxed[0].low),
            boxed[1].high.saturating_sub(boxed[1].low),
            boxed[2].high.saturating_sub(boxed[2].low),
        ];
        let total = widths[0]
            .saturating_add(widths[1])
            .saturating_add(widths[2]);
        let replace = match &widest {
            None => true,
            Some(w) => {
                total
                    > w.widths[0]
                        .saturating_add(w.widths[1])
                        .saturating_add(w.widths[2])
            }
        };
        if replace {
            widest = Some(Widest { frame, widths });
        }
        span = Some(match span {
            None => boxed,
            Some(prev) => crate::qarith::hull3(&prev, &boxed),
        });
        boxes.push(boxed);
    }

    let span = span.ok_or(ClipError::Empty)?;
    Ok(ChainBoxes {
        frames,
        boxes,
        span,
        mode,
        cost,
        widest,
    })
}
