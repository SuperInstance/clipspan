# NOTES — the 0.1.1 stamp

This file records the two design decisions behind the per-cell stamp, and
the reasons for them. Neither is a thing a reader of the API can see.

## 1. The stamp is additive, because `to_json()` is pinned

The crate's goldens are JSON reports pinned by SHA-256, and a test never
regenerates one. `tests/goldens.rs` renders a report in process and
compares it byte for byte with the pinned file, so `to_json()` is not free
to change: it is published bytes. 0.1.0 published three such files, and a
0.1.1 that altered the report's serialization would silently move the
certificate's bytes and break every downstream reader that pinned them.

So the stamp does not touch `to_json()`. It is exposed in three additive
ways:

* `CellStamp`, the classification, with `is_exercised()`,
  `is_decorative()`, `is_unknown()` and `fraction()`;
* `CellStampEntry`, one cell's stamp, with the same accessors;
* `ClipspanReport::stamp_json()`, a **separate document** that carries the
  report's own fields unchanged and appends one `stamps` array.

`stamp_json()` builds its fields from `to_json()` itself, so the report's
fields in the stamped document are the report's fields by construction, not
by a second copy that could drift. The regression guard is in
`tests/stamp.rs`: `to_json()` is compared byte for byte with the report
object inside the 0.1.0 pinned golden, and the stamped document is compared
with a new pinned golden of its own.

## 2. The fraction is an input, not a probe

SPEC §10's second measurement is an exclusion probe: perturb the deepest
joint's X rotation by ten degrees, recompute the end-effector, and count
the frames whose perturbed position falls outside the certified box. A
fraction of zero means the box excluded nothing, and the certificate is
decorative.

The obvious thing for this crate to do would be to run that probe. It does
not, for two reasons.

**The crate has no oracle to perturb against.** The crate's own forward
kinematics is the thing being measured; recomputing the end-effector
inside the crate means recomputing it with the same intervals and the same
outward rounding that produced the box under test. That answers a weaker
question than the campaign's does, and it can answer it wrongly: outward
enclosures are wide by construction, so an in-crate probe tends to find
fewer exclusions than a high-precision oracle does, and a cell that the
oracle says excludes nothing can look exercised from inside. SPEC §9's
oracle is a separate program at fifty decimal digits, with no shared code,
and it is the measurement the width gate is written against.

**The crate's value is its bounds, and the probe is not a bound.** Every
number this crate certifies is an exact integer with outward rounding.
A probe is a perturbation of a *hypothesis* about the clip, and it belongs
to whoever is testing the hypothesis — here, the campaign that measures the
width gate over the fetched corpus and the seeded synthetic chains.

So the measured fraction is an **input**. The crate classifies it and does
nothing else:

| measured exclusion fraction | stamp |
|---|---|
| exactly zero | `Decorative` |
| above zero, at most one | `Exercised(fraction)` |
| absent | `Unknown` |
| not a number, negative, or above one | `Unknown` |

The last row is the loud one. A fraction of frames excluded outside
`[0, 1]` is not a measurement, and `Unknown` is the no-claim state, so
the crate refuses to read one as a verdict. A NaN is the case that matters
most: it must never be mistaken for zero, or a cell nobody measured would
be published as a cell that excluded nothing.

## 3. The cell identity is the report's own digests

A stamp has to attach to something. The published report type does carry a
stable identity for a certified cell, so nothing had to be invented:

* `chain_digest` binds the root-to-terminal path — the chain's links, their
  kinds, their offsets and the column indices they read;
* `bands_digest` binds the declared band table, so the same chain read at
  a different band is a different cell with a different box;
* `clip_digest` binds the clip.

`CellId` is those three digests plus the terminal's name, and
`ClipspanReport::cell_id()` returns the report's own. A stamp therefore
aligns to a certification without the crate minting an identifier of its
own, and two cells with the same identity are the same certification.

## 4. No floats: the stamp is two integers

`CellStamp::Exercised` carries `{num: u64, den: u64}` — frames excluded
over frames probed — because an exclusion measurement IS a pair of counts.
The root review rejected the predecessor's `f64` payload: it would have
forced an amendment to this crate's published “no `f32`/`f64` in `src/`”
identity for a type that cannot even exist in the domain of the input.
Consequences kept honest:

* classification is integer-exact: `(0, d>0)` is decorative, `(n, d)` with
  `0 < n <= d` is exercised, `(n, 0)` and `(n>d)` are Unknown;
* the stamped document renders the fraction as `{"num":n,"den":d}`, two
  integers in the family's integers-only JSON writer — no decimal-string
  encoding of a float anywhere;
* `#![deny(clippy::float_arithmetic)]` still holds, and `src/` contains no
  `f64` token outside doc prose.

## 5. Staging status

The 0.1.1 tree was a staged build with `publish = false` in the working
`Cargo.toml`. That version was subsequently root-gated and published as
**0.1.1** on crates.io; the published manifest has `publish = true`. This
packaging patch is **0.1.2** and ships `LICENSE-MIT` and `LICENSE-APACHE`.

Note that `cargo package` refuses a source tree that already contains
`Cargo.toml.orig` — cargo generates that file itself when it packages. It
is kept here because it is the author's manifest as the registry sees it,
but it must be moved aside before packaging. With it moved aside,
`cargo package` succeeds and packs the stamp module, the new test target
and the stamped golden with the rest of the crate.
