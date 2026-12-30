//! Forward kinematics on hand-computable clips: point boxes where the
//! arithmetic is exact, widening where a band declares it, and the
//! refusals SPEC.md names.

use bvh_canon::Bvh;
use clipspan::bands::AngleBands;
use clipspan::error::ClipError;
use clipspan::fk::{propagate, ChainMode, Spec};
use clipspan::report::{certify, verify};
use clipspan::{bands, chain};
use fidelity_cert::Rational;
use interval_core::Interval;
use pose_band_cert::{Band, BandSet, FrameRange, Unit};

const CLIP: &str = "\
HIERARCHY
ROOT root
{
  OFFSET 0 0 0
  CHANNELS 3 Zrotation Xrotation Yrotation
  JOINT arm
  {
    OFFSET 10 0 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 1 0 0
    }
  }
}
MOTION
Frames: 2
Frame Time: 0.033333
0 0 0 0 0 0
0 0 0 0 0 0
";

const CLIP_180: &str = "\
HIERARCHY
ROOT root
{
  OFFSET 0 0 0
  CHANNELS 3 Zrotation Xrotation Yrotation
  JOINT arm
  {
    OFFSET 0 5 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 0 7
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 180 0 0 0 0
";

const CLIP_SCALE: &str = "\
HIERARCHY
ROOT hips
{
  OFFSET 0 0 0
  CHANNELS 7 Xposition Yposition Zposition Zrotation Xrotation Yrotation Xscale
  JOINT arm
  {
    OFFSET 2 0 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 1 0 0
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0 3 0 0 0
";

fn spec(frames: u64) -> Spec {
    Spec {
        frames: FrameRange::new(0, frames).unwrap(),
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    }
}

fn zero_bands(bvh: &Bvh, terminal: &str, frames: u64) -> (clipspan::Chain, AngleBands) {
    let chain = chain::build(bvh, terminal).unwrap();
    let declared = bands::declare(
        &chain,
        FrameRange::new(0, frames).unwrap(),
        &Rational::zero(),
        Unit::Q16_UNIT,
    )
    .unwrap();
    (chain, declared)
}

fn point_box(x: i128, y: i128, z: i128) -> [Interval; 3] {
    [
        Interval::new(x, x).unwrap(),
        Interval::new(y, y).unwrap(),
        Interval::new(z, z).unwrap(),
    ]
}

#[test]
fn zero_rotation_chain_is_a_point_at_the_offset_sum() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 2);
    let boxes = propagate(&bvh, &chain, &declared, &spec(2)).unwrap();
    assert_eq!(boxes.mode, ChainMode::Exact);
    let q = 1_i128 << 16;
    for b in &boxes.boxes {
        assert_eq!(*b, point_box(11 * q, 0, 0));
    }
    assert_eq!(boxes.span, point_box(11 * q, 0, 0));
}

#[test]
fn ninety_degrees_is_exact_at_the_quadrant_boundary() {
    let text = CLIP.replace("0 0 0 0 0 0\n0 0 0 0 0 0", "90 0 0 0 0 0\n0 0 0 0 0 0");
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 2);
    let boxes = propagate(&bvh, &chain, &declared, &spec(2)).unwrap();
    // 90 is not a multiple of 180, so the interval path runs; but the
    // quadrant table is exact, so the box is still a point.
    assert_eq!(boxes.mode, ChainMode::Interval);
    let q = 1_i128 << 16;
    assert_eq!(boxes.boxes[0], point_box(0, 11 * q, 0));
}

#[test]
fn half_turn_takes_the_exact_rational_path() {
    let bvh = Bvh::parse(CLIP_180.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 1);
    let boxes = propagate(&bvh, &chain, &declared, &spec(1)).unwrap();
    assert_eq!(boxes.mode, ChainMode::Exact);
    let q = 1_i128 << 16;
    // Rx(180) sends (0,5,0) to (0,-5,0) and (0,0,7) to (0,0,-7).
    assert_eq!(boxes.boxes[0], point_box(0, -5 * q, -7 * q));
}

#[test]
fn a_nonzero_band_forces_the_interval_path() {
    let bvh = Bvh::parse(CLIP_180.as_bytes()).unwrap();
    let chain = chain::build(&bvh, "arm/EndSite").unwrap();
    let declared = bands::declare(
        &chain,
        FrameRange::new(0, 1).unwrap(),
        &Rational::new(1, 8).unwrap(),
        Unit::Q16_UNIT,
    )
    .unwrap();
    let boxes = propagate(&bvh, &chain, &declared, &spec(1)).unwrap();
    assert_eq!(boxes.mode, ChainMode::Interval);
    // The band can only widen: the exact point stays inside.
    let q = 1_i128 << 16;
    for (axis, expected) in [(0, 0), (1, -5 * q), (2, -7 * q)] {
        assert!(boxes.boxes[0][axis].low <= expected);
        assert!(boxes.boxes[0][axis].high >= expected);
        assert!(boxes.boxes[0][axis].width() > 0);
    }
}

#[test]
fn accumulated_scale_multiplies_the_child_offset() {
    let bvh = Bvh::parse(CLIP_SCALE.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 1);
    let boxes = propagate(&bvh, &chain, &declared, &spec(1)).unwrap();
    let q = 1_i128 << 16;
    // root scale 3: arm offset 2 -> 6, end site offset 1 -> 3, total 9.
    assert_eq!(boxes.boxes[0], point_box(9 * q, 0, 0));
}

#[test]
fn position_channels_translate_the_root() {
    let text = CLIP.replace("0 0 0 0 0 0\n0 0 0 0 0 0", "5 0 0 0 0 0\n0 0 0 0 0 0");
    // CLIP's root declares only rotations; give it position channels.
    let text = text.replace(
        "CHANNELS 3 Zrotation Xrotation Yrotation\n  JOINT arm",
        "CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation\n  JOINT arm",
    );
    let text = text.replace(
        "5 0 0 0 0 0\n0 0 0 0 0 0",
        "5 0 0 0 0 0 0 0 0\n0 0 0 0 0 0 0 0 0",
    );
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 2);
    let boxes = propagate(&bvh, &chain, &declared, &spec(2)).unwrap();
    let q = 1_i128 << 16;
    assert_eq!(boxes.boxes[0], point_box(16 * q, 0, 0));
    assert_eq!(boxes.boxes[1], point_box(11 * q, 0, 0));
}

#[test]
fn a_band_widens_the_box_monotonically() {
    // Two rotation axes so every coordinate of the end-effector moves;
    // a single axis would leave one coordinate exactly zero-width.
    let text = CLIP.replace(
        "0 0 0 0 0 0\n0 0 0 0 0 0",
        "30.123456 0 10.654321 0 0 0\n30.123456 0 10.654321 0 0 0",
    );
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let chain = chain::build(&bvh, "arm/EndSite").unwrap();
    let frames = FrameRange::new(0, 2).unwrap();
    let zero = bands::declare(&chain, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
    let wide = bands::declare(
        &chain,
        frames,
        &Rational::new(1, 2).unwrap(),
        Unit::Q16_UNIT,
    )
    .unwrap();
    let b0 = propagate(&bvh, &chain, &zero, &spec(2)).unwrap();
    let b1 = propagate(&bvh, &chain, &wide, &spec(2)).unwrap();
    assert_eq!(b0.mode, ChainMode::Interval);
    for axis in 0..3 {
        assert!(b0.boxes[0][axis].width() > 0, "axis {axis}");
        assert!(
            b1.median_widths()[axis] > b0.median_widths()[axis],
            "axis {axis}"
        );
        assert!(b0.boxes[0][axis].is_subset_of(b1.boxes[0][axis]));
    }
}

#[test]
fn uncovered_column_is_a_verdict_not_a_panic() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let chain = chain::build(&bvh, "arm/EndSite").unwrap();
    let frames = FrameRange::new(0, 2).unwrap();
    // Govern only columns 0..=3; columns 4 and 5 are left uncovered.
    let mut partial = Vec::new();
    for column in 0..=3_i32 {
        partial.push(Band::new(column, frames, Rational::zero(), Unit::Q16_UNIT).unwrap());
    }
    let declared = AngleBands {
        set: BandSet::new(partial).unwrap(),
        columns: vec![0, 1, 2, 3],
        unit: Unit::Q16_UNIT,
    };
    let (report, boxes) = certify(&bvh, &chain, &declared, &spec(2)).unwrap();
    assert_eq!(report.verdict.code(), "COULD-NOT-LOOK");
    assert_eq!(report.uncovered, Some((4, 0)));
    assert!(boxes.boxes.is_empty());
}

#[test]
fn frame_range_past_the_clip_is_refused() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 2);
    assert_eq!(
        propagate(&bvh, &chain, &declared, &spec(3)),
        Err(ClipError::BadFrameRange)
    );
}

#[test]
fn mixed_band_and_spec_units_are_refused() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let chain = chain::build(&bvh, "arm/EndSite").unwrap();
    let declared = bands::declare(
        &chain,
        FrameRange::new(0, 2).unwrap(),
        &Rational::zero(),
        Unit::Q8_UNIT,
    )
    .unwrap();
    assert_eq!(
        certify(&bvh, &chain, &declared, &spec(2)).map(|_| ()),
        Err(ClipError::MixedRotationUnits)
    );
}

#[test]
fn verify_recomputes_and_tampering_fails() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let (chain, declared) = zero_bands(&bvh, "arm/EndSite", 2);
    let s = spec(2);
    let (report, _) = certify(&bvh, &chain, &declared, &s).unwrap();
    assert!(verify(&report, &bvh, &chain, &declared, &s).unwrap());
    let mut tampered = report.clone();
    tampered.checked += 1;
    assert!(!verify(&tampered, &bvh, &chain, &declared, &s).unwrap());
}
