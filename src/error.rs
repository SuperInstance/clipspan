//! Why this crate refused, and the `honest-core` vocabulary it maps onto.
//!
//! Every refusal here comes from a declaration or from the exact arithmetic,
//! and names which kind of thing went wrong. The codes are `honest-core`'s
//! closed vocabulary, so a consumer that already reads family verdicts reads
//! these without a new parser. A motion-specific refusal would be a new
//! `honest-core` variant, which is a minor version of that crate and not this
//! lane's to make.

use honest_core::Refusal;

/// A declaration or a computation this crate could not honour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipError {
    /// The terminal node name is not in the hierarchy.
    NoSuchNode,
    /// Two nodes carry the terminal name, so the chain is not determined.
    AmbiguousNode,
    /// The declared frame range is empty or reaches past the clip's frames.
    BadFrameRange,
    /// A chain declares position columns in two different fixed-point widths.
    MixedPositionUnits,
    /// A chain declares rotation columns in two different fixed-point widths.
    MixedRotationUnits,
    /// A chain mixes fixed-point widths between its position and rotation
    /// columns in a way no declared unit table entry covers.
    UnknownUnit,
    /// A band is narrower than one unit of its format, and is not zero.
    BandBelowResolution,
    /// A declared band does not govern a column the chain needs.
    Uncovered {
        /// The column no band governs.
        column: usize,
        /// The frame no band governs.
        frame: u64,
    },
    /// An angle endpoint is outside the declared `MAX_ANGLE_Q` limit.
    AngleRange,
    /// The trigonometric series did not reach its declared truncation bound
    /// within `MAX_TERMS` terms, or its terms stopped decreasing.
    SeriesDidNotConverge,
    /// The exact arithmetic left the range `i128` can represent.
    Overflow,
    /// A bound cannot be carried in `honest_core::Value`, which is
    /// `i64 / u64` while this crate's arithmetic is `i128`.
    BoundNotRepresentable,
    /// The clip declares no frames, or the chain has no links.
    Empty,
    /// A scale or position value is outside the range the format can carry.
    ValueOutOfRange {
        /// The offending column.
        column: usize,
    },
    /// A file could not be read or parsed.
    Io,
}

impl ClipError {
    /// The `honest-core` refusal this maps to.
    ///
    /// `Malformed` covers a declaration that breaks a rule of `SPEC.md`;
    /// `Infeasible` covers arithmetic that cannot be represented at all;
    /// `UncertifiedClaim` covers a column or frame no declaration governs.
    pub const fn refusal(self) -> Refusal {
        match self {
            Self::NoSuchNode | Self::Empty => Refusal::UncertifiedClaim,
            Self::AmbiguousNode | Self::MixedPositionUnits | Self::MixedRotationUnits => {
                Refusal::Inconsistent
            }
            Self::Overflow
            | Self::BoundNotRepresentable
            | Self::AngleRange
            | Self::SeriesDidNotConverge => Refusal::Infeasible,
            Self::Uncovered { .. } => Refusal::UncertifiedClaim,
            _ => Refusal::Malformed,
        }
    }

    /// The stable wire code of the refusal this maps to.
    pub const fn code(self) -> &'static str {
        self.refusal().code()
    }
}

impl core::fmt::Display for ClipError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoSuchNode => f.write_str("the terminal node is not in the hierarchy"),
            Self::AmbiguousNode => f.write_str("two nodes carry the terminal name"),
            Self::BadFrameRange => f.write_str("the frame range is empty or past the clip's end"),
            Self::MixedPositionUnits => {
                f.write_str("the chain's position columns declare two fixed-point widths")
            }
            Self::MixedRotationUnits => {
                f.write_str("the chain's rotation columns declare two fixed-point widths")
            }
            Self::UnknownUnit => f.write_str("a unit outside the closed table was declared"),
            Self::BandBelowResolution => {
                f.write_str("a band is narrower than one unit of its format")
            }
            Self::Uncovered { column, frame } => {
                write!(f, "no band governs column {column} at frame {frame}")
            }
            Self::AngleRange => f.write_str("an angle endpoint is outside the declared limit"),
            Self::SeriesDidNotConverge => {
                f.write_str("the trigonometric series did not converge as declared")
            }
            Self::Overflow => f.write_str("the exact arithmetic left the representable range"),
            Self::BoundNotRepresentable => {
                f.write_str("a bound does not fit honest-core's i64/u64 rational")
            }
            Self::Empty => f.write_str("the clip declares no frames, or the chain has no links"),
            Self::ValueOutOfRange { column } => {
                write!(
                    f,
                    "column {column} holds a value outside its declared range"
                )
            }
            Self::Io => f.write_str("the clip could not be read"),
        }
    }
}

impl std::error::Error for ClipError {}

impl From<interval_core::IntervalError> for ClipError {
    fn from(_: interval_core::IntervalError) -> Self {
        ClipError::Overflow
    }
}

impl From<fidelity_cert::CertError> for ClipError {
    fn from(_: fidelity_cert::CertError) -> Self {
        ClipError::Overflow
    }
}

impl From<pose_band_cert::BandError> for ClipError {
    fn from(_: pose_band_cert::BandError) -> Self {
        ClipError::Overflow
    }
}

impl From<bvh_canon::BvhError> for ClipError {
    fn from(_: bvh_canon::BvhError) -> Self {
        ClipError::Io
    }
}
