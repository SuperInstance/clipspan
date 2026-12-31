//! # clipspan
//!
//! FK-chain interval propagation over a canonical BVH clip.
//!
//! Given a clip (`bvh-canon` 0.1.0) and **declared** per-joint angle bands,
//! clipspan certifies that one bone's end-effector stays inside an interval
//! box over a declared frame range, computed with exact integer arithmetic
//! and outward rounding at every step.
//!
//! ## What the crate does
//!
//! - [`chain`]: the root-to-terminal path, with the file's own channel
//!   declaration order.
//! - [`bands`]: declared angle bands, in `pose-band-cert`'s vocabulary and
//!   under its digest.
//! - [`qpolicy`]: the fixed-point width of a column, chosen from its
//!   declared range and its band.
//! - [`pi`] and [`trig`]: the continued-fraction bracket of pi and the
//!   outward `sin`/`cos` enclosures built on it.
//! - [`rot`]: interval rotation matrices and their composition.
//! - [`exact`]: the exact `rational-rotations` path, where the angles admit
//!   one.
//! - [`fk`]: the recursion, per frame, and the clipspan union.
//! - [`report`]: the certificates, the digests and the verdict.
//! - [`stamp`]: the per-cell exercised/decorative stamp, and the stamped
//!   document that carries it.
//! - [`synth`]: seeded synthetic chains, written as BVH text.
//!
//! ## What the crate does not claim
//!
//! It does not claim that two engines will play the same motion, that a pose
//! is reachable, that a clip is good, or that a band is a physical tolerance.
//! A BVH file declares no unit, so every bound here is in an unlabelled file
//! unit. It certifies no retargeting, no IK, no skinning, no contact and no
//! physics. The claim is *certified containment inside a declared band*, and
//! the band is data in the report.
//!
//! ## Example
//!
//! ```no_run
//! use clipspan::{bands, certify, chain, Spec};
//! use fidelity_cert::Rational;
//! use pose_band_cert::{FrameRange, Unit};
//!
//! let bytes = std::fs::read("motion.bvh").unwrap();
//! let bvh = bvh_canon::Bvh::parse(&bytes).unwrap();
//! let path = chain::build(&bvh, "lhand").unwrap();
//! let frames = FrameRange::new(0, u64::from(bvh.motion.frames)).unwrap();
//! let declared = bands::declare(&path, frames, &Rational::zero(), Unit::Q16_UNIT).unwrap();
//! let spec = Spec { frames, pos_unit: Unit::Q16_UNIT, rot_unit: Unit::Q16_UNIT };
//! let (report, boxes) = certify(&bvh, &path, &declared, &spec).unwrap();
//! assert!(report.verdict.accepted());
//! assert_eq!(boxes.boxes.len() as u64, frames.len());
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::float_arithmetic)]

pub mod bands;
pub mod chain;
pub mod error;
pub mod exact;
pub mod fk;
pub mod pi;
pub mod qarith;
pub mod qpolicy;
pub mod report;
pub mod rot;
pub mod stamp;
pub mod synth;
pub mod trig;

pub use crate::bands::{declare, AngleBands};
pub use crate::chain::{Chain, Link};
pub use crate::error::ClipError;
pub use crate::fk::{propagate, ChainBoxes, ChainMode, EnclosureCost, Spec, Widest};
pub use crate::qpolicy::QPolicy;
pub use crate::report::{
    boxes_json, certify, hex, verify, ClipspanReport, KIND_AXIS_WIDTH, KIND_SOURCE_WIDTH,
    REPORT_SCHEMA,
};
pub use crate::rot::{Axis, IMat3};
pub use crate::stamp::{CellId, CellStamp, CellStampEntry, STAMP_SCHEMA};
pub use crate::trig::{sin_cos, MAX_ANGLE_Q, ONE, TRIG_BITS};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
