//! Interval rotation matrices and their composition.
//!
//! A rotation is a 3x3 matrix of `interval_core::Interval` at
//! `2^TRIG_BITS`. Composition is the usual triple sum with an outward
//! rescale, so the enclosure of the product contains the product of the
//! enclosures. Every entry of a true rotation matrix is in `[-1, 1]`, so
//! each result is intersected with `[-1, 1]` — sound, because the true
//! entry is provably inside it, and it keeps the enclosure from drifting
//! outward on long chains.

use interval_core::Interval;

use crate::error::ClipError;
use crate::qarith::{mul_shr, point};
use crate::trig::{ONE, TRIG_BITS};

/// Which axis a rotation channel turns about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Axis {
    /// The x axis.
    X,
    /// The y axis.
    Y,
    /// The z axis.
    Z,
}

impl Axis {
    /// A stable name, used in reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }
}

/// A 3x3 matrix of intervals, all at `2^TRIG_BITS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IMat3 {
    /// The entries, row by row.
    pub m: [[Interval; 3]; 3],
}

impl IMat3 {
    /// The identity rotation, exact.
    pub fn identity() -> Result<Self, ClipError> {
        let zero = point(0)?;
        let one = point(ONE)?;
        Ok(IMat3 {
            m: [[one, zero, zero], [zero, one, zero], [zero, zero, one]],
        })
    }

    /// The rotation about the x axis by `(cos, sin)`.
    pub fn about_x(cos: Interval, sin: Interval) -> Result<Self, ClipError> {
        let zero = point(0)?;
        let one = point(ONE)?;
        let neg_sin = sin.neg()?;
        Ok(IMat3 {
            m: [[one, zero, zero], [zero, cos, neg_sin], [zero, sin, cos]],
        })
    }

    /// The rotation about the y axis by `(cos, sin)`.
    pub fn about_y(cos: Interval, sin: Interval) -> Result<Self, ClipError> {
        let zero = point(0)?;
        let one = point(ONE)?;
        let neg_sin = sin.neg()?;
        Ok(IMat3 {
            m: [[cos, zero, sin], [zero, one, zero], [neg_sin, zero, cos]],
        })
    }

    /// The rotation about the z axis by `(cos, sin)`.
    pub fn about_z(cos: Interval, sin: Interval) -> Result<Self, ClipError> {
        let zero = point(0)?;
        let one = point(ONE)?;
        let neg_sin = sin.neg()?;
        Ok(IMat3 {
            m: [[cos, neg_sin, zero], [sin, cos, zero], [zero, zero, one]],
        })
    }

    /// The rotation about `axis` by `(cos, sin)`.
    pub fn about(axis: Axis, cos: Interval, sin: Interval) -> Result<Self, ClipError> {
        match axis {
            Axis::X => Self::about_x(cos, sin),
            Axis::Y => Self::about_y(cos, sin),
            Axis::Z => Self::about_z(cos, sin),
        }
    }

    /// Intersect every entry with `[-1, 1]`. Sound: a true rotation matrix
    /// has every entry in that range.
    pub fn clamp_unit(&self) -> Result<Self, ClipError> {
        let unit = Interval::new(-ONE, ONE).map_err(|_| ClipError::Overflow)?;
        let mut out = *self;
        for row in out.m.iter_mut() {
            for entry in row.iter_mut() {
                let clamped = entry.intersect(unit);
                if clamped.is_empty() {
                    return Err(ClipError::SeriesDidNotConverge);
                }
                *entry = clamped;
            }
        }
        Ok(out)
    }

    /// `self · other`, outward.
    pub fn compose(&self, other: &Self) -> Result<Self, ClipError> {
        let mut out = IMat3 {
            m: [[point(0)?; 3]; 3],
        };
        for i in 0..3 {
            for j in 0..3 {
                let mut acc = point(0)?;
                for k in 0..3 {
                    acc = acc.add(mul_shr(self.m[i][k], other.m[k][j], TRIG_BITS)?)?;
                }
                out.m[i][j] = acc;
            }
        }
        out.clamp_unit()
    }

    /// `self · v`, where `v` is at `2^pos_bits` and the result is too.
    pub fn apply(&self, v: &[Interval; 3]) -> Result<[Interval; 3], ClipError> {
        let mut out = [point(0)?; 3];
        for (i, slot) in out.iter_mut().enumerate() {
            let mut acc = point(0)?;
            for (k, vk) in v.iter().enumerate() {
                acc = acc.add(mul_shr(self.m[i][k], *vk, TRIG_BITS)?)?;
            }
            *slot = acc;
        }
        Ok(out)
    }

    /// The widest entry, as a width in `2^TRIG_BITS` units.
    pub fn widest(&self) -> i128 {
        let mut widest = 0_i128;
        for row in &self.m {
            for entry in row {
                if entry.is_empty() {
                    continue;
                }
                let width = entry.high.saturating_sub(entry.low);
                if width > widest {
                    widest = width;
                }
            }
        }
        widest
    }
}
