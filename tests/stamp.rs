//! The per-cell stamp: the classification, and the stamped document.
//!
//! The stamp is additive. The report's own serialization is pinned
//! byte for byte by `tests/goldens.rs`, so the stamp lives in its own
//! document and never touches `to_json()`; the two tests below that say
//! "unchanged" are the regression guard for that.

use bvh_canon::Bvh;
use clipspan::report::hex;
use clipspan::stamp::{CellId, CellStamp, CellStampEntry, STAMP_SCHEMA};
use clipspan::synth::{bvh_text, Flavour, SEED};
use clipspan::{bands, certify, chain, Spec};
use fidelity_cert::Rational;
use honest_core::Sha256;
use pose_band_cert::{FrameRange, Unit};

/// The fixture the pinned goldens were made from: the same seeded synthetic
/// chain, the same zero band, the same units.
fn fixture() -> clipspan::ClipspanReport {
    let text = bvh_text(SEED, 8, 24, Flavour::Interval);
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    let path = chain::build(&bvh, "joint7/EndSite").unwrap();
    let frames = FrameRange::new(0, 24).unwrap();
    let declared = bands::declare(&path, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
    let spec = Spec {
        frames,
        pos_unit: Unit::Q16_UNIT,
        rot_unit: Unit::Q16_UNIT,
    };
    let (report, _) = certify(&bvh, &path, &declared, &spec).unwrap();
    report
}

/// The report object of a pinned golden file, byte for byte.
///
/// The pinned file is `{"report":{...},"boxes":{...}}`. This walks the
/// braces, ignoring braces inside string literals, and returns the report
/// object's text exactly as it was pinned.
fn report_object(pinned: &str) -> String {
    const MARKER: &str = "\"report\":";
    let start = pinned.find(MARKER).expect("pinned file has a report") + MARKER.len();
    let bytes = pinned.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut index = start;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return pinned[start..=index].to_string();
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    panic!("pinned file has an unbalanced report object");
}

/// A second cell, distinct from the fixture's, for the rendering goldens.
fn other_cell(report: &clipspan::ClipspanReport, terminal: &str) -> CellId {
    let mut cell = report.cell_id();
    cell.terminal = String::from(terminal);
    cell.chain_digest[31] ^= 0xff;
    cell
}

#[test]
fn zero_fraction_is_decorative() {
    let stamp = CellStamp::classify(Some((0, 1)));
    assert_eq!(stamp, CellStamp::Decorative);
    assert!(stamp.is_decorative());
    assert!(!stamp.is_exercised());
    assert!(!stamp.is_unknown());
    assert_eq!(stamp.label(), "decorative");
    assert_eq!(stamp.fraction(), Some((0, 1)));
}

#[test]
fn zero_over_any_positive_denominator_is_decorative() {
    let stamp = CellStamp::classify(Some((0, 5)));
    assert_eq!(stamp, CellStamp::Decorative);
    assert!(stamp.is_decorative());
}

#[test]
fn positive_fraction_is_exercised_and_carries_it() {
    let stamp = CellStamp::classify(Some((3, 8)));
    assert_eq!(stamp, CellStamp::Exercised { num: 3, den: 8 });
    assert!(stamp.is_exercised());
    assert!(!stamp.is_decorative());
    assert!(!stamp.is_unknown());
    assert_eq!(stamp.label(), "exercised");
    assert_eq!(stamp.fraction(), Some((3, 8)));
}

#[test]
fn a_fraction_of_one_is_exercised() {
    let stamp = CellStamp::classify(Some((24, 24)));
    assert_eq!(stamp, CellStamp::Exercised { num: 24, den: 24 });
    assert!(stamp.is_exercised());
}

#[test]
fn an_absent_fraction_is_unknown() {
    let stamp = CellStamp::classify(None);
    assert_eq!(stamp, CellStamp::Unknown);
    assert!(stamp.is_unknown());
    assert!(!stamp.is_exercised());
    assert!(!stamp.is_decorative());
    assert_eq!(stamp.label(), "unknown");
    assert_eq!(stamp.fraction(), None);
}

#[test]
fn a_zero_denominator_is_unknown_and_says_so_loudly() {
    // 0 of 0 probed is not "excluded nothing": it is "nothing was probed".
    // The zero-denominator rule fires before the zero-numerator rule, so
    // (0, 0) is Unknown, never Decorative. A float cannot appear in this
    // API at all, so no NaN case can exist by construction.
    let stamp = CellStamp::classify(Some((0, 0)));
    assert_eq!(stamp, CellStamp::Unknown);
    assert!(stamp.is_unknown());
    assert!(!stamp.is_decorative());
    assert!(!stamp.is_exercised());
    assert_eq!(stamp.label(), "unknown");
    assert_eq!(stamp.fraction(), None);
}

#[test]
fn fractions_outside_the_unit_interval_are_unknown() {
    for frac in [(5u64, 4u64), (7, 3), (1, 0), (2, 1)] {
        let stamp = CellStamp::classify(Some(frac));
        assert_eq!(stamp, CellStamp::Unknown, "frac {:?}", frac);
        assert!(stamp.is_unknown(), "frac {:?}", frac);
    }
}

#[test]
fn the_cell_id_is_the_reports_own_digests() {
    let report = fixture();
    let cell = report.cell_id();
    assert_eq!(cell.clip_digest, report.clip_digest);
    assert_eq!(cell.bands_digest, report.bands_digest);
    assert_eq!(cell.chain_digest, report.chain_digest);
    assert_eq!(cell.terminal, report.terminal);
}

#[test]
fn to_json_is_byte_identical_to_the_pinned_golden() {
    // The regression pin. The stamped document is additive, so the report's
    // own serialization must still be the bytes 0.1.0 published.
    let pinned = include_str!("goldens/synth_interval_zero.json");
    let fresh = fixture().to_json().render();
    assert_eq!(fresh, report_object(pinned));
}

#[test]
fn the_stamped_document_only_adds_the_stamps_array() {
    let report = fixture();
    let base = report.to_json().render();
    let stamps = vec![CellStampEntry::new(
        report.cell_id(),
        CellStamp::classify(Some((24, 24))),
    )];
    let stamped = report.stamp_json(&stamps).render();
    let expected = format!(
        "{},\"stamps\":[{}]}}",
        &base[..base.len() - 1],
        stamps[0].to_json().render()
    );
    assert_eq!(stamped, expected);
    // The original fields are still there, byte for byte.
    assert!(stamped.starts_with(&base[..base.len() - 1]));
}

#[test]
fn the_stamped_document_golden_is_pinned() {
    let report = fixture();
    let stamps = vec![
        CellStampEntry::new(report.cell_id(), CellStamp::classify(Some((24, 24)))),
        CellStampEntry::new(
            other_cell(&report, "decorative/EndSite"),
            CellStamp::classify(Some((0, 1))),
        ),
        CellStampEntry::new(
            other_cell(&report, "unknown/EndSite"),
            CellStamp::classify(None),
        ),
    ];
    let fresh = format!("{}\n", report.stamp_json(&stamps).render());
    let pinned = include_str!("goldens/synth_interval_zero_stamped.json");
    let mut hasher = Sha256::new();
    hasher.update(pinned.as_bytes());
    assert_eq!(
        hex(&hasher.finalize()),
        "d9d9e00688f902c764a742475ef54da04c0fbf61434d76c141a8c7b082c507e6",
        "pinned file hash"
    );
    assert_eq!(
        fresh, pinned,
        "stamped document differs from the pinned golden"
    );
}

#[test]
fn the_stamp_entry_carries_the_schema_and_the_fraction() {
    let report = fixture();
    let entry = CellStampEntry::new(report.cell_id(), CellStamp::classify(Some((3, 8))));
    let text = entry.to_json().render();
    assert!(text.contains(&format!("\"schema\":\"{}\"", STAMP_SCHEMA)));
    assert!(text.contains("\"stamp\":\"exercised\""));
    assert!(text.contains("\"probe_excluded_fraction\":{\"num\":3,\"den\":8}"));
    assert!(text.contains(&format!("\"terminal\":\"{}\"", report.terminal)));
    assert!(entry.is_exercised());
    assert!(!entry.is_decorative());
    assert!(!entry.is_unknown());
}

#[test]
fn an_unknown_stamp_carries_no_fraction() {
    let report = fixture();
    let entry = CellStampEntry::new(report.cell_id(), CellStamp::classify(None));
    let text = entry.to_json().render();
    assert!(text.contains("\"stamp\":\"unknown\""));
    assert!(text.contains("\"probe_excluded_fraction\":null"));
    assert!(entry.is_unknown());
}
