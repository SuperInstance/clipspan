# Changelog

## 0.1.2 — license texts

### Added

- `LICENSE-MIT` and `LICENSE-APACHE` (Copyright (c) 2026 Casey DiGennaro /
  SuperInstance). The manifest license field stays `MIT OR Apache-2.0`.
  No behavior changed.

## 0.1.1 — published

### Added

- A per-cell **stamp**: `exercised`, `decorative` or `unknown`.
  `clipspan::stamp` holds `CellStamp` (the classification),
  `CellId` (the identity of one certified cell) and `CellStampEntry`
  (one cell's stamp). `ClipspanReport::stamp_json()` emits a **separate**
  document that carries the report's own fields plus a `stamps` array.
- The stamp classifies exclusion counts the consumer measured
  elsewhere — frames excluded over frames probed, two `u64`, never a
  float: zero is `decorative`, a positive count within the count probed is
  `exercised`, and an absent, zero-denominator or impossible pair is
  `unknown`. The crate does not run the probe.

### Unchanged

- `ClipspanReport::to_json()` is byte for byte what 0.1.0 published, and
  the pinned goldens still match. No certificate changed, and no existing
  behaviour was touched: the stamp is additive and lives in its own module.
- The crate computes no float. The stamp carries one externally measured
  `f64` and performs no arithmetic on it, so
  `#![deny(clippy::float_arithmetic)]` still holds (SPEC §13, amendment 3).
