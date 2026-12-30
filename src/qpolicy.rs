//! Choosing the fixed-point width of a column from its declared range.
//!
//! `RESULTS-L2.md` §9.1 left open that a Q format chosen per channel from
//! the data's declared range would cut the enclosure cost that refused 29 %
//! of L2's in-band cases. This module implements the choice and the report
//! carries what it chose, so the effect can be measured instead of argued.
//!
//! The rule is declared, not fitted: among the unlabelled file-unit widths
//! `{q8, q16, q24}`, take the **coarsest** whose one unit is at most a
//! quarter of the governing band and whose declared range fits `i64`. A
//! zero band has no width to respect, so it takes the finest width.

use fidelity_cert::Rational;
use pose_band_cert::Unit;

use crate::error::ClipError;

/// The candidate widths, coarsest first. Only the unlabelled file-unit
/// flavour is offered: a BVH file declares no unit, so this crate will not
/// name one.
pub const CANDIDATES: [Unit; 3] = [Unit::Q8_UNIT, Unit::Q16_UNIT, Unit::Q24_UNIT];

/// How a column's fixed-point width is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QPolicy {
    /// The caller declares the width, and it is used as declared.
    Declared(Unit),
    /// The width is chosen from the declared range and the governing band.
    FromBand,
}

impl QPolicy {
    /// The width of one column, under this policy.
    ///
    /// `range` is the column's declared range in **file units**, and `eps`
    /// the band that governs it in the same units.
    pub fn resolve(self, range: (i64, i64), eps: &Rational) -> Result<Unit, ClipError> {
        match self {
            QPolicy::Declared(unit) => {
                if !fits_range(range, unit) {
                    return Err(ClipError::ValueOutOfRange { column: 0 });
                }
                Ok(unit)
            }
            QPolicy::FromBand => fit(range, eps),
        }
    }
}

/// Whether a declared range in file units fits `i64` at `unit`'s width.
pub fn fits_range(range: (i64, i64), unit: Unit) -> bool {
    let shift = u32::from(unit.frac_bits());
    let fits = |v: i64| -> bool {
        match i128::from(v).checked_shl(shift) {
            Some(scaled) => i64::try_from(scaled).is_ok(),
            None => false,
        }
    };
    fits(range.0) && fits(range.1)
}

/// Whether one unit of `unit` is at most a quarter of `eps`, exactly:
/// `2^-f <= eps / 4`, which is `4 * den <= num * 2^f`.
pub fn unit_within_quarter_band(unit: Unit, eps: &Rational) -> Result<bool, ClipError> {
    if eps.is_negative() {
        return Err(ClipError::BandBelowResolution);
    }
    if eps.is_zero() {
        return Ok(false);
    }
    let scale = 1_i128
        .checked_shl(u32::from(unit.frac_bits()))
        .ok_or(ClipError::Overflow)?;
    let left = 4_i128.checked_mul(eps.den()).ok_or(ClipError::Overflow)?;
    let right = eps.num().checked_mul(scale).ok_or(ClipError::Overflow)?;
    Ok(left <= right)
}

/// The coarsest candidate width that respects the declared range and the
/// declared band. A zero band takes the finest width.
pub fn fit(range: (i64, i64), eps: &Rational) -> Result<Unit, ClipError> {
    if eps.is_negative() {
        return Err(ClipError::BandBelowResolution);
    }
    if eps.is_zero() {
        let unit = Unit::Q24_UNIT;
        if !fits_range(range, unit) {
            return Err(ClipError::ValueOutOfRange { column: 0 });
        }
        return Ok(unit);
    }
    for unit in CANDIDATES {
        if fits_range(range, unit) && unit_within_quarter_band(unit, eps)? {
            return Ok(unit);
        }
    }
    Err(ClipError::BandBelowResolution)
}
