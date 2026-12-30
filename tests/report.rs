//! The report's shapes: schema, certificates, verdict codes, and the
//! honest-core refusal vocabulary the errors map onto.

use bvh_canon::Bvh;
use clipspan::error::ClipError;
use clipspan::report::{
    boxes_json, certify, hex, KIND_AXIS_WIDTH, KIND_SOURCE_WIDTH, REPORT_SCHEMA,
};
use clipspan::{bands, chain, Spec};
use fidelity_cert::Rational;
use pose_band_cert::{FrameRange, Unit};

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
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0
";

#[test]
fn accept_report_carries_the_declared_certificates() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let path = chain::build(&bvh, "arm/EndSite").unwrap();
    let frames = FrameRange::new(0, 1).unwrap();
    let declared = bands::declare(&path, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
    let spec = Spec {
        frames,
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    };
    let (report, boxes) = certify(&bvh, &path, &declared, &spec).unwrap();
    assert!(report.verdict.accepted());
    assert_eq!(report.verdict.code(), "ACCEPT");
    assert_eq!(report.schema, REPORT_SCHEMA);
    assert_eq!(report.certs.len(), 4);
    for cert in &report.certs[..3] {
        assert_eq!(cert.kind, KIND_AXIS_WIDTH);
        assert_eq!(cert.unit, "q16-unit");
        assert!(cert.rule.is_none());
    }
    assert_eq!(report.certs[3].kind, KIND_SOURCE_WIDTH);
    assert_eq!(report.clip_digest, bvh.digest());
    assert_eq!(report.bands_digest, declared.digest());
    assert_eq!(report.chain_digest, path.digest);
    assert_eq!(boxes.boxes.len(), 1);
}

#[test]
fn boxes_json_has_the_oracles_shape() {
    let bvh = Bvh::parse(CLIP.as_bytes()).unwrap();
    let path = chain::build(&bvh, "arm/EndSite").unwrap();
    let frames = FrameRange::new(0, 1).unwrap();
    let declared = bands::declare(&path, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
    let spec = Spec {
        frames,
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    };
    let (_, boxes) = certify(&bvh, &path, &declared, &spec).unwrap();
    let text = boxes_json(&boxes).render();
    assert!(text.contains("\"frames\""));
    assert!(text.contains("\"boxes\""));
    assert!(text.contains("\"lo\""));
    assert!(text.contains("\"hi\""));
}

#[test]
fn refusal_codes_are_honest_cores_closed_vocabulary() {
    assert_eq!(ClipError::NoSuchNode.code(), "REFUSE-UNCERTIFIED-CLAIM");
    assert_eq!(
        ClipError::Uncovered {
            column: 0,
            frame: 0
        }
        .code(),
        "REFUSE-UNCERTIFIED-CLAIM"
    );
    assert_eq!(ClipError::Overflow.code(), "REFUSE-INFEASIBLE");
    assert_eq!(ClipError::AngleRange.code(), "REFUSE-INFEASIBLE");
    assert_eq!(ClipError::SeriesDidNotConverge.code(), "REFUSE-INFEASIBLE");
    assert_eq!(ClipError::BadFrameRange.code(), "REFUSE-MALFORMED");
    assert_eq!(ClipError::AmbiguousNode.code(), "REFUSE-INCONSISTENT");
    assert_eq!(ClipError::BandBelowResolution.code(), "REFUSE-MALFORMED");
}

#[test]
fn hex_is_lower_case_and_padded() {
    assert_eq!(hex(&[0x00, 0xff, 0x10]), "00ff10");
    assert_eq!(hex(&[]), "");
}
