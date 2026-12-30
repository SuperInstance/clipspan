//! The declared Q policy: coarsest unit that respects the range and a
//! quarter of the band; zero band takes the finest.

use clipspan::error::ClipError;
use clipspan::qpolicy::{fit, fits_range, unit_within_quarter_band, QPolicy};
use fidelity_cert::Rational;
use pose_band_cert::Unit;

fn eps(num: i128, den: i128) -> Rational {
    Rational::new(num, den).unwrap()
}

#[test]
fn zero_band_takes_the_finest_unit() {
    assert_eq!(fit((-1000, 1000), &eps(0, 1)).unwrap(), Unit::Q24_UNIT);
}

#[test]
fn quarter_band_boundary_is_inclusive() {
    // eps = 1/64: one q8 unit is 1/256 = eps/4 exactly, so q8 is allowed
    // and, being coarsest, chosen.
    assert!(unit_within_quarter_band(Unit::Q8_UNIT, &eps(1, 64)).unwrap());
    assert_eq!(fit((-1000, 1000), &eps(1, 64)).unwrap(), Unit::Q8_UNIT);
}

#[test]
fn ladder_falls_through_to_finer_units() {
    // eps = 1/256: q8 unit 1/256 > eps/4 = 1/1024, q16 fits.
    assert_eq!(fit((-1000, 1000), &eps(1, 256)).unwrap(), Unit::Q16_UNIT);
    // eps = 1/65536: q16 unit 1/65536 > eps/4, q24 fits.
    assert_eq!(fit((-1000, 1000), &eps(1, 65536)).unwrap(), Unit::Q24_UNIT);
}

#[test]
fn band_below_every_unit_is_refused() {
    assert_eq!(
        fit((-1000, 1000), &eps(1, 1 << 26)),
        Err(ClipError::BandBelowResolution)
    );
}

#[test]
fn negative_band_is_refused() {
    assert_eq!(
        fit((-1000, 1000), &eps(-1, 64)),
        Err(ClipError::BandBelowResolution)
    );
    assert_eq!(
        unit_within_quarter_band(Unit::Q8_UNIT, &eps(-1, 64)),
        Err(ClipError::BandBelowResolution)
    );
}

#[test]
fn range_must_fit_i64_at_the_chosen_width() {
    // 2^40 file units does not fit i64 at q24 (2^64), but does at q8.
    let big = 1_i64 << 40;
    assert!(!fits_range((-big, big), Unit::Q24_UNIT));
    assert!(fits_range((-big, big), Unit::Q8_UNIT));
    assert_eq!(
        fit((-big, big), &eps(0, 1)),
        Err(ClipError::ValueOutOfRange { column: 0 })
    );
    assert_eq!(fit((-big, big), &eps(1, 1)).unwrap(), Unit::Q8_UNIT);
}

#[test]
fn declared_policy_honours_the_declaration() {
    let policy = QPolicy::Declared(Unit::Q16_UNIT);
    assert_eq!(
        policy.resolve((-100, 100), &eps(0, 1)).unwrap(),
        Unit::Q16_UNIT
    );
    let big = 1_i64 << 50;
    assert_eq!(
        policy.resolve((-big, big), &eps(0, 1)),
        Err(ClipError::ValueOutOfRange { column: 0 })
    );
    assert_eq!(
        QPolicy::FromBand.resolve((-100, 100), &eps(1, 64)).unwrap(),
        Unit::Q8_UNIT
    );
}
