# SPEC — clipspan

Date: 2026-12-30. Lane: L5 of the motion program (`clipspan`).
Written before the implementation. Amendments, if any, are listed in §12.

## 0. What this crate claims, in one sentence

Given a canonical BVH clip (`bvh-canon` 0.1.0) and per-joint **declared**
angle bands, clipspan certifies that the end-effector of one FK chain stays
inside an interval box over a declared frame range — and the box is computed
with exact integer arithmetic and outward rounding at every step.

It does **not** claim that two engines will play the same motion, that a pose
is reachable, that a motion looks right, or that a band is a physical
tolerance. The claim is *certified containment inside a declared band*, and
the band is data in the report.

## 1. Lane registration and kill condition

Registered in `.research-cache/camel/motion/SYNTHESIS.md` (third lens, grok):

> **L5 clipspan**: FK-chain interval propagation (rational-rotations x
> interval-core x fidelity-cert enclosure pattern). Falsifier: one public BVH
> walk, one chain — certified end-effector interval must contain
> high-precision ground-truth FK. Cheapest new physics-grade cert crate.

The lane dies if the pre-registered containment proof (§9) misses on any
frame of the fetched ACCAD fixtures or of the seeded synthetic chains, or if
the width gate (§10) shows the enclosure is so loose it never excludes
anything. A miss is documented as a counterexample; it is not explained away.

## 2. Inputs and their declared readings

| input | source | what is declared, not assumed |
|---|---|---|
| clip | `bvh_canon::Bvh` (parsed by `bvh-canon` 0.1.0) | joint names, channel names **and their order**, offsets, frames, frame time, every value, as exact decimals |
| chain | a terminal node name | the root-to-terminal path; the crate refuses a name that is absent or not unique |
| bands | `pose_band_cert::BandSet` | one band per rotation column: channel, half-open frame range, exact rational epsilon, unit from `pose_band_cert`'s closed table |
| units | `pose_band_cert::Unit` | the fixed-point width each column is read at; a BVH file declares no unit, so every column is read in an **unlabelled file unit** (`q8-unit` / `q16-unit` / `q24-unit`), never in degrees or millimetres |

### 2.1 Rotation order

The Euler order is **read from the file's `CHANNELS` line**, never assumed.
A joint declaring `CHANNELS 3 Zrotation Xrotation Yrotation` composes
`R = Rz · Rx · Ry` — the declaration order is the matrix-product order,
left to right, applied to a column vector. A joint declaring a different
order composes a different rotation, and the report carries the order it
read.

### 2.2 Angle units

BVH rotation channel values are read as **degrees**, which is the BVH
convention and not something the file states. This crate declares that
reading, does not hide it, and the independent oracle of §9 uses the same
reading. A file that wrote radians into a rotation channel would be read
wrong by both, and nothing here would notice.

### 2.3 Band semantics

A band is a tolerance on a rotation channel, in the channel's declared
file unit. For a governed `(column, frame)` the certified angle set is

    { a : |a - v| <= eps }   for every v in the enclosure of the file's value

so a **zero band** certifies the file's own quantised angles and nothing
wider, and a **non-zero band** certifies every angle a consumer might
interpolate to inside the band. This is the claim L4's degraded mode needs.

## 3. Fixed-point formats

| quantity | scale | why |
|---|---|---|
| position, offset, scale | `2^pos_bits`, `pos_bits` from the position column's declared unit | one unit is `2^-pos_bits` file units |
| angle | `2^rot_bits`, `rot_bits` from the rotation column's declared unit | the band is declared in this unit |
| trig (cos, sin) | `2^TRIG_BITS`, `TRIG_BITS = 30` | an enclosure of a value in `[-1, 1]` |
| pi | `2^PI_BITS`, `PI_BITS = 62` | the continued-fraction bracket of §5.1 |

Every endpoint is an `i128` integer carried in an `interval_core::Interval`.
No `f32`, no `f64`, no `unsafe`, anywhere in `src/` — including the
stamp of §13's amendment 3, which carries two `u64` counts and no float.

Declared limits, refused rather than rounded:
`MAX_ANGLE_Q = 2^40` (angle endpoints, in angle Q units) and
`MAX_TERMS = 48` (Taylor terms before a refusal).

## 4. Per-channel Q from the declared range

`RESULTS-L2.md` §9.1 left open that a Q format chosen **per channel from the
data's declared range** would cut the enclosure cost that refused 29 % of
L2's in-band cases. clipspan implements the choice and measures it.

`qpolicy::fit(kind, declared_range, eps)` picks the **coarsest** unit from
`{q8, q16, q24}` (unlabelled flavour) such that

1. the declared range `[min, max]` fits in `i64` at that width, and
2. one unit of that width is at most `eps / 4`, so the source enclosure
   never exceeds a quarter of the band it is measured against.

A zero band has no width to respect, so the policy picks the finest unit
(`q24-unit`). The chosen unit of every column is in the report, and the
enclosure cost is reported in §11.

## 5. Trigonometric enclosure

`interval-core` 0.1.2 ships `sqrt`, `pow_int` and `exp`, and **no**
`sin` or `cos`. `deterministic-transcendental` 0.1.2 exists but declares
`rust-version = 1.86`, which breaks this lane's MSRV 1.70 gate, so this
crate implements its own enclosure: **continued-fraction range reduction
plus an alternating Taylor series with a rigorous remainder**, all in
outward-rounded `i128` intervals. The approach is documented here because
it is a soundness claim, not an implementation detail.

### 5.1 The pi bracket

The simple continued fraction of pi is declared as data:

    pi = [3; 7, 15, 1, 292, 1, 1, 1, 2, 1, 3, 1, 14, 2, 1, 1, 2, 2, 2, 2, 1, 84, 2]

Convergents of a simple continued fraction **alternate** around the value:
`p_{2k}/q_{2k} < x < p_{2k+1}/q_{2k+1}`. This crate computes the
convergents at run time from the declared partial quotients and takes
index 20 (below) and index 21 (above) as the bracket:

    lo = 21053343141 / 6701487259      hi = 1783366216531 / 567663097408

The bracket is then rounded **outward** to `2^PI_BITS`, so the interval
carries both the convergent gap and the rounding. `tests/trig.rs` checks the
determinant identity `p_n q_{n-1} - p_{n-1} q_n = (-1)^{n-1}`, which is what
makes the alternation a theorem about these numbers rather than an assertion,
and `tools/containment.py` checks the bracket against `mpmath` at 50 digits.

### 5.2 Reference angle

For a rational degree angle `r` in `(0, 90)`, the radian argument is

    x = r * pi / 180

computed as an interval: `x_q = r · pi_q · 2^TRIG_BITS / (2^PI_BITS · 180 · 2^rot_bits)`,
with every division outward. Because `x` is monotone in `pi` and `pi` is an
interval, `x` is an interval that contains the true argument.

### 5.3 The series and its remainder

For `y = x` in `[0, pi/2] ` (`y < 2`):

    sin(y) = sum_k (-1)^k y^(2k+1) / (2k+1)!
    cos(y) = sum_k (-1)^k y^(2k)   / (2k)!

The term ratio for `sin` is `y^2 / ((2k+2)(2k+3)) <= 4/6 < 1`, so the terms
decrease from `k = 0`. The term ratio for `cos` is `y^2 / ((2k+1)(2k+2))`,
which is `>= 1` at `k = 0` and `< 1/3` from `k = 1`; the `cos` loop
therefore always evaluates at least `k = 0` and `k = 1` before it is
allowed to truncate. In both cases the tail is an alternating series with
decreasing terms, so

    |remainder after term N| <= |term N+1|

and the enclosure is `S_N ± |term N+1|`, with `S_N` accumulated in
outward-rounded interval arithmetic and the widening applied to both
endpoints. Truncation happens when `|term N+1| <= 1` unit of `2^TRIG_BITS`
(about `10^-9`), or the loop refuses at `MAX_TERMS`.

Both enclosures are finally intersected with `[-1, 1]`. That intersection is
**sound**, not a fudge: the true value of `sin` and `cos` is provably in
`[-1, 1]`, so intersecting an enclosure with a set that provably contains the
true value can only remove values that are not the answer.

### 5.4 Interval image

An angle interval is reduced modulo 360 (outward-safe: reduction of an
integer is exact), split at the multiples of 90 that fall inside it, and on
each closed quadrant piece both `sin` and `cos` are **monotone** — that is
the rational-slope fact this crate relies on, since `cos`'s sign is constant
on a quadrant and `sin`'s derivative is `cos`. A monotone function's image
over an interval is the hull of its endpoint values, so each piece needs two
point evaluations, and the pieces are hulled. An interval at least 360 wide
returns `[-1, 1]` for both.

Angles that are exact multiples of 90 take an exact table (`0`, `±1`) with
zero width.

## 6. Rotation matrices and composition

An interval rotation is a 3x3 matrix of `interval_core::Interval` at
`2^TRIG_BITS`:

    about x: [[1,0,0],[0,c,-s],[0,s,c]]
    about y: [[c,0,s],[0,1,0],[-s,0,c]]
    about z: [[c,-s,0],[s,c,0],[0,0,1]]

Composition `A · B` is the usual triple sum, each product scaled back by
`2^TRIG_BITS` with an outward division. Applying a matrix to a vector at
`2^pos_bits` scales the same way. Nothing wraps: `interval-core` returns
`Overflow` / `Underflow` and this crate refuses.

### 6.1 The exact path (`rational-rotations`)

A rotation by `theta` has a rational unit quaternion **iff** `tan(theta/2)`
is rational. A decimal degree angle in a BVH file almost never satisfies
that, so the exact path is narrow, and this crate says so rather than
pretending otherwise. `exact::axis_rotation` returns a
`rational_rotations::Rot3` exactly when the joint's angle interval is a
**point** whose value is a multiple of 180 in angle Q units:

* `0 mod 360` → `Rot3::identity()`
* `180 mod 360` → the half-turn `(0, e_axis)`, which is rational
* anything else → `None`, and the joint takes the interval path

A chain is `ChainMode::Exact` only when **every** link's rotation is exactly
representable and every band on the chain is zero. Then the accumulated
rotation is composed with `Rot3::compose_checked` (exact, drift-free), the
position is accumulated in `rational_rotations::Rational`, and the box is a
point up to the final outward rounding to `2^pos_bits`. Otherwise the chain
is `ChainMode::Interval`. The mode is in the report.

## 7. Forward kinematics

For a chain `root = j0, j1, ..., jn = terminal`:

    R_w(j0) = R_local(j0)                     p_w(j0) = t(j0)
    R_w(ji) = R_w(j(i-1)) · R_local(ji)       p_w(ji) = p_w(j(i-1)) + R_w(j(i-1)) · (S_w(j(i-1)) ⊙ t(ji))
    S_w(ji) = S_w(j(i-1)) ⊙ S_local(ji)

where `t(j) = offset(j) + position_channels(j)` and `⊙` is componentwise
multiplication. `S` is the accumulated scale; a chain with no scale channels
carries `S = 1` and the product is the identity. The end-effector is
`p_w(terminal)`.

## 8. Output

* a **per-frame** end-effector interval box `(x, y, z)` at `2^pos_bits`;
* the **CLIPSPAN**: the hull over the declared frame range of every per-frame
  box, per axis — a box containing every per-frame box;
* the digest of the declared inputs: the clip digest from `bvh-canon` and the
  band-table digest from `pose_band_cert::BandSet`;
* `honest_core::Cert` rows bound the way L2's `BandReport` binds them: one
  `clipspan/axis-width` certificate per axis in the position column's unit,
  `rule: None`, because they are measured and not composed;
* a `honest_core::Verdict`. `ACCEPT` means the boxes were computed and are
  sound; a refusal names why. `verify()` recomputes the whole report and
  compares it field by field.

Refusals use `honest-core`'s closed vocabulary only: `REFUSE-MALFORMED` for
a declaration that breaks a rule here, `REFUSE-INFEASIBLE` for arithmetic
that left `i128`, `REFUSE-UNCERTIFIED-CLAIM` for a chain or column no
declaration covers, `COULD-NOT-LOOK` for an absent terminal. A
motion-specific refusal would be an `honest-core` minor version, which this
lane was told not to make.

## 9. Pre-registered containment proof (the acceptance gate)

`tools/ground_truth.py` is an **independent** implementation: its own BVH
tokenizer, its own channel-order reader, its own FK, in `mpmath` at 50
decimal digits. It shares no code with the crate. It parses **the same file**
the crate parsed.

Requirement, pre-registered:

* **C1** every true end-effector position of every frame of the fetched ACCAD
  fixtures, for every certified chain, lies inside the certified per-frame
  box;
* **C2** the same for **at least 20 seeded synthetic chains of depth 8**;
* **C3** every true position lies inside the CLIPSPAN;
* **C4** zero misses, at a zero band and at the declared ladder bands.

A single miss kills the lane. The counterexample is then reported with the
frame, the true position and the box.

## 10. Pre-registered width gate (the anti-decorative gate)

A certificate that contains everything certifies nothing. Two measurements,
both reported:

* **W1** median per-frame box width per axis, against the true motion range
  of the end-effector over the clip, per axis.
* **W2** an **exclusion probe**: the ground truth is recomputed with the
  deepest joint's X rotation perturbed by +10 degrees. The fraction of frames
  in which the perturbed position falls **outside** the certified box is
  reported. If that fraction is zero, the enclosure is decorative and the
  lane says so loudly. A certified cell can carry that measurement as a
  stamp, which §13's amendment 3 declares.

## 11. Enclosure cost

Reported per clip: the source enclosure width of every column in its Q units
and in file units, and the share of the certified box width attributable to
the source enclosure rather than to the band. This is L2's open question,
measured on real data instead of argued.

## 12. Gates

| gate | rule |
|---|---|
| `#![forbid(unsafe_code)]` | present; no `unsafe` in `src/` |
| no floats in a decision path | `#![deny(clippy::float_arithmetic)]`; no `f32`/`f64` in `src/` at all — the stamp holds two `u64` counts (amendment 3) |
| MSRV | `rust-version = "1.70"`; `cargo +1.70 test` with `Cargo.lock` moved aside, restored byte-identically |
| `cargo test` / `cargo test --release` | green |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| goldens | JSON reports pinned by SHA-256; a test never regenerates one |
| dependencies | family crates by version only; no path dependencies, no git remotes |
| corpus | fetched by `tools/fetch_fixtures.py`, never vendored |

## 13. Amendments

1. **§4's per-column Q choice is exposed, not wired into the recursion.**
   `qpolicy::fit(range, eps)` and `QPolicy` implement the declared rule and
   are unit-tested, but `certify()` reads every column at the `Spec`'s single
   declared unit, and the report carries that unit rather than a per-column
   table. Reason: the band table is declared in one unit
   (`AngleBands.unit`), and mixing per-column widths would change the band
   semantics and the report schema beyond this lane's scope. The campaign
   measures the policy's effect instead of arguing it: the unit sweep of
   §11 runs the same chains at `q8`/`q16`/`q24`, and `RESULTS-L5.md` reports
   the source-enclosure cost at each width. The `kind` parameter of §4's
   sketch was dropped: only the unlabelled flavour is offered, so there is
   no kind to choose.
2. **§8 gains one measured certificate.** Alongside the three
   `clipspan/axis-width` certificates, the report carries a
   `clipspan/source-width` certificate bounding the widest source enclosure
   in the rotation column's unit, `rule: None`. Reason: §11's enclosure cost
   needs a digest-bound carrier; it is measured, not composed, so it binds
   the same way the axis widths do.

3. **§10's width gate gains a per-cell stamp, and the stamp is an
   input.** A certified cell can carry a stamp that says whether its box
   excluded anything: `exercised` when the exclusion probe pushed the
   end-effector outside the certified box on at least one frame,
   `decorative` when it did not, and `unknown` when no fraction was
   measured. The crate does **not** run the probe. It has no independent
   forward-kinematics oracle — §9's oracle is a separate program at fifty
   decimal digits — so an in-crate probe would recompute the end-effector
   with the same intervals that produced the box under test, and outward
   enclosures are wide by construction: such a probe finds fewer exclusions
   than the campaign's oracle does, and can read an exercising cell as
   decorative or the reverse. The measured exclusion counts are therefore an
   **input** — frames excluded over frames probed, two `u64` integers —
   and the crate classifies them: zero excluded is `decorative`, a positive
   count no greater than the count probed is `exercised` carrying both,
   and an absent, zero-denominator or more-excluded-than-probed pair is
   `unknown`. A zero denominator is never read as zero exclusions.
   The stamp is additive: `ClipspanReport::to_json()` is unchanged byte for
   byte — the goldens of §12 pin it — and the stamp travels in a separate
   document, `ClipspanReport::stamp_json()`, that carries the report's own
   fields plus a `stamps` array. The identity of a cell is the report's own
   digests: `chain_digest` binds the path, `bands_digest` the band table,
   `clip_digest` the clip, so a stamp aligns to a certification without this
   crate inventing an identifier. The stamp carries no float at all: it is a
   pair of integers, the crate computes nothing with it and asserts no
   bound with it, and §3 stands exactly as written.

A sign bug in `exact::rot3_matrix`'s diagonal entries (found by the new
`tests/exact.rs` before the campaign ran, fixed before any containment cell
was certified) is recorded in `RESULTS-L5.md`; it is a correction to the
implementation, not a change to this spec.
