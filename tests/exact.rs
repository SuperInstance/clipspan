//! The narrow exact path: point multiples of 180 only, and the final
//! outward rounding.

use clipspan::exact::{axis_rotation, floor_ceil, from_fidelity, is_exact, rot3_matrix};
use clipspan::rot::Axis;
use rational_rotations::{Rational as RRational, Rot3};

const BITS: u8 = 16;

fn deg(d: i128) -> i128 {
    d << BITS
}

#[test]
fn only_point_multiples_of_180_are_exact() {
    for d in [0, 180, 360, -180, 540] {
        assert!(is_exact(deg(d), deg(d), BITS).unwrap(), "{d}");
    }
    for d in [90, 45, 1, 270] {
        assert!(!is_exact(deg(d), deg(d), BITS).unwrap(), "{d}");
    }
    // A non-point angle is never exact, even around a multiple of 180.
    assert!(!is_exact(deg(180) - 1, deg(180) + 1, BITS).unwrap());
}

#[test]
fn half_turn_matrix_is_exact() {
    let rot = axis_rotation(Axis::X, deg(180), deg(180), BITS)
        .unwrap()
        .expect("180 about x is a rational half-turn");
    let m = rot3_matrix(&rot).unwrap();
    let one = RRational::one();
    let zero = RRational::zero();
    let neg = one.neg();
    assert_eq!(m[0], [one, zero, zero]);
    assert_eq!(m[1], [zero, neg, zero]);
    assert_eq!(m[2], [zero, zero, neg]);
}

#[test]
fn identity_and_none() {
    let id = axis_rotation(Axis::Z, 0, 0, BITS).unwrap().unwrap();
    assert_eq!(id, Rot3::identity());
    assert!(axis_rotation(Axis::Y, deg(90), deg(90), BITS)
        .unwrap()
        .is_none());
}

#[test]
fn floor_ceil_rounds_outward_including_negatives() {
    let r = RRational::new(-3, 2).unwrap();
    assert_eq!(floor_ceil(&r), (-2, -1));
    let r = RRational::new(3, 2).unwrap();
    assert_eq!(floor_ceil(&r), (1, 2));
    let r = RRational::int(7);
    assert_eq!(floor_ceil(&r), (7, 7));
}

#[test]
fn fidelity_rational_converts() {
    let f = fidelity_cert::Rational::new(7, 3).unwrap();
    let r = from_fidelity(&f).unwrap();
    assert_eq!(r, RRational::new(7, 3).unwrap());
}
