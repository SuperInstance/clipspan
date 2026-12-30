//! The exact path: rational `SO(3)` composition where the angles admit it.
//!
//! A rotation by `theta` has a rational unit quaternion **iff**
//! `tan(theta/2)` is rational, so a decimal degree angle in a BVH file
//! almost never qualifies. This module therefore refuses to pretend: it
//! returns an exact `rational_rotations::Rot3` only for a point angle that
//! is a multiple of 180 in angle Q units — `0 mod 360` is the identity and
//! `180 mod 360` is the half-turn `(0, e_axis)`, both rational — and
//! `None` for everything else, which then takes the interval path.

use rational_rotations::{Rational as RRational, Rot3};

use crate::error::ClipError;
use crate::rot::Axis;

/// Whether a point angle is exactly representable as a rational rotation.
///
/// `angle_q` is in angle Q units at `2^rot_bits`. A non-point angle is never
/// exact: the interval path is what covers a band.
pub fn is_exact(angle_low: i128, angle_high: i128, rot_bits: u8) -> Result<bool, ClipError> {
    if angle_low != angle_high {
        return Ok(false);
    }
    let period = 360_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)?;
    let half = 180_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)?;
    let reduced = angle_low.rem_euclid(period);
    Ok(reduced == 0 || reduced == half)
}

/// The exact rotation about `axis` by a point angle, if there is one.
pub fn axis_rotation(
    axis: Axis,
    angle_low: i128,
    angle_high: i128,
    rot_bits: u8,
) -> Result<Option<Rot3>, ClipError> {
    if !is_exact(angle_low, angle_high, rot_bits)? {
        return Ok(None);
    }
    let period = 360_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)?;
    let half = 180_i128
        .checked_shl(u32::from(rot_bits))
        .ok_or(ClipError::Overflow)?;
    let reduced = angle_low.rem_euclid(period);
    if reduced == 0 {
        return Ok(Some(Rot3::identity()));
    }
    let zero = RRational::zero();
    let one = RRational::one();
    let rotation = match axis {
        Axis::X => Rot3::new(zero, one, zero, zero),
        Axis::Y => Rot3::new(zero, zero, one, zero),
        Axis::Z => Rot3::new(zero, zero, zero, one),
    };
    let _ = half;
    Ok(rotation)
}

fn two(v: RRational) -> Option<RRational> {
    RRational::int(2).mul(v)
}

fn sq(v: RRational) -> Option<RRational> {
    v.mul(v)
}

/// The rotation matrix of a rational unit quaternion, exactly.
pub fn rot3_matrix(q: &Rot3) -> Result<[[RRational; 3]; 3], ClipError> {
    let one = RRational::one();
    // m00 = 1 - 2(y^2 + z^2). The doubling happens before the single
    // subtraction from one; subtracting twice flips the diagonal's sign.
    let m00 = sq(q.y)
        .ok_or(ClipError::Overflow)?
        .add(sq(q.z).ok_or(ClipError::Overflow)?)
        .ok_or(ClipError::Overflow)?;
    let m00 = two(m00)
        .and_then(|v| one.sub(v))
        .ok_or(ClipError::Overflow)?;
    let m11 = sq(q.x)
        .ok_or(ClipError::Overflow)?
        .add(sq(q.z).ok_or(ClipError::Overflow)?)
        .ok_or(ClipError::Overflow)?;
    let m11 = two(m11)
        .and_then(|v| one.sub(v))
        .ok_or(ClipError::Overflow)?;
    let m22 = sq(q.x)
        .ok_or(ClipError::Overflow)?
        .add(sq(q.y).ok_or(ClipError::Overflow)?)
        .ok_or(ClipError::Overflow)?;
    let m22 = two(m22)
        .and_then(|v| one.sub(v))
        .ok_or(ClipError::Overflow)?;

    let xy = q.x.mul(q.y).ok_or(ClipError::Overflow)?;
    let xz = q.x.mul(q.z).ok_or(ClipError::Overflow)?;
    let yz = q.y.mul(q.z).ok_or(ClipError::Overflow)?;
    let wz = q.w.mul(q.z).ok_or(ClipError::Overflow)?;
    let wy = q.w.mul(q.y).ok_or(ClipError::Overflow)?;
    let wx = q.w.mul(q.x).ok_or(ClipError::Overflow)?;

    let m01 = two(xy.sub(wz).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;
    let m02 = two(xz.add(wy).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;
    let m10 = two(xy.add(wz).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;
    let m12 = two(yz.sub(wx).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;
    let m20 = two(xz.sub(wy).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;
    let m21 = two(yz.add(wx).ok_or(ClipError::Overflow)?).ok_or(ClipError::Overflow)?;

    Ok([[m00, m01, m02], [m10, m11, m12], [m20, m21, m22]])
}

/// `(floor, ceil)` of a rational, for the final outward rounding to Q.
pub fn floor_ceil(r: &RRational) -> (i128, i128) {
    let floor = r.num.div_euclid(r.den);
    let rem = r.num.rem_euclid(r.den);
    let ceil = if rem == 0 { floor } else { floor + 1 };
    (floor, ceil)
}

/// Convert a `fidelity_cert::Rational` into the exact path's rational.
pub fn from_fidelity(r: &fidelity_cert::Rational) -> Result<RRational, ClipError> {
    RRational::new(r.num(), r.den()).ok_or(ClipError::Overflow)
}
