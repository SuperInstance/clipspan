//! Outward trigonometric enclosures, with no floating point anywhere.
//!
//! `interval-core` 0.1.2 ships `sqrt`, `pow_int` and `exp` and no `sin` or
//! `cos`. This module supplies them as interval enclosures, by the route
//! `SPEC.md` §5 documents: a continued-fraction bracket of pi for the
//! range reduction, an alternating Taylor series with a rigorous remainder
//! for a reference angle in `(0, 90)` degrees, and quadrant splitting for
//! the image of an interval.
//!
//! The two facts the enclosure rests on, both checked at run time:
//!
//! 1. the terms of both series decrease over the range they are evaluated
//!    on, so the alternating-series remainder is bounded by the first
//!    omitted term;
//! 2. on a closed quadrant both `sin` and `cos` are monotone, so the image
//!    of an interval is the hull of its endpoint images.
//!
//! A run that violates either fact refuses with
//! `ClipError::SeriesDidNotConverge` rather than returning a narrower
//! interval than it can defend.

use interval_core::Interval;

use crate::error::ClipError;
use crate::pi::{pi_interval, PI_BITS};
use crate::qarith::{div_point, magnitude, mul_shr, point, pow2, widen};

/// The scale every trigonometric value is carried at.
pub const TRIG_BITS: u32 = 30;

/// One, at `TRIG_BITS`.
pub const ONE: i128 = 1 << TRIG_BITS;

/// The largest angle endpoint this crate will reduce, in angle Q units.
pub const MAX_ANGLE_Q: i128 = 1 << 40;

/// The most terms either series may take before it refuses.
pub const MAX_TERMS: usize = 48;

/// `90` degrees at `2^rot_bits`.
pub fn quadrant(rot_bits: u8) -> Result<i128, ClipError> {
    90_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)
}

/// `360` degrees at `2^rot_bits`.
pub fn period(rot_bits: u8) -> Result<i128, ClipError> {
    360_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)
}

/// Intersect an enclosure with `[-1, 1]`.
///
/// Sound, not a fudge: the true value of `sin` and `cos` is provably in
/// `[-1, 1]`, so intersecting an enclosure with a set that provably contains
/// the true value can only remove values that are not the answer. An empty
/// intersection would mean the enclosure was wrong, so it refuses.
fn clamp_unit(iv: Interval) -> Result<Interval, ClipError> {
    if iv.is_empty() {
        return Ok(iv);
    }
    let unit = Interval::new(-ONE, ONE).map_err(|_| ClipError::Overflow)?;
    let clamped = iv.intersect(unit);
    if clamped.is_empty() {
        return Err(ClipError::SeriesDidNotConverge);
    }
    Ok(clamped)
}

/// The exact `(sin, cos)` of a quadrant boundary, as point intervals.
fn quadrant_exact(k: i128) -> Result<(Interval, Interval), ClipError> {
    let zero = point(0)?;
    let one = point(ONE)?;
    let neg_one = point(-ONE)?;
    Ok(match k {
        0 => (zero, one),
        1 => (one, zero),
        2 => (zero, neg_one),
        _ => (neg_one, zero),
    })
}

/// The enclosure of `(sin, cos)` of a reference angle `r` in `(0, 90)`
/// degrees, at `2^TRIG_BITS`.
fn reference(r: i128, rot_bits: u8) -> Result<(Interval, Interval), ClipError> {
    let pi = pi_interval()?;
    let one_rot = pow2(u32::from(rot_bits))?;

    // a = r * pi / 2^PI_BITS, i.e. the radian argument at the angle's scale.
    let a = div_point(point(r)?.mul(pi)?, pow2(PI_BITS)?)?;
    // x = a * 2^TRIG_BITS / (180 * 2^rot_bits), i.e. the argument at TRIG_BITS.
    let degrees = 180_i128.checked_mul(one_rot).ok_or(ClipError::Overflow)?;
    let x = div_point(a.mul(point(pow2(TRIG_BITS)?)?)?, degrees)?;

    // The series argument must satisfy 0 <= y < 2 for the decreasing-terms
    // argument of SPEC.md 5.3 to hold.
    let two = pow2(TRIG_BITS + 1)?;
    if x.is_empty() || x.low < 0 || x.high >= two {
        return Err(ClipError::AngleRange);
    }

    Ok((series_sin(x)?, series_cos(x)?))
}

fn series_sin(y: Interval) -> Result<Interval, ClipError> {
    let y2 = mul_shr(y, y, TRIG_BITS)?;
    let mut term = y;
    let mut acc = point(0)?;
    let mut k: usize = 0;
    let bound;
    loop {
        acc = if k % 2 == 0 {
            acc.add(term)?
        } else {
            acc.sub(term)?
        };
        let kk = k as i128;
        let den = (2 * kk + 2)
            .checked_mul(2 * kk + 3)
            .ok_or(ClipError::Overflow)?;
        let next = div_point(mul_shr(term, y2, TRIG_BITS)?, den)?;
        let next_mag = magnitude(next)?;
        if next_mag > magnitude(term)? {
            return Err(ClipError::SeriesDidNotConverge);
        }
        if next_mag <= 1 {
            bound = next_mag;
            break;
        }
        if k >= MAX_TERMS {
            return Err(ClipError::SeriesDidNotConverge);
        }
        term = next;
        k += 1;
    }
    clamp_unit(widen(acc, bound)?)
}

fn series_cos(y: Interval) -> Result<Interval, ClipError> {
    let y2 = mul_shr(y, y, TRIG_BITS)?;
    let mut term = point(ONE)?;
    let mut acc = point(0)?;
    let mut k: usize = 0;
    let bound;
    loop {
        acc = if k % 2 == 0 {
            acc.add(term)?
        } else {
            acc.sub(term)?
        };
        let kk = k as i128;
        let den = (2 * kk + 1)
            .checked_mul(2 * kk + 2)
            .ok_or(ClipError::Overflow)?;
        let next = div_point(mul_shr(term, y2, TRIG_BITS)?, den)?;
        let next_mag = magnitude(next)?;
        // The cos terms only start decreasing at k = 1, so truncation and
        // the decreasing-tail check both wait until then (SPEC.md 5.3).
        if k >= 1 {
            if next_mag > magnitude(term)? {
                return Err(ClipError::SeriesDidNotConverge);
            }
            if next_mag <= 1 {
                bound = next_mag;
                break;
            }
        }
        if k >= MAX_TERMS {
            return Err(ClipError::SeriesDidNotConverge);
        }
        term = next;
        k += 1;
    }
    clamp_unit(widen(acc, bound)?)
}

/// The enclosure of `(sin, cos)` of one angle in `[0, 360]` degrees, given
/// in angle Q units.
pub fn sin_cos_point(theta: i128, rot_bits: u8) -> Result<(Interval, Interval), ClipError> {
    let per = period(rot_bits)?;
    let q = quadrant(rot_bits)?;
    let t = if theta >= per { 0 } else { theta };
    let k = t / q;
    let r = t - k * q;
    if r == 0 {
        return quadrant_exact(k);
    }
    let (s, c) = reference(r, rot_bits)?;
    Ok(match k {
        0 => (s, c),
        1 => (c, s.neg()?),
        2 => (s.neg()?, c.neg()?),
        _ => (c.neg()?, s),
    })
}

/// The image of `(sin, cos)` over `[a, b]` with `0 <= a <= b <= 360`
/// degrees, by splitting at the quadrant boundaries.
fn sin_cos_piece(a: i128, b: i128, rot_bits: u8) -> Result<(Interval, Interval), ClipError> {
    let q = quadrant(rot_bits)?;
    let mut cuts: Vec<i128> = Vec::with_capacity(6);
    cuts.push(a);
    for k in 1..=4_i128 {
        let cut = k * q;
        if cut > a && cut < b {
            cuts.push(cut);
        }
    }
    cuts.push(b);

    let mut sin_acc: Option<Interval> = None;
    let mut cos_acc: Option<Interval> = None;
    for pair in cuts.windows(2) {
        let (s0, c0) = sin_cos_point(pair[0], rot_bits)?;
        let (s1, c1) = sin_cos_point(pair[1], rot_bits)?;
        let s = s0.hull(s1);
        let c = c0.hull(c1);
        sin_acc = Some(match sin_acc {
            Some(v) => v.hull(s),
            None => s,
        });
        cos_acc = Some(match cos_acc {
            Some(v) => v.hull(c),
            None => c,
        });
    }
    let sin = sin_acc.ok_or(ClipError::Empty)?;
    let cos = cos_acc.ok_or(ClipError::Empty)?;
    Ok((clamp_unit(sin)?, clamp_unit(cos)?))
}

/// The enclosure of `(sin, cos)` over an angle interval in angle Q units.
///
/// An interval at least a full period wide returns `[-1, 1]` for both, which
/// is the whole image and therefore the only honest answer.
pub fn sin_cos(angle: Interval, rot_bits: u8) -> Result<(Interval, Interval), ClipError> {
    if angle.is_empty() {
        return Ok((Interval::empty(), Interval::empty()));
    }
    if magnitude(angle)? > MAX_ANGLE_Q {
        return Err(ClipError::AngleRange);
    }
    let per = period(rot_bits)?;
    let unit = Interval::new(-ONE, ONE).map_err(|_| ClipError::Overflow)?;
    let span = angle
        .high
        .checked_sub(angle.low)
        .ok_or(ClipError::Overflow)?;
    if span >= per {
        return Ok((unit, unit));
    }
    let lo = angle.low.rem_euclid(per);
    let hi = angle.high.rem_euclid(per);
    if lo <= hi {
        sin_cos_piece(lo, hi, rot_bits)
    } else {
        // The interval wraps the period boundary: hull the two images.
        let (s0, c0) = sin_cos_piece(lo, per, rot_bits)?;
        let (s1, c1) = sin_cos_piece(0, hi, rot_bits)?;
        Ok((clamp_unit(s0.hull(s1))?, clamp_unit(c0.hull(c1))?))
    }
}
