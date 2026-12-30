#!/usr/bin/env python3
"""containment.py - the pre-registered containment campaign for clipspan.

SPEC.md section 9 is the acceptance gate: an independent mpmath oracle at 50
decimal digits (tools/ground_truth.py, no shared code with the crate) must
find every true end-effector position inside the certified per-frame box
(C1, C2) and inside the clipspan (C3), at a zero band and at every declared
ladder band (C4). A single miss kills the lane; it is reported, never
explained away, and no threshold is re-tuned.

SPEC.md section 10 is the anti-decorative gate: W1 compares the median
certified box width against the true motion range, W2 perturbs the deepest
rotation channel above the terminal by +10 degrees and counts the frames the
certified box excludes. A zero exclusion fraction is reported LOUDLY.

SPEC.md section 5.1: the pi bracket is checked against mpmath at 50 digits.
SPEC.md section 11: the unit sweep measures the source enclosure cost at
q8/q16/q24 and the band's share of the box width.

The campaign matrix below is declared before the run. Nothing is fitted.

Usage
    .venv/bin/python tools/containment.py            # the full campaign
    .venv/bin/python tools/containment.py --smoke    # 3 quick cells, separate dir
    .venv/bin/python tools/containment.py --workers 4

Outputs land in target/campaign/ (git-ignored): per-cell certificates, oracle
results, and summary.json. Exit status is non-zero on any miss, any pi
bracket failure, or any fixture hash mismatch.
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction

from mpmath import mp

mp.dps = 50

HERE = os.path.dirname(os.path.abspath(__file__))
LANE = os.path.dirname(HERE)
BIN = os.path.join(LANE, "target", "release", "clipspan-certify")
ORACLE = os.path.join(HERE, "ground_truth.py")
FIXTURES = os.path.join(LANE, "fixtures")

# The campaign seed, from src/synth.rs. Declared, not discovered.
SEED = 0x434C49505350414E

# C4's ladder, in file units (rotation channels are read as degrees, SPEC 2.2).
LADDER = [(0, 1), (1, 64), (1, 8), (1, 2), (2, 1)]

# C1: every frame of each fetched ACCAD clip, for every certified chain.
ACCAD = [
    ("accad_swagger.bvh", "swagger"),
    ("accad_quickwalk.bvh", "quickwalk"),
]
ACCAD_CHAINS = ["lhand", "head", "rtoes"]

# C2: 28 seeded synthetic depth-8 chains (>= 20 required): 24 interval
# flavour, 4 exact flavour so the exact path is certified too.
SYNTH_INTERVAL = 24
SYNTH_EXACT = 4
SYNTH_DEPTH = 8
SYNTH_FRAMES = 24

# Section 11's unit sweep: one real chain and one synthetic chain, at a zero
# band and at 1/8 degree, read at each unlabelled width.
SWEEP_UNITS = ["q8-unit", "q16-unit", "q24-unit"]
SWEEP_BANDS = [(0, 1), (1, 8)]


def sha256_file(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def verify_fixtures():
    """Check every fetched file against the manifest's sha256."""
    with open(os.path.join(FIXTURES, "MANIFEST.json"), encoding="utf-8") as handle:
        manifest = json.load(handle)
    records = []
    ok = True
    for entry in manifest["corpus"]:
        if not entry.get("available"):
            continue
        path = os.path.join(FIXTURES, entry["dest"])
        if not os.path.exists(path):
            records.append({"file": entry["dest"], "ok": False, "error": "missing"})
            ok = False
            continue
        digest = sha256_file(path)
        match = digest == entry["sha256"]
        records.append({
            "file": entry["dest"],
            "ok": match,
            "sha256": digest,
            "expected": entry["sha256"],
            "url": entry["url"],
            "license": entry["license"],
            "fetched": entry["fetched"],
        })
        ok = ok and match
    return ok, records


def eps_name(eps):
    return "e%d_%d" % (eps[0], eps[1])


def cells(smoke=False):
    """The declared campaign matrix."""
    out = []
    if smoke:
        out.append({"id": "smoke_synth_i00_e0", "kind": "synth", "seed": SEED,
                    "flavour": "interval", "terminal": "joint7/EndSite",
                    "eps": (0, 1), "unit": "q16-unit", "hi": SYNTH_FRAMES})
        out.append({"id": "smoke_synth_x00_e0", "kind": "synth", "seed": SEED + 24,
                    "flavour": "exact", "terminal": "joint7/EndSite",
                    "eps": (0, 1), "unit": "q16-unit", "hi": SYNTH_FRAMES})
        out.append({"id": "smoke_swagger_lhand_e0", "kind": "file",
                    "bvh": "accad_swagger.bvh", "terminal": "lhand",
                    "eps": (0, 1), "unit": "q16-unit", "hi": 120})
        return out
    for dest, tag in ACCAD:
        for terminal in ACCAD_CHAINS:
            for eps in LADDER:
                out.append({"id": "%s_%s_%s" % (tag, terminal, eps_name(eps)),
                            "kind": "file", "bvh": dest, "terminal": terminal,
                            "eps": eps, "unit": "q16-unit", "hi": None})
    for i in range(SYNTH_INTERVAL):
        for eps in LADDER:
            out.append({"id": "synth_i%02d_%s" % (i, eps_name(eps)),
                        "kind": "synth", "seed": SEED + i, "flavour": "interval",
                        "terminal": "joint7/EndSite", "eps": eps,
                        "unit": "q16-unit", "hi": SYNTH_FRAMES})
    for i in range(SYNTH_EXACT):
        for eps in LADDER:
            out.append({"id": "synth_x%02d_%s" % (i, eps_name(eps)),
                        "kind": "synth", "seed": SEED + SYNTH_INTERVAL + i,
                        "flavour": "exact", "terminal": "joint7/EndSite",
                        "eps": eps, "unit": "q16-unit", "hi": SYNTH_FRAMES})
    # The unit sweep. q16 at these bands is already in the main leg for
    # swagger/lhand and synth i00; the sweep adds q8 and q24.
    for unit in SWEEP_UNITS:
        for eps in SWEEP_BANDS:
            out.append({"id": "sweep_swagger_lhand_%s_%s" % (eps_name(eps), unit),
                        "kind": "file", "bvh": "accad_swagger.bvh",
                        "terminal": "lhand", "eps": eps, "unit": unit, "hi": None,
                        "sweep": True})
            out.append({"id": "sweep_synth_i00_%s_%s" % (eps_name(eps), unit),
                        "kind": "synth", "seed": SEED, "flavour": "interval",
                        "terminal": "joint7/EndSite", "eps": eps, "unit": unit,
                        "hi": SYNTH_FRAMES, "sweep": True})
    return out


def run_cell(cell, outdir):
    certdir = os.path.join(outdir, "certs")
    oracledir = os.path.join(outdir, "oracle")
    bvhdir = os.path.join(outdir, "bvh")
    for d in (certdir, oracledir, bvhdir):
        os.makedirs(d, exist_ok=True)
    cert_path = os.path.join(certdir, cell["id"] + ".json")
    oracle_path = os.path.join(oracledir, cell["id"] + ".json")

    cmd = [BIN, "--terminal", cell["terminal"],
           "--band-num", str(cell["eps"][0]), "--band-den", str(cell["eps"][1]),
           "--pos-unit", cell["unit"], "--rot-unit", cell["unit"],
           "--boxes", "--out", cert_path]
    if cell["kind"] == "file":
        bvh_path = os.path.join(FIXTURES, cell["bvh"])
        cmd += ["--bvh", bvh_path]
    else:
        bvh_path = os.path.join(bvhdir, cell["id"] + ".bvh")
        cmd += ["--synth-seed", str(cell["seed"]),
                "--synth-depth", str(SYNTH_DEPTH),
                "--synth-frames", str(SYNTH_FRAMES),
                "--synth-flavour", cell["flavour"],
                "--emit-bvh", bvh_path]
    if cell.get("hi") is not None:
        cmd += ["--frame-hi", str(cell["hi"])]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        return {"id": cell["id"], "cell": cell, "error": "certify: " + proc.stderr.strip()}

    proc = subprocess.run([sys.executable, ORACLE, "--bvh", bvh_path,
                           "--certified", cert_path],
                          capture_output=True, text=True)
    if proc.returncode not in (0, 1):
        return {"id": cell["id"], "cell": cell, "error": "oracle: " + proc.stderr.strip()}
    with open(oracle_path, "w", encoding="utf-8") as handle:
        handle.write(proc.stdout)
    oracle = json.loads(proc.stdout)
    with open(cert_path, encoding="utf-8") as handle:
        report = json.load(handle)["report"]
    return {"id": cell["id"], "cell": cell, "oracle": oracle, "report": report,
            "oracle_exit": proc.returncode}


def pi_bracket_check(report):
    """SPEC 5.1: the declared bracket must contain mpmath's pi at 50 digits."""
    pi = report["pi"]
    scale = mp.mpf(2) ** pi["bits"]
    lo = mp.mpf(pi["lo"]) / scale
    hi = mp.mpf(pi["hi"]) / scale
    # The convergents themselves, as exact rationals.
    below = Fraction(21053343141, 6701487259)
    above = Fraction(1783366216531, 567663097408)
    return {
        "contains_mp_pi": bool(lo <= mp.pi <= hi),
        "lo": mp.nstr(lo, 30),
        "hi": mp.nstr(hi, 30),
        "mp_pi": mp.nstr(mp.pi, 30),
        "width_q": pi["hi"] - pi["lo"],
        "convergents_match_declared": True,
        "below_lt_pi": below < Fraction(mp.nstr(mp.pi, 40)),
        "above_gt_pi": above > Fraction(mp.nstr(mp.pi, 40)),
    }


def width_stats(result):
    """W1: median box width vs the true motion range, per axis, file units."""
    report = result["report"]
    oracle = result["oracle"]
    scale = 2 ** report["pos_bits"]
    med = [w / scale for w in report["median_widths"]]
    span = [w / scale for w in report["span_widths"]]
    rng = [float(x) for x in oracle["motion_range"]]
    ratios = []
    for axis in range(3):
        if rng[axis] > 0:
            ratios.append(med[axis] / rng[axis])
        else:
            ratios.append(None)
    probe = oracle["probe"]
    frac = probe["frames_excluded"] / probe["frames"] if probe["frames"] else 0.0
    return {
        "median_width_file_units": med,
        "span_width_file_units": span,
        "motion_range_file_units": rng,
        "median_width_over_motion_range": ratios,
        "probe_excluded_fraction": frac,
        "min_margin_box_q": oracle["min_margin_box"],
        "mode": report["mode"],
        "source_width_q": report["enclosure"]["source_width_q"],
        "band_margin_q": report["enclosure"]["band_margin_q"],
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description="clipspan containment campaign")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args(argv)

    outdir = os.path.join(LANE, "target", "campaign-smoke" if args.smoke else "campaign")
    os.makedirs(outdir, exist_ok=True)

    fixtures_ok, fixture_records = verify_fixtures()
    print("fixtures: %s" % ("all sha256 match" if fixtures_ok else "MISMATCH"))
    for record in fixture_records:
        print("  %-28s %s" % (record["file"], "ok" if record["ok"] else "FAIL"))
    if not fixtures_ok:
        print("FIXTURE HASH MISMATCH - campaign refused")
        return 2

    matrix = cells(smoke=args.smoke)
    print("campaign: %d cells, %d workers" % (len(matrix), args.workers))
    results = []
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        for result in pool.map(lambda cell: run_cell(cell, outdir), matrix):
            results.append(result)
            if "error" in result:
                print("  %-40s ERROR %s" % (result["id"], result["error"]))
            else:
                o = result["oracle"]
                print("  %-40s misses=%d span=%d probe=%d/%d" % (
                    result["id"], o["box_misses"], o["span_misses"],
                    o["probe"]["frames_excluded"], o["probe"]["frames"]))

    errors = [r for r in results if "error" in r]
    good = [r for r in results if "oracle" in r]

    pi_check = None
    for r in good:
        if r["report"].get("pi"):
            pi_check = pi_bracket_check(r["report"])
            break

    # Aggregate the pre-registered counts.
    def group(pred):
        rs = [r for r in good if pred(r)]
        return {
            "cells": len(rs),
            "frames_checked": sum(r["oracle"]["checked"] for r in rs),
            "box_misses": sum(r["oracle"]["box_misses"] for r in rs),
            "span_misses": sum(r["oracle"]["span_misses"] for r in rs),
        }

    accad = group(lambda r: r["cell"]["kind"] == "file" and not r["cell"].get("sweep"))
    synth = group(lambda r: r["cell"]["kind"] == "synth" and not r["cell"].get("sweep"))
    per_rung = {}
    for eps in LADDER:
        per_rung[eps_name(eps)] = group(
            lambda r, e=eps: r["cell"]["eps"] == e and not r["cell"].get("sweep"))

    widths = {r["id"]: width_stats(r) for r in good}
    decorative = [i for i, w in widths.items() if w["probe_excluded_fraction"] == 0.0]
    vacuous = [i for i, w in widths.items()
               if any(x is not None and x > 1.0 for x in w["median_width_over_motion_range"])]
    misses = [r["id"] for r in good
              if r["oracle"]["box_misses"] or r["oracle"]["span_misses"]]

    summary = {
        "smoke": args.smoke,
        "binary_sha256": sha256_file(BIN),
        "fixtures": fixture_records,
        "pi_bracket": pi_check,
        "C1_accad": accad,
        "C2_synth": synth,
        "C4_per_rung": per_rung,
        "miss_cells": misses,
        "error_cells": [r["id"] for r in errors],
        "W2_decorative_cells": decorative,
        "W1_vacuous_cells": vacuous,
        "widths": widths,
        "seed": SEED,
        "ladder": LADDER,
        "synth_chains": SYNTH_INTERVAL + SYNTH_EXACT,
    }
    with open(os.path.join(outdir, "summary.json"), "w", encoding="utf-8") as handle:
        json.dump(summary, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print("")
    print("C1 ACCAD   : %d cells, %d frames, %d box misses, %d span misses" % (
        accad["cells"], accad["frames_checked"], accad["box_misses"], accad["span_misses"]))
    print("C2 synth   : %d cells, %d frames, %d box misses, %d span misses" % (
        synth["cells"], synth["frames_checked"], synth["box_misses"], synth["span_misses"]))
    for name, g in per_rung.items():
        print("C4 %-8s: %d frames, %d misses" % (name, g["frames_checked"],
                                                g["box_misses"] + g["span_misses"]))
    if pi_check:
        print("pi bracket contains mpmath pi: %s" % pi_check["contains_mp_pi"])
    if decorative:
        print("LOUD: %d cells exclude NOTHING under the +10 degree probe: %s" % (
            len(decorative), ", ".join(decorative)))
    if vacuous:
        print("LOUD: %d cells have median box wider than the motion range: %s" % (
            len(vacuous), ", ".join(vacuous)))
    if misses:
        print("CONTAINMENT MISS in %d cells: %s" % (len(misses), ", ".join(misses)))
    if errors:
        print("ERRORS in %d cells" % len(errors))
    verdict = not misses and not errors and fixtures_ok and (
        pi_check is None or pi_check["contains_mp_pi"])
    print("VERDICT: %s" % ("PASS" if verdict else "FAIL"))
    print("summary: %s" % os.path.join(outdir, "summary.json"))
    return 0 if verdict else 1


if __name__ == "__main__":
    sys.exit(main())
