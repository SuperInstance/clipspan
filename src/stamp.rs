//! The per-cell stamp: whether a certified box excluded anything at all.
//!
//! A certified end-effector box that contains every point it is asked about
//! proves nothing. That question is answered by an **exclusion probe**: the
//! deepest joint's X rotation is perturbed by ten degrees, the end-effector
//! is recomputed, and the fraction of frames whose perturbed position falls
//! **outside** the certified box is counted. A fraction of zero means the box
//! excluded nothing, and the certificate is *decorative*.
//!
//! This module does not run that probe and does not compute a fraction. The
//! crate has no independent forward-kinematics oracle to compare against —
//! the containment oracle of `SPEC.md` §9 is a separate program — so an
//! in-crate probe could only answer a weaker question than the campaign's
//! does. The fraction is therefore an **input**, given as an exact rational
//! (frames excluded over frames probed): the consumer supplies the counts it
//! measured, and this module only classifies them.
//!
//! * a numerator of exactly zero (with a positive denominator) is `Decorative`;
//! * a positive fraction no greater than one is `Exercised`, carrying it;
//! * no fraction, a zero denominator, or a fraction above one is `Unknown`.
//!
//! Nothing here changes a certificate. `ClipspanReport::to_json()` is
//! untouched, byte for byte; the stamp is a **separate document**, built by
//! `ClipspanReport::stamp_json()`, that carries the report's own fields
//! unchanged and one `stamps` array beside them.
//!
//! The fraction is exact throughout: two `u64` counts, never a float. The
//! crate publishes no `f32` or `f64` in any path, and the stamp needs none —
//! an exclusion measurement is a pair of integers by nature.

use honest_core::Digest;
use motion_replay_cert::Json;

use crate::report::{hex, ClipspanReport};

/// The schema tag every stamped cell carries.
pub const STAMP_SCHEMA: &str = "clipspan/stamp/v0";

/// The label of a stamp that says the enclosure excluded something.
pub const STAMP_EXERCISED: &str = "exercised";

/// The label of a stamp that says the enclosure excluded nothing.
pub const STAMP_DECORATIVE: &str = "decorative";

/// The label of a stamp that makes no claim either way.
pub const STAMP_UNKNOWN: &str = "unknown";

/// What one certified cell measured: exercised, decorative, or unknown.
///
/// The variant `Exercised` carries the fraction of frames the exclusion
/// probe pushed outside the certified box, exactly as the consumer counted
/// it: `num` frames excluded out of `den` frames probed. The crate
/// classifies the counts and passes them through; it never computes them.
///
/// Build a stamp with `CellStamp::classify()`, which is the only
/// constructor that keeps the invariant that an `Exercised` stamp carries a
/// positive numerator no greater than its denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellStamp {
    /// The probe excluded at least one frame: the enclosure discriminates.
    Exercised {
        /// Frames whose perturbed position fell outside the certified box.
        num: u64,
        /// Frames probed by the exclusion measurement.
        den: u64,
    },
    /// The probe excluded no frame: the enclosure is decorative.
    Decorative,
    /// No fraction was supplied, or the supplied counts could not be
    /// classified. This is the no-claim state, and it is loud: a cell that
    /// was never probed is not a cell that excluded nothing.
    Unknown,
}

impl CellStamp {
    /// Classify measured exclusion counts: `Some((num, den))` where `num`
    /// frames of `den` probed fell outside the certified box.
    ///
    /// * `None` — nothing was measured — is `Unknown`;
    /// * a `den` of zero is `Unknown`: dividing by nothing is not a
    ///   measurement;
    /// * a `num` of exactly zero (with `den` above zero) is `Decorative`;
    /// * counts with `0 < num <= den` are `Exercised`, carrying them;
    /// * `num` above `den` is `Unknown`: more frames excluded than probed
    ///   is not a fraction of frames, and this crate will not guess at one.
    pub fn classify(fraction: Option<(u64, u64)>) -> CellStamp {
        match fraction {
            None => CellStamp::Unknown,
            Some((_, 0)) => CellStamp::Unknown,
            Some((0, _)) => CellStamp::Decorative,
            Some((num, den)) if num <= den => CellStamp::Exercised { num, den },
            Some(_) => CellStamp::Unknown,
        }
    }

    /// Whether the stamp says the enclosure excluded something.
    pub fn is_exercised(&self) -> bool {
        matches!(self, CellStamp::Exercised { num, .. } if *num > 0)
    }

    /// Whether the stamp says the enclosure excluded nothing.
    pub fn is_decorative(&self) -> bool {
        matches!(self, CellStamp::Decorative)
    }

    /// Whether the stamp makes no claim.
    pub fn is_unknown(&self) -> bool {
        matches!(self, CellStamp::Unknown)
    }

    /// The exact counts this stamp carries, if it carries any: excluded
    /// frames over frames probed. A `Decorative` stamp carries the zero it
    /// was classified as, written over one; an `Unknown` stamp carries
    /// nothing.
    pub fn fraction(&self) -> Option<(u64, u64)> {
        match self {
            CellStamp::Exercised { num, den } => Some((*num, *den)),
            CellStamp::Decorative => Some((0, 1)),
            CellStamp::Unknown => None,
        }
    }

    /// The stamp's label: `exercised`, `decorative` or `unknown`.
    pub fn label(&self) -> &'static str {
        match self {
            CellStamp::Exercised { .. } => STAMP_EXERCISED,
            CellStamp::Decorative => STAMP_DECORATIVE,
            CellStamp::Unknown => STAMP_UNKNOWN,
        }
    }
}

/// The identity of one certified cell.
///
/// A cell is one certification: one clip, one chain, one declared band
/// table. The identity is made of the report's own digests, so a stamp
/// aligns to a certification without this crate inventing an identifier:
/// `chain_digest` binds the root-to-terminal path, `bands_digest` binds
/// the band table, and `clip_digest` binds the clip. Two cells with the
/// same identity are the same certification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellId {
    /// The digest of the clip's canonical form.
    pub clip_digest: Digest,
    /// The digest of the declared band table.
    pub bands_digest: Digest,
    /// The digest of the chain declaration.
    pub chain_digest: Digest,
    /// The terminal node the chain ends at.
    pub terminal: String,
}

impl CellId {
    /// The cell's identity as JSON.
    pub fn json(&self) -> Json {
        Json::object(vec![
            ("clip_digest", Json::Str(hex(&self.clip_digest))),
            ("bands_digest", Json::Str(hex(&self.bands_digest))),
            ("chain_digest", Json::Str(hex(&self.chain_digest))),
            ("terminal", Json::Str(self.terminal.clone())),
        ])
    }
}

/// One cell's stamp: which cell it is about, and what it measured.
#[derive(Clone, Debug, PartialEq)]
pub struct CellStampEntry {
    /// Which cell the stamp is about.
    pub cell: CellId,
    /// The stamp itself.
    pub stamp: CellStamp,
}

impl CellStampEntry {
    /// A stamp entry for a cell.
    pub fn new(cell: CellId, stamp: CellStamp) -> CellStampEntry {
        CellStampEntry { cell, stamp }
    }

    /// Whether this cell's stamp says the enclosure excluded something.
    pub fn is_exercised(&self) -> bool {
        self.stamp.is_exercised()
    }

    /// Whether this cell's stamp says the enclosure excluded nothing.
    pub fn is_decorative(&self) -> bool {
        self.stamp.is_decorative()
    }

    /// Whether this cell's stamp makes no claim.
    pub fn is_unknown(&self) -> bool {
        self.stamp.is_unknown()
    }

    /// The entry as JSON.
    ///
    /// The fraction travels as an object of two integers, `{"num":n,
    /// "den":d}` — the family's JSON writer is integers-only by design, and
    /// an exclusion measurement is a pair of integers by nature, so no
    /// value here ever passes through a float that could move a published
    /// digest.
    pub fn to_json(&self) -> Json {
        Json::object(vec![
            ("schema", Json::Str(String::from(STAMP_SCHEMA))),
            ("cell", self.cell.json()),
            ("stamp", Json::Str(String::from(self.stamp.label()))),
            (
                "probe_excluded_fraction",
                match self.stamp.fraction() {
                    Some((num, den)) => Json::object(vec![
                        ("num", Json::Int(i128::from(num))),
                        ("den", Json::Int(i128::from(den))),
                    ]),
                    None => Json::Null,
                },
            ),
        ])
    }
}

impl ClipspanReport {
    /// The identity of the cell this report certifies.
    pub fn cell_id(&self) -> CellId {
        CellId {
            clip_digest: self.clip_digest,
            bands_digest: self.bands_digest,
            chain_digest: self.chain_digest,
            terminal: self.terminal.clone(),
        }
    }

    /// The stamped document: this report's own fields, unchanged, plus a
    /// `stamps` array.
    ///
    /// This is a **separate document** from `to_json()`. The report's
    /// fields are taken from `to_json()` as they are, so the bytes the
    /// certificate already publishes are the bytes this document carries;
    /// the only difference is the array appended after them.
    pub fn stamp_json(&self, stamps: &[CellStampEntry]) -> Json {
        let mut fields = match self.to_json() {
            Json::Object(fields) => fields,
            other => vec![(String::from("report"), other)],
        };
        fields.push((
            String::from("stamps"),
            Json::Array(stamps.iter().map(CellStampEntry::to_json).collect()),
        ));
        Json::Object(fields)
    }
}
