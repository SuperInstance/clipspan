# RESULTS — L5 clipspan

Date: 2026-12-30. Lane: L5 of the motion program. Resumed after the prior
agent was killed mid-flight; the crate source was complete, the test suite,
the containment campaign, the goldens and this report were not. This file
records what was asked, what was measured, what broke, and what was fixed.

**Verdict: the pre-registered containment proof passes. Zero misses in
262,704 frame checks. The width gate is reported loudly: the certificate is
sharp at a zero band and becomes decorative at wide declared bands, exactly
where the band data says it should.**

## 1. Asked vs measured

| asked (SPEC.md) | measured |
|---|---|
| C1: every true end-effector position of every frame of the fetched ACCAD fixtures, every certified chain, inside the per-frame box | 30 cells (2 clips × 3 chains × 5 band rungs), 216,000 frames, **0 box misses, 0 span misses** |
| C2: the same for ≥20 seeded synthetic depth-8 chains | 28 chains (24 interval + 4 exact flavour), 140 cells, 3,360 frames, **0 misses** |
| C3: every true position inside the CLIPSPAN | 0 span misses across all 182 cells |
| C4: zero misses at a zero band and at the declared ladder bands | ladder {0, 1/64, 1/8, 1/2, 2} degrees: 43,872 frames per rung, **0 misses at every rung** |
| pi bracket from the declared continued fraction (§5.1) | determinant identity `p_n q_{n-1} - p_{n-1} q_n = (-1)^{n-1}` checked at all 21 indices; bracket contains mpmath's pi at 50 digits; width 1 unit at 2^62 |
| exact integer arithmetic, outward rounding, no floats, no unsafe | `grep f32\|f64\|unsafe src/` clean; `#![forbid(unsafe_code)]`, `#![deny(clippy::float_arithmetic)]`; clippy `-D warnings` clean |
| rotation order read from the file, never assumed | `tests/chain.rs`: a reordered CHANNELS declaration builds a different chain with a different digest |
| zero band certifies the file's own quantised angles | tightest containment margin over the whole campaign: +0.0016 Q units (exact path, final outward rounding); every zero-band margin strictly positive |
| non-zero band certifies every angle inside the band | containment holds at all four non-zero rungs; see §6 for what the oracle does and does not sample |
| MSRV 1.70 | `cargo +1.70 test` green, `Cargo.lock` moved aside and restored byte-identically (sha256 verified) |
| goldens pinned by SHA-256, never regenerated | 3 JSON goldens in `tests/goldens/`, 4 tests; byte-exact comparison plus hash check |
| width gate: an enclosure that excludes nothing is decorative (§10) | zero band: the +10° probe is excluded on **100% of frames in all 34 main cells**; wide bands: 125 cells exclude nothing — reported LOUDLY in §4 |
| enclosure cost measured, not argued (§11, L2 §9.1) | unit sweep in §5: at a zero band the source Q width dominates the box; at ≥1/8° the band dominates |

## 2. The campaign, as pre-registered

`tools/containment.py` declares the matrix before running it; nothing is
fitted, no threshold is re-tuned. The oracle `tools/ground_truth.py` is an
independent implementation: its own tokenizer, its own channel-order reader,
its own FK, in `mpmath` at 50 decimal digits, sharing no code with the crate.
It parses the same file the crate parsed; for synthetic chains the crate
emits the very BVH text it certified (`--emit-bvh`) and the oracle reads that
file.

* Corpus: `fixtures/accad_swagger.bvh` and `fixtures/accad_quickwalk.bvh`
  (ACCAD Open Motion Project, CC BY 3.0, 7,200 frames each, fetched
  2026-12-30 by `tools/fetch_fixtures.py`), plus two small MIT-licensed
  fixtures used by the parser lanes. All four sha256s verified against
  `fixtures/MANIFEST.json` before the campaign ran; provenance and licence
  evidence are in `fixtures/LICENSES.md`.
* Certified chains per ACCAD clip: `lhand` (depth 7), `head` (depth 6),
  `rtoes` (depth 5) — every frame, 0..7200.
* Synthetic chains: `src/synth.rs`, seed `0x434C49505350414E` + i, depth 8
  (9 links to the end site), 24 frames; i = 0..23 interval flavour,
  i = 24..27 exact flavour so the exact path is certified too.
* Band ladder (file units, degrees): 0, 1/64, 1/8, 1/2, 2. Position and
  rotation columns read at `q16-unit` for the main leg.
* Unit sweep (§11): swagger/lhand and synth i00 at bands {0, 1/8} read at
  `q8-unit`, `q16-unit`, `q24-unit`.
* 182 cells total: 30 ACCAD + 140 synthetic + 12 sweep. 262,704 frame
  checks (219,360 main leg + 43,344 sweep), each checked against the
  per-frame box and the clipspan, plus a +10° exclusion probe per frame.

Provenance: the campaign binary's sha256 is
`07ac08e2180c64d0bf948a21aa26e148fc08cbc6f4cc29fbffb1f7edb0398d2b`.
The campaign ran across a rebuild boundary: the clippy lint fixes and
`cargo fmt` landed while it was running, and `cargo test --release`
rebuilt the binary mid-campaign. Those edits are semantics-preserving (a
type alias, an index-loop turned into an iterator, whitespace). Three
representative cells — swagger/lhand zero band (all 7,200 frames), synth
i00 zero band, synth x00 zero band — were re-certified with the final
binary and are **byte-identical** to the campaign's certificates, and the
oracle re-checks pass. The goldens (generated before the boundary) also
still compare byte-identical against the current code.

Pi bracket, checked at 50 digits:

```
lo    = 3.14111111111119323829596852491
mp.pi = 3.14111111111119323846264338328
hi    = 3.14111111111119323851280895941
```

## 3. Containment margins

Every true position is inside its box. The tightest margins (in position Q
units at 2^16, i.e. multiples of ~1.5e-5 file units):

| cell | min margin (Q units) | path |
|---|---|---|
| synth_x01_e0_1 | +0.0016 | exact |
| synth_x00_e0_1 | +0.0096 | exact |
| quickwalk_lhand_e0_1 | +6.29 | interval |
| swagger_head_e0_1 | +7.67 | interval |
| swagger_lhand_e0_1 | +15.39 | interval |

The exact-path margins are the final outward rounding of a non-dyadic
rational to 2^16, exactly as SPEC §6.1 declares ("a point up to the final
outward rounding"). No margin is zero or negative anywhere.

## 4. Width gate — the anti-decorative measurement, LOUD

**W1: median per-frame box width vs the true motion range** (file units;
swagger/lhand motion range ≈ 379 × 18 × 458):

| band (deg) | median box width (x,y,z) | width/range (worst axis) | +10° probe excluded |
|---|---|---|---|
| 0 | 0.00072, 0.00061, 0.00066 | < 1e-4 | 7200/7200 |
| 1/64 | 0.468, 0.349, 0.456 | 0.019 | 7200/7200 |
| 1/8 | 3.741, 2.653, 3.649 | 0.146 | 7200/7200 |
| 1/2 | 15.047, 9.930, 14.648 | 0.547 | **0/7200** |
| 2 | 61.657, 38.879, 54.604 | **2.144** | **0/7200** |

Synthetic depth-8 chain i00 (motion range ≈ 149 × 177 × 154):

| band (deg) | median box width (x,y,z) | width/range (worst axis) | +10° probe excluded |
|---|---|---|---|
| 0 | 0.00244, 0.00217, 0.00238 | < 1e-4 | 24/24 |
| 1/64 | 2.365, 2.060, 2.367 | 0.016 | **0/24** |
| 1/8 | 18.381, 16.102, 18.650 | 0.123 | **0/24** |
| 2 | 213.782, 191.393, 217.248 | **1.431** | **0/24** |

**W2, loudly:** 125 of 182 cells exclude *nothing* under the +10° probe:
every cell at bands 1/2° and 2°, the ACCAD `head` chain already at 1/8°,
all 24 interval-flavour synthetic chains already at 1/64°, and the
synthetic sweep at 1/8°. 29 cells have a median box **wider than the actual
motion range** on at least one axis — every 2° cell except the exact-flavour
synthetics and quickwalk/head.

Reading, honestly: this vacuity is **band-driven, not propagation-driven**.
At a zero band — the lane's core claim, certifying the file's own quantised
angles — the probe is excluded on 100% of frames in all 34 main cells, and
the median box is under 1e-4 of the motion range. The certificate stops
excluding when the *declared band* is wide enough to cover the perturbation:
a 2° band on every joint of a 7-link chain compounds into a box wider than
the clip's whole motion. That is what a wide band means, and the report
carries the band, so a consumer can see it. The depth-8 synthetic chains
reach vacuity sooner (1/64°) because eight compounded bands and large
offsets widen the box faster than one joint's 10° probe moves the end
effector. The exact-flavour synthetics stay sharp at 1/64° because their
angles sit at multiples of 180 where the trig enclosure is exact.

SPEC §1's kill condition is read as: the lane dies if the enclosure *never*
excludes anything. It excludes everything at the zero band and at narrow
bands on real data; the decorative regime is measured, attributed to the
band data, and reported here at full volume. If the parent program reads
§1 stricter — any vacuous cell kills — then the 2° rung is the
counterexample regime, and the ladder's wide rungs should be dropped from
the claim rather than the containment result explained away.

## 5. Enclosure cost — L2 §9.1, measured

The unit sweep (same chains, same bands, three Q widths). Median box width
in file units, and the widest source enclosure in that width's Q units:

| chain | band | q8-unit | q16-unit | q24-unit |
|---|---|---|---|---|
| swagger/lhand | 0 | 0.168 / 0.145 / 0.160 | 0.00072 / 0.00061 / 0.00066 | 0.00002 / 0.00002 / 0.00002 |
| swagger/lhand | 1/8 | 3.922 / 2.797 / 3.824 | 3.741 / 2.653 / 3.649 | 3.740 / 2.652 / 3.649 |
| synth i00 | 0 | 0.621 / 0.539 / 0.598 | 0.00244 / 0.00217 / 0.00238 | 0.00007 / 0.00006 / 0.00007 |

Source enclosure width: 1 Q unit at every width (the file's decimals are
not dyadic), i.e. 0.0039° at q8, 1.5e-5° at q16, 6e-8° at q24.

* At a **zero band** the source enclosure is the dominant cost: the q8 box
  is ~230× wider than the q16 box and ~8,000× wider than q24 on
  swagger/lhand; on the depth-8 synthetic, ~250× and ~9,000×. The band
  margin is 0, so everything left is source width propagated through the
  chain plus the trig series' own remainder (~1e-7 per evaluation at
  2^30, measured 112 Q units of width on sin 30°).
* At a **1/8° band** the band dominates: q8 costs only ~4.8% more width
  than q16 (3.922 vs 3.741 on x), q24 saves ~0.02%. The source share of
  the box is ≈ (q8 width − q24 width) / q8 width ≈ 4.6% at q8, ≈ 0.02%
  at q16.
* `qpolicy::fit` picks q8 for every band ≥ 1/64° (one q8 unit = eps/4
  exactly at 1/64) and q24 for a zero band. The measurement says that
  choice is nearly free at wide bands and essential at narrow ones —
  which is the answer to L2's open question: **per-channel Q from the
  declared range cuts the enclosure cost that refused 29% of L2's in-band
  cases, and the saving is largest exactly where L2 was refused (narrow
  bands).** The policy is implemented and unit-tested; it is not wired
  per-column into `certify()` (SPEC amendment 1), so the saving is
  measured here rather than collected automatically.

## 6. What the oracle does not check

Honesty about the proof's shape:

* The oracle recomputes the FK of the **file's own values**. At a non-zero
  band, containment of the file's true position is necessary but the
  stronger claim — every angle a consumer might interpolate to inside the
  band stays inside the box — holds by construction (the angle set is
  widened by eps before propagation) and is **not independently sampled**.
  The +10° probe samples *outside* the band and measures exclusion.
* Both implementations read rotation channels as degrees (SPEC §2.2). A
  file that wrote radians would be read wrong by both, and nothing here
  would notice. This is declared, not hidden.
* The probe is one heuristic perturbation (+10° on the deepest rotation
  channel above the terminal), not an adversarial search over the band.
* The ACCAD leg certifies 3 chains per clip, not every terminal. "Every
  certified chain" is the declared set; the other ~27 terminals are
  unclaimed.

## 7. The bug the tests caught before the campaign

`exact::rot3_matrix` computed each diagonal entry as
`1 - 2·(1 - (y²+z²))` = `2(y²+z²) - 1` — a doubled subtraction that flips
the sign. The identity quaternion came out as `-I`, and an X half-turn as
`diag(-1,1,1)`, a reflection. The entire `ChainMode::Exact` path was
unsound. The prior agent's runs were all interval-mode, so nothing had
exercised it. The new `tests/exact.rs::half_turn_matrix_is_exact` caught it
on first run; the fix (double first, subtract once) landed **before any
containment cell was certified**, and `tests/goldens.rs::exact_golden_is_point_boxes`
pins the regression: exact-path boxes are points up to the single final
outward rounding (width ≤ 1 Q unit), never composition drift. The four
exact-flavour synthetic chains then passed the 50-digit oracle at every
rung.

Also fixed, same pass: two clippy `-D warnings` errors the prior agent left
(`type_complexity` in `pi.rs`, `needless_range_loop` in `rot.rs`), and
`cargo fmt` had never been run. `Cargo.toml` claimed the `no-std` category
while `error.rs` implements `std::error::Error`; the category was removed
and `publish = false` added (the lane does not publish). The crate was
subsequently root-gated and published as 0.1.0, then 0.1.1, on crates.io.

## 8. honest-core friction — adding to L2's strains

L2's strains (RESULTS-L2.md §6) are inherited unchanged: `&'static str`
kinds/units force the closed unit table (clipspan uses pose-band-cert's);
`Value` is i64/u64 while the arithmetic is i128 (`value_in_unit` refuses
`BoundNotRepresentable` → `REFUSE-INFEASIBLE` rather than rounding);
the refusal vocabulary has no motion kind (clipspan maps onto
`REFUSE-MALFORMED`/`REFUSE-INFEASIBLE`/`REFUSE-UNCERTIFIED-CLAIM`/
`COULD-NOT-LOOK` exactly as §8 declares); and `Cert` has nowhere to say
where a bound was measured. New strains from this lane:

1. **`Verdict::Accept` cannot carry its evidence.** Accept here means "the
   boxes were computed and are sound by construction"; the independent
   50-digit containment proof lives outside the certificate system, in
   `target/campaign/` and this file. A consumer reading only the verdict
   cannot distinguish *computed* from *independently verified*. An evidence
   attachment on Accept (or a `Verified` verdict) would be an honest-core
   minor version, which this lane was told not to make.
2. **Per-frame boxes have no certificate carrier.** `Cert` bounds one
   `Value`; the clipspan hull gets three axis-width certificates, but the
   per-frame boxes — the actual C1 evidence, 7,200 of them per chain — live
   in a JSON annex no certificate binds. This is L2's strain 4 in a new
   place: the digest binds the inputs, not the per-frame output.
3. **The enclosure-cost vocabulary assumes interval readings.** In
   `ChainMode::Exact` the report shows `readings: 0, source_width_q: 0`,
   which is true (there is no source enclosure on the exact path) but
   indistinguishable from "nothing was read" without the mode field. A
   consumer must read `mode` to interpret `enclosure`.
4. **The band's unit is the file's unlabelled unit.** L2 §9.3's wish — a
   band in millimetres — is still open: clipspan certifies in file units
   and says so; a physical tolerance would need a unit declaration the BVH
   format does not carry.

## 9. What L4's degraded-mode interpolation needs

The claim L4 needs is SPEC §2.3's: a non-zero band certifies **every angle
a consumer might interpolate to inside the band**. From this lane's
measurements, L4's degraded mode must:

1. **Declare its interpolation band as data**, in the same unlabelled file
   unit, governed by a `BandSet` whose digest the clipspan report carries.
   An undeclared interpolation is an uncovered column: `COULD-NOT-LOOK`.
2. **Stay inside the declared frame range.** `coverage_gap` refuses any
   `(column, frame)` no band governs; interpolation across a band boundary
   needs the union declared up front.
3. **Read the per-frame boxes, not the clipspan hull.** The hull is the
   union over the whole clip (swagger/lhand: ~379 file units wide); the
   per-frame box at a zero band is ~0.0007. An interpolation error bound
   against the hull would be vacuous by five orders of magnitude.
4. **Keep the band narrow if the certificate must exclude anything.** On
   ACCAD-length chains, ≤ 1/64° keeps the +10° probe excluded 100% of
   frames; at 1/2° the certificate already excludes nothing. On depth-8
   chains with large offsets, only the zero band stays sharp. L4 should
   publish its band and let the width gate judge it, not assume a
   "tolerance" is informative.
5. **Expect `ChainMode::Interval`.** Interpolated angles are not point
   multiples of 180, so the exact path is unavailable; L4 inherits the
   interval path's width cost (§5): at narrow bands the source Q width
   dominates, so L4 should read columns at the finest unit its budget
   allows (q24), or wire `qpolicy::fit` per column (amendment 1's open
   work).
6. **Not read the band as a physical tolerance.** It is file units; the
   degree reading is a declared convention both implementations share.

## 10. Gates

| gate | result |
|---|---|
| `cargo test` | 55 tests + 1 doctest, 0 failed (6 chain, 5 exact, 11 fk, 4 goldens, 7 qpolicy, 4 report, 6 synth, 12 trig, 1 doc). Published 0.1.1 added 13 stamp tests; re-measured baseline is 69/69 (68 integration + 1 doctest) |
| `cargo test --release` | same, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | clean (after fixing 2 inherited lints) |
| `cargo fmt --check` | clean (after first-ever `cargo fmt`) |
| `#![forbid(unsafe_code)]` | present; no `unsafe` in `src/` |
| no floats in a decision path | `#![deny(clippy::float_arithmetic)]`; no `f32`/`f64` in `src/` (grep clean) |
| MSRV | `cargo +1.70 test` green with `Cargo.lock` moved aside; restored byte-identically (sha256 `OK`) |
| goldens | 3 JSON reports pinned by SHA-256 in `tests/goldens.rs`; a test never regenerates one |
| dependencies | 7 family crates by version only; no path dependencies, no git remotes |
| corpus | fetched by `tools/fetch_fixtures.py`, never vendored; sha256s re-verified before the campaign; `fixtures/` git-ignored |
| containment | 182 cells, 262,704 frame checks, 0 misses; `tools/containment.py` exit 0 |
| publish | lane working tree had `publish = false`; subsequently root-gated and published as 0.1.0 then 0.1.1 on crates.io. Packaging patch 0.1.2 ships `LICENSE-MIT` and `LICENSE-APACHE`; no behavior change |

## 11. Amendments (repeated from SPEC.md §13)

1. §4's per-column Q choice is exposed as `qpolicy::fit`/`QPolicy` and
   unit-tested, but `certify()` reads every column at the `Spec`'s single
   declared unit; the campaign measures the policy's effect (§5) instead
   of wiring mixed widths into the recursion. Reason: the band table is
   declared in one unit; per-column mixing would change band semantics and
   the report schema beyond this lane's scope. The `kind` parameter of
   §4's sketch was dropped (only the unlabelled flavour is offered).
2. §8 gains one measured certificate: `clipspan/source-width`, bounding
   the widest source enclosure in the rotation unit, `rule: None`,
   alongside the three axis-width certificates.

## 12. Reproducing

```sh
cargo test && cargo test --release
cargo clippy --all-targets -- -D warnings && cargo fmt --check
# MSRV (restore the lock afterwards, byte-identically):
mv Cargo.lock Cargo.lock.msrv-aside && cargo +1.70 test
mv Cargo.lock.msrv-aside Cargo.lock
# corpus + campaign (python venv with mpmath, created by the prior agent):
python3 tools/fetch_fixtures.py            # or --offline to verify hashes
.venv/bin/python tools/containment.py      # 182 cells, ~8 min at 4 workers
```

Campaign artifacts (git-ignored): `target/campaign/summary.json`,
per-cell certificates in `target/campaign/certs/`, oracle results in
`target/campaign/oracle/`, emitted synthetic BVH in `target/campaign/bvh/`.

## 13. Remaining risks / open work

* The per-column Q policy is measured but not wired (amendment 1); wiring
  it is the concrete follow-up that would collect §5's saving automatically.
* The inside-band interpolation claim is by construction, not sampled (§6).
* The campaign's ACCAD leg is 3 chains per clip; more terminals would widen
  C1's coverage at linear cost (~20 s per chain-rung).
* `fixtures/synthetic/` is mentioned by `fixtures/LICENSES.md` (inherited
  from the fetch tool's template) but does not exist in this lane; the
  synthetic chains here are generated in memory and emitted under
  `target/campaign/bvh/`, never vendored.
* The probe is a heuristic, not an adversarial search; a stronger W2 would
  search the band's boundary for the largest excluded perturbation.
