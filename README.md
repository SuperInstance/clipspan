# clipspan

FK-chain interval propagation over a canonical BVH clip.

Given a clip (`bvh-canon` 0.1.0) and **declared** per-joint angle bands,
clipspan certifies that one bone's end-effector stays inside an interval box
over a declared frame range, computed with exact integer arithmetic and
outward rounding at every step.

The claim is *certified containment inside a declared band*. It is not
"deterministic animation", it is not a reachability claim, and it is not a
physical tolerance: a BVH file declares no unit, so every bound here is in an
unlabelled file unit.

## What it computes

* a per-frame end-effector interval box `(x, y, z)`;
* the **clipspan**: the hull over the declared frame range of every per-frame
  box;
* the digest of the declared inputs — the clip's canonical digest from
  `bvh-canon` and the band table's digest from `pose-band-cert`;
* `honest-core` certificates for each axis of the clipspan, and a verdict
  from `honest-core`'s closed vocabulary.

## How

Rotation order is read from the file's `CHANNELS` line, never assumed.
`interval-core` has no `sin` or `cos`, so the crate bounds pi from its
declared continued fraction, evaluates an alternating Taylor series with a
rigorous remainder in outward-rounded `i128` arithmetic, and splits an angle
interval at the quadrant boundaries where both functions are monotone. Where a
joint's angle is an exact multiple of 180 and its band is zero, the rotation
is an exact rational rotation and `rational-rotations` composes it with no
drift at all.

## Evidence

The acceptance gate is a pre-registered containment proof (`SPEC.md` §9):
an independent `mpmath` oracle at 50 decimal digits (`tools/ground_truth.py`,
no shared code with the crate) recomputes the FK of the same files and checks
every true position against the certified boxes. `tools/containment.py` runs
the campaign over the fetched ACCAD clips and seeded depth-8 synthetic chains,
at a zero band and at a declared ladder of bands, and reports the width and
exclusion-probe measurements that keep the certificate from being decorative.
The measured results, including what failed and what was fixed, are in
`RESULTS-L5.md`.

## Gates

`#![forbid(unsafe_code)]`, no `f32` or `f64` in `src/`, MSRV 1.70,
goldens pinned by SHA-256, family crates by version only.

## Licence

MIT OR Apache-2.0.
