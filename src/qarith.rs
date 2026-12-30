//! Outward-rounded fixed-point helpers over `interval_core::Interval`.
//!
//! `interval-core` carries `i128` integer endpoints and rounds outward on
//! division. Every quantity in this crate is a fixed-point number at a
//! declared scale, so the only operations needed are an exact product
//! followed by an outward rescale, and an outward division by a positive
//! integer. Nothing here rounds inward and nothing wraps: `interval-core`
//! returns a typed error and this module turns it into `ClipError::Overflow`.

use interval_core::Interval;

use crate::error::ClipError;

/// A degenerate interval `[v, v]`.
pub fn point(v: i128) -> Result<Interval, ClipError> {
    Interval::new(v, v).map_err(|_| ClipError::Overflow)
}

/// The larger of the two endpoint magnitudes, with a checked absolute value.
pub fn magnitude(iv: Interval) -> Result<i128, ClipError> {
    if iv.is_empty() {
        return Ok(0);
    }
    let low = iv.low.checked_abs().ok_or(ClipError::Overflow)?;
    let high = iv.high.checked_abs().ok_or(ClipError::Overflow)?;
    Ok(low.max(high))
}

/// `2^shift`, refusing rather than wrapping.
pub fn pow2(shift: u32) -> Result<i128, ClipError> {
    1_i128.checked_shl(shift).ok_or(ClipError::Overflow)
}

/// Outward `a / d` for a non-zero integer `d`.
pub fn div_point(a: Interval, d: i128) -> Result<Interval, ClipError> {
    if d == 0 {
        return Err(ClipError::Overflow);
    }
    Ok(a.div(point(d)?)?)
}

/// Outward `(a * b) / 2^shift`: the product, rescaled back to `a`'s scale.
pub fn mul_shr(a: Interval, b: Interval, shift: u32) -> Result<Interval, ClipError> {
    let product = a.mul(b)?;
    if shift == 0 {
        return Ok(product);
    }
    div_point(product, pow2(shift)?)
}

/// Widen `iv` by `margin` on both sides, outward.
pub fn widen(iv: Interval, margin: i128) -> Result<Interval, ClipError> {
    if iv.is_empty() {
        return Ok(iv);
    }
    let low = iv.low.checked_sub(margin).ok_or(ClipError::Overflow)?;
    let high = iv.high.checked_add(margin).ok_or(ClipError::Overflow)?;
    Interval::new(low, high).map_err(|_| ClipError::Overflow)
}

/// The hull of two interval triples, componentwise.
pub fn hull3(a: &[Interval; 3], b: &[Interval; 3]) -> [Interval; 3] {
    [a[0].hull(b[0]), a[1].hull(b[1]), a[2].hull(b[2])]
}

/// Sum a slice of intervals, outward and exact on integers.
pub fn sum(parts: &[Interval]) -> Result<Interval, ClipError> {
    let mut acc = point(0)?;
    for part in parts {
        acc = acc.add(*part)?;
    }
    Ok(acc)
}
