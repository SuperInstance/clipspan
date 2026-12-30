//! The declared continued-fraction bracket of pi.
//!
//! `interval-core` has no `sin` and no `cos`, and the one family crate that
//! could supply them (`deterministic-transcendental` 0.1.2) declares
//! `rust-version = 1.86`, which would break this lane's MSRV 1.70 gate. So
//! this crate bounds pi itself, from the declared simple continued fraction
//!
//! ```text
//! pi = [3; 7, 15, 1, 292, 1, 1, 1, 2, 1, 3, 1, 14, 2, 1, 1, 2, 2, 2, 2, 1, 84, 2]
//! ```
//!
//! Convergents of a simple continued fraction alternate around the value:
//! `p_{2k}/q_{2k} < x < p_{2k+1}/q_{2k+1}`. That is a theorem about the
//! recurrence, not an assertion about these numbers, and
//! `convergent_determinant` below is the identity that makes it one. The
//! crate takes index 20 (below) and index 21 (above) as the bracket and
//! rounds it outward to `2^PI_BITS`.

use interval_core::Interval;

use crate::error::ClipError;
use crate::qarith::{div_point, point, pow2};

/// The declared partial quotients of pi's simple continued fraction.
pub const PI_CF: [i128; 22] = [
    3, 7, 15, 1, 292, 1, 1, 1, 2, 1, 3, 1, 14, 2, 1, 1, 2, 2, 2, 2, 1, 84,
];

/// A convergent as an exact rational `(num, den)`.
pub type Convergent = (i128, i128);

/// The convergent index this crate takes as the lower bound.
pub const PI_BELOW_INDEX: usize = 20;

/// The convergent index this crate takes as the upper bound.
pub const PI_ABOVE_INDEX: usize = 21;

/// The scale the bracket is carried at.
pub const PI_BITS: u32 = 62;

/// The `n`-th convergent `p_n / q_n` of the declared continued fraction.
pub fn convergent(n: usize) -> Result<(i128, i128), ClipError> {
    if n >= PI_CF.len() {
        return Err(ClipError::Overflow);
    }
    let (mut p_prev, mut p_cur) = (0_i128, 1_i128);
    let (mut q_prev, mut q_cur) = (1_i128, 0_i128);
    for a in PI_CF.iter().take(n + 1) {
        let p = a
            .checked_mul(p_cur)
            .and_then(|v| v.checked_add(p_prev))
            .ok_or(ClipError::Overflow)?;
        let q = a
            .checked_mul(q_cur)
            .and_then(|v| v.checked_add(q_prev))
            .ok_or(ClipError::Overflow)?;
        p_prev = p_cur;
        p_cur = p;
        q_prev = q_cur;
        q_cur = q;
    }
    Ok((p_cur, q_cur))
}

/// The determinant identity `p_n q_{n-1} - p_{n-1} q_n = (-1)^{n-1}`.
///
/// This is what makes the alternation of the convergents a theorem: the
/// successive convergents straddle the value, and the sign of this
/// determinant is what says which side each one is on.
pub fn convergent_determinant(n: usize) -> Result<i128, ClipError> {
    if n == 0 || n >= PI_CF.len() {
        return Err(ClipError::Overflow);
    }
    let (p, q) = convergent(n)?;
    let (pp, qp) = convergent(n - 1)?;
    let left = p.checked_mul(qp).ok_or(ClipError::Overflow)?;
    let right = pp.checked_mul(q).ok_or(ClipError::Overflow)?;
    left.checked_sub(right).ok_or(ClipError::Overflow)
}

/// The declared bracket, as exact rationals `(num, den)` below and above.
pub fn bracket_rationals() -> Result<(Convergent, Convergent), ClipError> {
    Ok((convergent(PI_BELOW_INDEX)?, convergent(PI_ABOVE_INDEX)?))
}

/// The bracket of pi at `2^PI_BITS`, rounded outward at both ends.
pub fn pi_interval() -> Result<Interval, ClipError> {
    let ((lo_num, lo_den), (hi_num, hi_den)) = bracket_rationals()?;
    let scale = pow2(PI_BITS)?;
    let lo_scaled = lo_num.checked_mul(scale).ok_or(ClipError::Overflow)?;
    let hi_scaled = hi_num.checked_mul(scale).ok_or(ClipError::Overflow)?;
    let lo = div_point(point(lo_scaled)?, lo_den)?.low;
    let hi = div_point(point(hi_scaled)?, hi_den)?.high;
    Interval::new(lo, hi).map_err(|_| ClipError::Overflow)
}
