//! The clipspan report: the boxes, the digests, the certificates and the
//! verdict.
//!
//! The certificate type is `honest_core::Cert`; this crate defines none.
//! `ClipspanReport` is the audit record around the certificates, bound to the
//! bytes it judged by three digests: the clip's, the band table's and the
//! chain declaration's.

use bvh_canon::Bvh;
use honest_core::{Cert, Digest, Refusal, Value, Verdict};
use interval_core::Interval;
use motion_replay_cert::Json;
use pose_band_cert::{FrameRange, Unit};

use crate::bands::AngleBands;
use crate::chain::Chain;
use crate::error::ClipError;
use crate::fk::{coverage_gap, propagate, ChainBoxes, ChainMode, EnclosureCost, Spec, Widest};
use crate::pi::{pi_interval, PI_BITS};

/// The schema tag every report carries.
pub const REPORT_SCHEMA: &str = "clipspan/report/v0";

/// The kind of the certificate that bounds one axis of the clipspan.
pub const KIND_AXIS_WIDTH: &str = "clipspan/axis-width";

/// The kind of the certificate that bounds the widest source enclosure.
pub const KIND_SOURCE_WIDTH: &str = "clipspan/source-width";

/// The audit record around the certificates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipspanReport {
    /// The report schema.
    pub schema: &'static str,
    /// The decision.
    pub verdict: Verdict,
    /// The digest of the clip's canonical form, from `bvh-canon`.
    pub clip_digest: Digest,
    /// The digest of the declared band table.
    pub bands_digest: Digest,
    /// The digest of the chain declaration.
    pub chain_digest: Digest,
    /// The terminal node the chain ends at.
    pub terminal: String,
    /// How many links the chain has.
    pub depth: usize,
    /// The frames the clipspan covers.
    pub frames: FrameRange,
    /// The unit position values are read in.
    pub pos_unit: Unit,
    /// The unit angles are read in.
    pub rot_unit: Unit,
    /// Which composition path ran.
    pub mode: ChainMode,
    /// The clipspan: the hull over every frame, per axis.
    pub span: [Interval; 3],
    /// How many frames were checked.
    pub checked: u64,
    /// The median per-axis box width over the frames, in position Q units.
    pub median_widths: [i128; 3],
    /// The clipspan's per-axis width, in position Q units.
    pub span_widths: [i128; 3],
    /// What the enclosure cost.
    pub cost: EnclosureCost,
    /// The widest frame, if any frame was checked.
    pub widest: Option<Widest>,
    /// The certificates.
    pub certs: Vec<Cert>,
    /// The first `(column, frame)` no band governs, if one exists.
    pub uncovered: Option<(usize, u64)>,
}

/// Lower-case hexadecimal, for reports.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn value_in_unit(q_units: i128, unit: Unit) -> Result<Value, ClipError> {
    let num = i64::try_from(q_units).map_err(|_| ClipError::BoundNotRepresentable)?;
    let den = 1_u64
        .checked_shl(u32::from(unit.frac_bits()))
        .ok_or(ClipError::BoundNotRepresentable)?;
    Value::ratio(num, den).ok_or(ClipError::BoundNotRepresentable)
}

fn cert_json(cert: &Cert) -> Json {
    Json::object(vec![
        ("kind", Json::Str(String::from(cert.kind))),
        ("unit", Json::Str(String::from(cert.unit))),
        ("num", Json::Int(i128::from(cert.bound.num()))),
        ("den", Json::Int(i128::from(cert.bound.den()))),
        (
            "rule",
            match cert.rule {
                Some(rule) => Json::Str(String::from(rule)),
                None => Json::Null,
            },
        ),
    ])
}

fn interval_json(iv: &Interval) -> Json {
    Json::object(vec![("lo", Json::Int(iv.low)), ("hi", Json::Int(iv.high))])
}

fn box_json(b: &[Interval; 3]) -> Json {
    Json::object(vec![
        ("x", interval_json(&b[0])),
        ("y", interval_json(&b[1])),
        ("z", interval_json(&b[2])),
    ])
}

impl ClipspanReport {
    /// The report as JSON, in the family's shared shapes.
    pub fn to_json(&self) -> Json {
        let verdict = match &self.verdict {
            Verdict::Refuse { cert, .. } => Json::object(vec![
                ("code", Json::Str(String::from(self.verdict.code()))),
                (
                    "cert",
                    match cert {
                        Some(cert) => cert_json(cert),
                        None => Json::Null,
                    },
                ),
            ]),
            other => Json::object(vec![
                ("code", Json::Str(String::from(other.code()))),
                ("cert", Json::Null),
            ]),
        };
        let pi = pi_interval().ok();
        Json::object(vec![
            ("schema", Json::Str(String::from(self.schema))),
            ("verdict", verdict),
            ("clip_digest", Json::Str(hex(&self.clip_digest))),
            ("bands_digest", Json::Str(hex(&self.bands_digest))),
            ("chain_digest", Json::Str(hex(&self.chain_digest))),
            ("terminal", Json::Str(self.terminal.clone())),
            ("depth", Json::Int(i128::from(self.depth as u64))),
            (
                "frames",
                Json::object(vec![
                    ("lo", Json::Int(i128::from(self.frames.lo))),
                    ("hi", Json::Int(i128::from(self.frames.hi))),
                ]),
            ),
            ("pos_unit", Json::Str(String::from(self.pos_unit.name()))),
            ("rot_unit", Json::Str(String::from(self.rot_unit.name()))),
            ("pos_bits", Json::Int(i128::from(self.pos_unit.frac_bits()))),
            ("rot_bits", Json::Int(i128::from(self.rot_unit.frac_bits()))),
            ("mode", Json::Str(String::from(self.mode.as_str()))),
            ("checked", Json::Int(i128::from(self.checked))),
            ("span", box_json(&self.span)),
            (
                "median_widths",
                Json::Array(self.median_widths.iter().map(|w| Json::Int(*w)).collect()),
            ),
            (
                "span_widths",
                Json::Array(self.span_widths.iter().map(|w| Json::Int(*w)).collect()),
            ),
            (
                "enclosure",
                Json::object(vec![
                    ("source_width_q", Json::Int(self.cost.source_width_q)),
                    ("band_margin_q", Json::Int(self.cost.band_margin_q)),
                    ("readings", Json::Int(i128::from(self.cost.readings))),
                ]),
            ),
            (
                "widest",
                match &self.widest {
                    Some(w) => Json::object(vec![
                        ("frame", Json::Int(i128::from(w.frame))),
                        (
                            "widths",
                            Json::Array(w.widths.iter().map(|x| Json::Int(*x)).collect()),
                        ),
                    ]),
                    None => Json::Null,
                },
            ),
            (
                "uncovered",
                match &self.uncovered {
                    Some((column, frame)) => Json::object(vec![
                        ("column", Json::Int(i128::from(*column as u64))),
                        ("frame", Json::Int(i128::from(*frame))),
                    ]),
                    None => Json::Null,
                },
            ),
            (
                "pi",
                match pi {
                    Some(iv) => Json::object(vec![
                        ("bits", Json::Int(i128::from(PI_BITS))),
                        ("lo", Json::Int(iv.low)),
                        ("hi", Json::Int(iv.high)),
                    ]),
                    None => Json::Null,
                },
            ),
            (
                "certs",
                Json::Array(self.certs.iter().map(cert_json).collect()),
            ),
        ])
    }
}

/// The per-frame boxes as JSON, for the independent oracle to read.
pub fn boxes_json(boxes: &ChainBoxes) -> Json {
    Json::object(vec![
        (
            "frames",
            Json::object(vec![
                ("lo", Json::Int(i128::from(boxes.frames.lo))),
                ("hi", Json::Int(i128::from(boxes.frames.hi))),
            ]),
        ),
        (
            "boxes",
            Json::Array(boxes.boxes.iter().map(box_json).collect()),
        ),
    ])
}

/// Certify one chain of one clip against one declared band table.
///
/// An uncovered column is a verdict, not an error: the report says
/// `COULD-NOT-LOOK` and names the column and frame. An error means a
/// declaration broke a rule of `SPEC.md` and no verdict was reachable.
pub fn certify(
    bvh: &Bvh,
    chain: &Chain,
    bands: &AngleBands,
    spec: &Spec,
) -> Result<(ClipspanReport, ChainBoxes), ClipError> {
    if bands.unit.frac_bits() != spec.rot_bits() {
        return Err(ClipError::MixedRotationUnits);
    }
    let clip_digest = bvh.digest();
    let bands_digest = bands.digest();

    let mut report = ClipspanReport {
        schema: REPORT_SCHEMA,
        verdict: Verdict::CouldNotLook,
        clip_digest,
        bands_digest,
        chain_digest: chain.digest,
        terminal: chain.terminal.clone(),
        depth: chain.depth(),
        frames: spec.frames,
        pos_unit: spec.pos_unit,
        rot_unit: spec.rot_unit,
        mode: ChainMode::Interval,
        span: [Interval::empty(); 3],
        checked: 0,
        median_widths: [0; 3],
        span_widths: [0; 3],
        cost: EnclosureCost {
            source_width_q: 0,
            band_margin_q: 0,
            readings: 0,
        },
        widest: None,
        certs: Vec::new(),
        uncovered: None,
    };

    if let Some(gap) = coverage_gap(chain, bands, spec.frames) {
        report.uncovered = Some(gap);
        let empty = ChainBoxes {
            frames: spec.frames,
            boxes: Vec::new(),
            span: [Interval::empty(); 3],
            mode: ChainMode::Interval,
            cost: report.cost,
            widest: None,
        };
        return Ok((report, empty));
    }

    let boxes = propagate(bvh, chain, bands, spec)?;
    report.mode = boxes.mode;
    report.span = boxes.span;
    report.checked = boxes.boxes.len() as u64;
    report.median_widths = boxes.median_widths();
    report.span_widths = boxes.span_widths();
    report.cost = boxes.cost;
    report.widest = boxes.widest;

    let widths = boxes.span_widths();
    for width in widths {
        report.certs.push(Cert::new(
            KIND_AXIS_WIDTH,
            spec.pos_unit.name(),
            value_in_unit(width, spec.pos_unit)?,
        ));
    }
    report.certs.push(Cert::new(
        KIND_SOURCE_WIDTH,
        spec.rot_unit.name(),
        value_in_unit(boxes.cost.source_width_q, spec.rot_unit)?,
    ));

    report.verdict = Verdict::Accept;
    let _ = Refusal::Malformed;
    Ok((report, boxes))
}

/// Re-check a report against the same inputs. The check is complete: the
/// fresh report must equal the stored one field by field. Nothing is trusted.
pub fn verify(
    report: &ClipspanReport,
    bvh: &Bvh,
    chain: &Chain,
    bands: &AngleBands,
    spec: &Spec,
) -> Result<bool, ClipError> {
    let (fresh, _) = certify(bvh, chain, bands, spec)?;
    Ok(fresh == *report)
}
