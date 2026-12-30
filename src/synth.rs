//! Seeded synthetic chains, written as BVH text.
//!
//! The pre-registered containment proof needs chains the fetched corpus does
//! not provide: depth 8, and a declared Euler order that is not the one the
//! ACCAD captures use. These are generated, never vendored, and the same
//! text is handed to the independent oracle, so the two implementations
//! read one file.
//!
//! No floating point: every value is an integer scaled by a declared number
//! of decimal places and rendered by integer arithmetic.

/// The campaign seed. Declared, not discovered.
pub const SEED: u64 = 0x434c_4950_5350_414e;

/// The number of decimal places every generated value carries.
pub const PLACES: u32 = 4;

/// The six orders a three-rotation joint may declare.
pub const ORDERS: [[&str; 3]; 6] = [
    ["Zrotation", "Xrotation", "Yrotation"],
    ["Zrotation", "Yrotation", "Xrotation"],
    ["Xrotation", "Yrotation", "Zrotation"],
    ["Xrotation", "Zrotation", "Yrotation"],
    ["Yrotation", "Xrotation", "Zrotation"],
    ["Yrotation", "Zrotation", "Xrotation"],
];

/// A deterministic generator state.
#[derive(Clone, Copy, Debug)]
pub struct Lcg {
    state: u64,
}

impl Lcg {
    /// Start from a seed.
    pub const fn new(seed: u64) -> Self {
        Lcg { state: seed }
    }

    /// The next value in `[0, bound)`.
    pub fn next(&mut self, bound: u64) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.state >> 33) % bound
    }
}

/// Render `scaled / 10^places` as decimal text, with no floating point.
pub fn decimal_text(scaled: i64, places: u32) -> String {
    let negative = scaled < 0;
    let magnitude = scaled.unsigned_abs();
    let scale = 10_u64.pow(places);
    let whole = magnitude / scale;
    let frac = magnitude % scale;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&whole.to_string());
    if places > 0 {
        out.push('.');
        let digits = frac.to_string();
        for _ in digits.len()..places as usize {
            out.push('0');
        }
        out.push_str(&digits);
    }
    out
}

/// Which kind of chain to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// Decimal angles, so the interval path runs.
    Interval,
    /// Angles that are exact multiples of 180, so the exact path runs.
    Exact,
}

/// Write a synthetic chain as BVH text.
///
/// `depth` is the number of joints carrying rotation channels on the
/// root-to-terminal path; the terminal is the end site under the last one.
pub fn bvh_text(seed: u64, depth: usize, frames: u32, flavour: Flavour) -> String {
    let mut rng = Lcg::new(seed ^ SEED);
    let scale = 10_i64.pow(PLACES);
    let mut out = String::new();
    out.push_str(
        "HIERARCHY
",
    );
    out.push_str(
        "ROOT joint0
{
",
    );
    out.push_str(
        "  OFFSET 0.0000 0.0000 0.0000
",
    );
    out.push_str("  CHANNELS 6 Xposition Yposition Zposition ");
    let root_order = ORDERS[(rng.next(6)) as usize];
    out.push_str(root_order[0]);
    out.push(' ');
    out.push_str(root_order[1]);
    out.push(' ');
    out.push_str(root_order[2]);
    out.push('\n');

    let mut orders = Vec::with_capacity(depth);
    orders.push(root_order);
    let mut offsets = Vec::with_capacity(depth);
    offsets.push([0_i64; 3]);
    for _index in 1..depth {
        let order = ORDERS[(rng.next(6)) as usize];
        orders.push(order);
        let mut offset = [0_i64; 3];
        for slot in offset.iter_mut() {
            let magnitude = 1 + rng.next(30_0000) as i64;
            let sign = if rng.next(2) == 0 { 1 } else { -1 };
            *slot = sign * magnitude;
        }
        offsets.push(offset);
    }

    for index in 1..depth {
        let pad = "  ".repeat(index + 1);
        out.push_str(&format!(
            "{pad}JOINT joint{index}
{pad}{{
"
        ));
        out.push_str(&format!(
            "{pad}  OFFSET {} {} {}
",
            decimal_text(offsets[index][0], PLACES),
            decimal_text(offsets[index][1], PLACES),
            decimal_text(offsets[index][2], PLACES),
        ));
        let order = orders[index];
        out.push_str(&format!(
            "{pad}  CHANNELS 3 {} {} {}
",
            order[0], order[1], order[2]
        ));
    }
    let pad = "  ".repeat(depth + 1);
    out.push_str(&format!(
        "{pad}End Site
{pad}{{
"
    ));
    out.push_str(&format!(
        "{pad}  OFFSET {} {} {}
",
        decimal_text(2_0000, PLACES),
        decimal_text(-1_5000, PLACES),
        decimal_text(3_0000, PLACES),
    ));
    for _ in 0..=depth {
        out.push_str(
            "  }
",
        );
    }

    out.push_str(
        "MOTION
",
    );
    out.push_str(&format!(
        "Frames: {frames}
"
    ));
    out.push_str(
        "Frame Time: 0.033333
",
    );

    let mut channel_count = 0usize;
    for index in 0..depth {
        channel_count += if index == 0 { 6 } else { 3 };
    }
    let _ = channel_count;

    for frame in 0..frames {
        let mut row = String::new();
        for index in 0..depth {
            if index == 0 {
                for _ in 0..3 {
                    let value = (rng.next(4_000_001) as i64 - 2_000_000) / 100;
                    row.push_str(&decimal_text(value, PLACES));
                    row.push(' ');
                }
            }
            for _ in 0..3 {
                let value = match flavour {
                    Flavour::Interval => rng.next(3_600_001) as i64 - 1_800_000,
                    Flavour::Exact => {
                        if rng.next(2) == 0 {
                            0
                        } else {
                            180 * scale
                        }
                    }
                };
                row.push_str(&decimal_text(value, PLACES));
                row.push(' ');
            }
        }
        let _ = frame;
        out.push_str(row.trim_end());
        out.push('\n');
    }
    out
}
