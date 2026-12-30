//! Goldens: JSON reports pinned by SHA-256. A test never regenerates one.
//!
//! The three files in `tests/goldens/` were authored once, with the release
//! binary, from seeded synthetic chains (no fetched corpus needed):
//!
//! ```text
//! clipspan-certify --synth-seed 4849331508115161422 --synth-depth 8 \
//!   --synth-frames 24 --terminal joint7/EndSite --band-num 0 --band-den 1 \
//!   --boxes --out tests/goldens/synth_interval_zero.json
//! clipspan-certify --synth-seed 4849331508115161446 --synth-depth 8 \
//!   --synth-frames 24 --synth-flavour exact --terminal joint7/EndSite \
//!   --band-num 0 --band-den 1 --boxes --out tests/goldens/synth_exact_zero.json
//! clipspan-certify --synth-seed 4849331508115161423 --synth-depth 8 \
//!   --synth-frames 24 --terminal joint7/EndSite --band-num 1 --band-den 8 \
//!   --frame-lo 0 --frame-hi 12 --boxes --out tests/goldens/synth_band_eighth.json
//! ```
//!
//! Each test recomputes the report in process and compares it byte for byte
//! with the pinned file, and checks the pinned file's SHA-256 against the
//! constant below. If the crate's output changes, the test fails; a human
//! decides whether the change is intended and re-pins deliberately.

use bvh_canon::Bvh;
use clipspan::fk::ChainMode;
use clipspan::report::hex;
use clipspan::synth::{bvh_text, Flavour, SEED};
use clipspan::{bands, boxes_json, certify, chain, Spec};
use fidelity_cert::Rational;
use honest_core::Sha256;
use motion_replay_cert::Json;
use pose_band_cert::{FrameRange, Unit};

fn render(seed: u64, flavour: Flavour, eps: Rational, hi: u64) -> String {
    let text = bvh_text(seed, 8, 24, flavour);
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let path = chain::build(&bvh, "joint7/EndSite").unwrap();
    let frames = FrameRange::new(0, hi).unwrap();
    let declared = bands::declare(&path, frames, &eps, Unit::Q16_UNIT).unwrap();
    let spec = Spec {
        frames,
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    };
    let (report, boxes) = certify(&bvh, &path, &declared, &spec).unwrap();
    let json = Json::object(vec![
        ("report", report.to_json()),
        ("boxes", boxes_json(&boxes)),
    ]);
    format!("{}\n", json.render())
}

fn check_pinned(pinned: &str, expected_sha256: &str, fresh: String) {
    let mut hasher = Sha256::new();
    hasher.update(pinned.as_bytes());
    assert_eq!(hex(&hasher.finalize()), expected_sha256, "pinned file hash");
    assert_eq!(fresh, pinned, "report differs from the pinned golden");
}

#[test]
fn golden_synth_interval_zero_band() {
    let fresh = render(SEED, Flavour::Interval, Rational::zero(), 24);
    check_pinned(
        include_str!("goldens/synth_interval_zero.json"),
        "c6b6d8a843ad4ed0a3f172689c6dd900c99aec2eddcece8ed28d1853fb74179c",
        fresh,
    );
}

#[test]
fn golden_synth_exact_zero_band() {
    let fresh = render(SEED + 24, Flavour::Exact, Rational::zero(), 24);
    check_pinned(
        include_str!("goldens/synth_exact_zero.json"),
        "0f234b9707ee5e9064a998b7edb246f5774edf986711190410664bed01f72c0b",
        fresh,
    );
}

#[test]
fn golden_synth_band_one_eighth() {
    let fresh = render(
        SEED + 1,
        Flavour::Interval,
        Rational::new(1, 8).unwrap(),
        12,
    );
    check_pinned(
        include_str!("goldens/synth_band_eighth.json"),
        "0c2bb6b2a7ba373474254ee34891c1ce87793f82f3d00c65f6065b884afc2a42",
        fresh,
    );
}

#[test]
fn exact_golden_is_point_boxes() {
    // The regression pin for the rot3_matrix diagonal sign bug: the exact
    // path on 0/180 angles with a zero band must give boxes that are points
    // up to the single final outward rounding to 2^pos_bits (SPEC 6.1), so
    // width at most one Q unit, never composition drift.
    let text = bvh_text(SEED + 24, 8, 24, Flavour::Exact);
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let path = chain::build(&bvh, "joint7/EndSite").unwrap();
    let frames = FrameRange::new(0, 24).unwrap();
    let declared = bands::declare(&path, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
    let spec = Spec {
        frames,
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    };
    let (report, boxes) = certify(&bvh, &path, &declared, &spec).unwrap();
    assert_eq!(report.mode, ChainMode::Exact);
    for box_ in &boxes.boxes {
        for axis in box_ {
            assert!(axis.high - axis.low <= 1, "width {}", axis.high - axis.low);
        }
    }
}
