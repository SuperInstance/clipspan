//! Declared angle bands, in `pose-band-cert`'s vocabulary.
//!
//! A band is data. This module builds a `pose_band_cert::BandSet` over the
//! rotation columns a chain reads, so the band table a clipspan certificate
//! is issued against is the same table a pose-band-cert report would carry,
//! with the same digest.

use fidelity_cert::Rational;
use pose_band_cert::{Band, BandSet, FrameRange, Unit};

use crate::chain::Chain;
use crate::error::ClipError;

/// The declared bands over one chain's rotation columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AngleBands {
    /// The band table, as `pose-band-cert` holds it.
    pub set: BandSet,
    /// The rotation columns the table governs, in increasing order.
    pub columns: Vec<usize>,
    /// The unit every band is declared in.
    pub unit: Unit,
}

impl AngleBands {
    /// The band table's digest, carried by every report.
    pub fn digest(&self) -> honest_core::Digest {
        self.set.digest()
    }

    /// The band governing `(column, frame)`, if one does.
    pub fn lookup(&self, column: usize, frame: u64) -> Option<&Band> {
        self.set.lookup(column as i32, frame)
    }
}

/// Declare one band per rotation column the chain reads, over `frames`.
///
/// Refuses a band narrower than one unit of its format unless it is exactly
/// zero: a non-zero band the format cannot represent is a declaration this
/// crate cannot honour, not a tolerance to round.
pub fn declare(
    chain: &Chain,
    frames: FrameRange,
    eps: &Rational,
    unit: Unit,
) -> Result<AngleBands, ClipError> {
    let columns = chain.rotation_columns();
    if columns.is_empty() {
        return Err(ClipError::Empty);
    }
    if eps.is_negative() {
        return Err(ClipError::BandBelowResolution);
    }
    if !eps.is_zero() {
        let scale = 1_i128
            .checked_shl(u32::from(unit.frac_bits()))
            .ok_or(ClipError::Overflow)?;
        let scaled = eps.mul_int(scale)?;
        if scaled.ceil() < 1 {
            return Err(ClipError::BandBelowResolution);
        }
    }

    let mut bands = Vec::with_capacity(columns.len());
    for column in &columns {
        bands.push(Band::new(*column as i32, frames, *eps, unit)?);
    }
    let set = BandSet::new(bands)?;
    Ok(AngleBands { set, columns, unit })
}
