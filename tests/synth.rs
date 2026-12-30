//! The seeded generator: deterministic, parseable, integer-rendered, and
//! honest about which flavour it writes.

use bvh_canon::Bvh;
use clipspan::chain;
use clipspan::synth::{bvh_text, decimal_text, Flavour, Lcg, SEED};

#[test]
fn decimal_text_renders_without_floats() {
    assert_eq!(decimal_text(0, 4), "0.0000");
    assert_eq!(decimal_text(-15000, 4), "-1.5000");
    assert_eq!(decimal_text(5, 4), "0.0005");
    assert_eq!(decimal_text(123456789, 4), "12345.6789");
    assert_eq!(decimal_text(-7, 0), "-7");
}

#[test]
fn lcg_stays_in_bounds_and_is_deterministic() {
    let mut a = Lcg::new(SEED);
    let mut b = Lcg::new(SEED);
    for _ in 0..100 {
        let v = a.next(1000);
        assert!(v < 1000);
        assert_eq!(v, b.next(1000));
    }
}

#[test]
fn generated_clip_parses_with_the_declared_shape() {
    let text = bvh_text(SEED, 8, 24, Flavour::Interval);
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    assert_eq!(bvh.motion.frames, 24);
    assert_eq!(bvh.total_channels(), 6 + 7 * 3);
    assert_eq!(bvh.motion.values.len(), 24 * 27);
    let path = chain::build(&bvh, "joint7/EndSite").unwrap();
    assert_eq!(path.depth(), 9);
}

#[test]
fn same_seed_same_text_different_seed_different_text() {
    let a = bvh_text(SEED, 8, 24, Flavour::Interval);
    let b = bvh_text(SEED, 8, 24, Flavour::Interval);
    let c = bvh_text(SEED + 1, 8, 24, Flavour::Interval);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn exact_flavour_writes_only_multiples_of_180() {
    let text = bvh_text(SEED, 8, 24, Flavour::Exact);
    let bvh = Bvh::parse(text.as_bytes()).unwrap();
    // Rotation columns are everything except the root's three position
    // channels; the exact flavour writes only 0.0000 and 180.0000 there.
    let width = bvh.total_channels();
    for frame in 0..bvh.motion.frames as usize {
        for column in 3..width {
            let token = &bvh.motion.values[frame * width + column];
            let value = pose_band_cert::profile::decimal_to_rational(token).unwrap();
            assert!(
                value.is_zero() || (value.num() == 180 && value.den() == 1),
                "frame {frame} column {column}: {}",
                token.canonical_text()
            );
        }
    }
}

#[test]
fn orders_vary_across_seeds() {
    let mut seen = std::collections::BTreeSet::new();
    for offset in 0..6_u64 {
        let text = bvh_text(SEED + offset, 8, 4, Flavour::Interval);
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with("CHANNELS 6"))
            .unwrap();
        seen.insert(line.trim().to_string());
    }
    assert!(seen.len() >= 2, "only {} orders among 6 seeds", seen.len());
}
