//! `clipspan-certify` — certify one chain of one clip and write the report.
//!
//! The report is JSON in the family's shared shapes, and the per-frame boxes
//! can be written alongside it for an independent oracle to read. No
//! floating point is used anywhere in this binary.
//!
//! A synthetic chain can be certified instead of a file: `--synth-seed`
//! generates the clip in memory and `--emit-bvh` writes the very same text
//! out, so the independent oracle reads one file rather than two
//! descriptions of one.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

use std::collections::BTreeMap;
use std::process::ExitCode;

use clipspan::synth::{bvh_text, Flavour};
use clipspan::{bands, certify, chain, Spec};
use fidelity_cert::Rational;
use motion_replay_cert::Json;
use pose_band_cert::{FrameRange, Unit};

const USAGE: &str = "\
clipspan-certify --bvh PATH --terminal NAME [options]
clipspan-certify --synth-seed N --terminal joint7 [options]

  --bvh PATH            the BVH file to read
  --terminal NAME       the node the chain ends at
  --band-num N          the declared band's numerator      (default 0)
  --band-den D          the declared band's denominator    (default 1)
  --pos-unit NAME       the position column's unit         (default q16-unit)
  --rot-unit NAME       the rotation column's unit         (default q16-unit)
  --frame-lo N          the first frame                    (default 0)
  --frame-hi N          one past the last frame            (default the clip's frames)
  --out PATH            write the JSON here instead of stdout
  --boxes               include the per-frame boxes
  --synth-seed N        certify a generated chain instead of a file
  --synth-depth N       how many rotation joints it carries (default 8)
  --synth-frames N      how many frames it carries          (default 24)
  --synth-flavour K     interval | exact                    (default interval)
  --emit-bvh PATH       write the generated clip's text here
";

fn parse_args() -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut flags = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--boxes" || arg == "--help" {
            flags.push(arg);
            continue;
        }
        let value = args.next().ok_or(format!("{arg} needs a value"))?;
        map.insert(arg, value);
    }
    for flag in flags {
        map.insert(flag, String::from("1"));
    }
    Ok(map)
}

fn main() -> ExitCode {
    match run() {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("clipspan-certify: {message}");
            ExitCode::FAILURE
        }
    }
}

fn number<T: std::str::FromStr>(
    args: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<T>, String> {
    match args.get(key) {
        Some(v) => v
            .parse::<T>()
            .map(Some)
            .map_err(|_| format!("bad {key} {v}")),
        None => Ok(None),
    }
}

fn run() -> Result<String, String> {
    let args = parse_args()?;
    if args.contains_key("--help") || args.is_empty() {
        return Ok(String::from(USAGE));
    }
    let terminal = args.get("--terminal").ok_or("--terminal is required")?;

    let (bvh, emitted) = match args.get("--bvh") {
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            let parsed =
                bvh_canon::Bvh::parse(&bytes).map_err(|e| format!("cannot parse {path}: {e}"))?;
            (parsed, None)
        }
        None => {
            let seed: u64 =
                number(&args, "--synth-seed")?.ok_or("--bvh or --synth-seed is required")?;
            let depth: usize = number(&args, "--synth-depth")?.unwrap_or(8);
            let frames: u32 = number(&args, "--synth-frames")?.unwrap_or(24);
            let flavour = match args.get("--synth-flavour").map(String::as_str) {
                None | Some("interval") => Flavour::Interval,
                Some("exact") => Flavour::Exact,
                Some(other) => return Err(format!("unknown --synth-flavour {other}")),
            };
            let text = bvh_text(seed, depth, frames, flavour);
            let parsed = bvh_canon::Bvh::parse(text.as_bytes())
                .map_err(|e| format!("the generated clip does not parse: {e}"))?;
            (parsed, Some(text))
        }
    };

    if let (Some(path), Some(text)) = (args.get("--emit-bvh"), &emitted) {
        std::fs::write(path, text).map_err(|e| format!("cannot write {path}: {e}"))?;
    }

    let pos_unit = match args.get("--pos-unit") {
        Some(name) => Unit::from_name(name).ok_or(format!("unknown unit {name}"))?,
        None => Unit::Q16_UNIT,
    };
    let rot_unit = match args.get("--rot-unit") {
        Some(name) => Unit::from_name(name).ok_or(format!("unknown unit {name}"))?,
        None => Unit::Q16_UNIT,
    };

    let band_num: i128 = number(&args, "--band-num")?.unwrap_or(0);
    let band_den: i128 = number(&args, "--band-den")?.unwrap_or(1);
    let eps = Rational::new(band_num, band_den).map_err(|_| "bad band rational".to_string())?;

    let lo: u64 = number(&args, "--frame-lo")?.unwrap_or(0);
    let hi: u64 = number(&args, "--frame-hi")?.unwrap_or(u64::from(bvh.motion.frames));
    let frames = FrameRange::new(lo, hi).map_err(|_| "empty frame range".to_string())?;

    let path_chain = chain::build(&bvh, terminal).map_err(|e| format!("{e}"))?;
    let declared =
        bands::declare(&path_chain, frames, &eps, rot_unit).map_err(|e| format!("{e}"))?;
    let spec = Spec {
        frames,
        pos_unit,
        rot_unit,
    };
    let (report, boxes) =
        certify(&bvh, &path_chain, &declared, &spec).map_err(|e| format!("{e}"))?;

    let mut fields = vec![("report", report.to_json())];
    if args.contains_key("--boxes") {
        fields.push(("boxes", clipspan::boxes_json(&boxes)));
    }
    let json = Json::object(fields).render();

    match args.get("--out") {
        Some(out) => {
            std::fs::write(out, format!("{json}\n"))
                .map_err(|e| format!("cannot write {out}: {e}"))?;
            Ok(String::new())
        }
        None => Ok(format!("{json}\n")),
    }
}
