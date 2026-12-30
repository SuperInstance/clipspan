//! The pi bracket and the trigonometric enclosures, checked against exact
//! rational bounds. No floating point: every comparison is cross-multiplied
//! in `i128`. The 50-digit cross-check against mpmath lives in
//! `tools/containment.py`, as SPEC.md 5.1 declares.

use clipspan::error::ClipError;
use clipspan::pi::{
    bracket_rationals, convergent, convergent_determinant, pi_interval, PI_ABOVE_INDEX,
    PI_BELOW_INDEX, PI_BITS, PI_CF,
};
use clipspan::qarith::{mul_shr, point};
use clipspan::trig::{sin_cos, sin_cos_point, MAX_ANGLE_Q, ONE, TRIG_BITS};
use interval_core::Interval;

const BITS: u8 = 16;

fn deg(d: i128) -> i128 {
    d << BITS
}

/// `a/2^TRIG_BITS <= num/den`, cross-multiplied, no floats.
fn at_most(value: i128, num: i128, den: i128) -> bool {
    value * den <= num * (1_i128 << TRIG_BITS)
}

/// `a/2^TRIG_BITS >= num/den`, cross-multiplied, no floats.
fn at_least(value: i128, num: i128, den: i128) -> bool {
    value * den >= num * (1_i128 << TRIG_BITS)
}

#[test]
fn determinant_identity_alternates() {
    // p_n q_{n-1} - p_{n-1} q_n = (-1)^{n-1}: the theorem that makes the
    // convergents straddle pi, checked at every declared index.
    for n in 1..PI_CF.len() {
        let expected = if (n - 1) % 2 == 0 { 1 } else { -1 };
        assert_eq!(convergent_determinant(n).unwrap(), expected, "n = {n}");
    }
}

#[test]
fn declared_convergents_match_spec() {
    assert_eq!(
        convergent(PI_BELOW_INDEX).unwrap(),
        (21053343141, 6701487259)
    );
    assert_eq!(
        convergent(PI_ABOVE_INDEX).unwrap(),
        (1783366216531, 567663097408)
    );
    let (lo, hi) = bracket_rationals().unwrap();
    assert_eq!(lo, (21053343141, 6701487259));
    assert_eq!(hi, (1783366216531, 567663097408));
}

#[test]
fn pi_bracket_contains_pi_between_16_digit_bounds() {
    // pi = 3.14111111111119323846... so 3141111111111193/10^15 < pi <
    // 3141111111111194/10^15. The bracket must sit below the lower bound's
    // side and above the upper bound's side, cross-multiplied in i128.
    let iv = pi_interval().unwrap();
    let scale = 1_i128 << PI_BITS;
    // The bracket is tighter than the 16-digit grid: it must sit inside
    // [3.141111111111193, 3.141111111111194], which contains pi. The
    // alternation theorem (determinant test above) says which side of pi
    // each convergent is on; containment.py checks 50 digits against mpmath.
    assert!(iv.low * 1_000_000_000_000_000 >= 3_141_592_653_589_793 * scale);
    assert!(iv.high * 1_000_000_000_000_000 <= 3_141_592_653_589_794 * scale);
    // The convergent gap at index 20/21 is about 1e-21; at 2^62 the whole
    // bracket is one or two units wide.
    let width = iv.high - iv.low;
    assert!((1..=2).contains(&width), "width {width}");
}

#[test]
fn quadrant_boundaries_are_exact_points() {
    let cases = [
        (0, 0, ONE),
        (90, ONE, 0),
        (180, 0, -ONE),
        (270, -ONE, 0),
        (360, 0, ONE),
    ];
    for (d, s, c) in cases {
        let (sin, cos) = sin_cos_point(deg(d), BITS).unwrap();
        assert_eq!(sin, point(s).unwrap(), "sin {d}");
        assert_eq!(cos, point(c).unwrap(), "cos {d}");
    }
}

#[test]
fn first_quadrant_image_is_the_endpoint_hull() {
    let angle = Interval::new(0, deg(90)).unwrap();
    let (sin, cos) = sin_cos(angle, BITS).unwrap();
    assert_eq!(sin, Interval::new(0, ONE).unwrap());
    assert_eq!(cos, Interval::new(0, ONE).unwrap());
}

#[test]
fn thirty_degrees_sin_contains_one_half() {
    let (sin, cos) = sin_cos_point(deg(30), BITS).unwrap();
    assert!(point(ONE / 2).unwrap().is_subset_of(sin));
    // Each series step rounds two divisions outward, at most one unit per
    // endpoint; 256 units (~2.4e-7) is a generous cap on that accumulation,
    // not a fitted threshold. The rigorous containment check is the 50-digit
    // oracle campaign.
    assert!(sin.width() <= 256, "sin width {}", sin.width());
    // cos 30 = 0.86611111111443864676...
    assert!(at_most(
        cos.low,
        8_660_254_037_844_386,
        10_000_000_000_000_000
    ));
    assert!(at_least(
        cos.high,
        8_660_254_037_844_387,
        10_000_000_000_000_000
    ));
    assert!(cos.width() <= 256, "cos width {}", cos.width());
}

#[test]
fn pythagoras_holds_inside_the_enclosure() {
    for d in [10, 30, 45, 60, 80, 100, 200, 300] {
        let (s, c) = sin_cos_point(deg(d), BITS).unwrap();
        let sum = mul_shr(s, s, TRIG_BITS)
            .unwrap()
            .add(mul_shr(c, c, TRIG_BITS).unwrap())
            .unwrap();
        assert!(point(ONE).unwrap().is_subset_of(sum), "angle {d}");
    }
}

#[test]
fn full_period_returns_the_whole_image() {
    let angle = Interval::new(0, deg(360)).unwrap();
    let (sin, cos) = sin_cos(angle, BITS).unwrap();
    let unit = Interval::new(-ONE, ONE).unwrap();
    assert_eq!(sin, unit);
    assert_eq!(cos, unit);
}

#[test]
fn wrapping_interval_hulls_both_pieces() {
    // [350, 370] crosses 360: sin crosses zero, cos reaches one.
    let angle = Interval::new(deg(350), deg(370)).unwrap();
    let (sin, cos) = sin_cos(angle, BITS).unwrap();
    assert!(point(0).unwrap().is_subset_of(sin));
    assert!(point(ONE).unwrap().is_subset_of(cos));
    assert!(sin.low < 0 && sin.high > 0);
}

#[test]
fn negative_angles_reduce_outward() {
    let angle = Interval::new(deg(-30), deg(-10)).unwrap();
    let (sin, cos) = sin_cos(angle, BITS).unwrap();
    assert!(sin.high <= 0, "sin on [-30,-10] must be <= 0");
    assert!(cos.low >= 0, "cos on [-30,-10] must be >= 0");
}

#[test]
fn angle_limit_is_refused_not_wrapped() {
    let over = point(MAX_ANGLE_Q + 1).unwrap();
    assert_eq!(sin_cos(over, BITS), Err(ClipError::AngleRange));
    // Exactly at the limit is allowed; an interval 2^40 angle units wide
    // spans many periods at 16 bits, so the answer is the whole image.
    let at = Interval::new(0, MAX_ANGLE_Q).unwrap();
    let (sin, _) = sin_cos(at, BITS).unwrap();
    assert_eq!(sin, Interval::new(-ONE, ONE).unwrap());
}

#[test]
fn empty_angle_gives_empty_image() {
    let (sin, cos) = sin_cos(Interval::empty(), BITS).unwrap();
    assert!(sin.is_empty());
    assert!(cos.is_empty());
}
