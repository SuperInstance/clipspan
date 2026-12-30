#!/usr/bin/env python3
"""ground_truth.py - an independent high-precision FK oracle for clipspan.

This script shares no code with the crate. It tokenises the BVH file itself,
reads the channel declaration order itself, builds the chain itself, and
evaluates the forward kinematics with mpmath at 50 decimal digits. It then
checks that every true end-effector position lies inside the certified
per-frame box and inside the clipspan.

The FK convention is the one clipspan's SPEC.md section 7 declares:

    R_w(j0) = R_local(j0)                     p_w(j0) = t(j0)
    R_w(ji) = R_w(j(i-1)) . R_local(ji)       p_w(ji) = p_w(j(i-1)) + R_w(j(i-1)) . (S_w(j(i-1)) * t(ji))
    S_w(ji) = S_w(j(i-1)) * S_local(ji)

with R_local the product of the joint's rotation channels in the order the
file declared them, left to right, applied to a column vector.

Usage
    ground_truth.py --bvh CLIP --certified CERT.json [--probe DEGREES]

Exit status is non-zero if any true position is outside its certified box.
"""

import argparse
import json
import sys
from fractions import Fraction

from mpmath import mp

mp.dps = 50

CHANNEL_AXIS = {
    "Xrotation": "X",
    "Yrotation": "Y",
    "Zrotation": "Z",
}
POSITION_AXIS = {"Xposition": 0, "Yposition": 1, "Zposition": 2}
SCALE_AXIS = {"Xscale": 0, "Yscale": 1, "Zscale": 2}


class Node:
    def __init__(self, kind, name):
        self.kind = kind
        self.raw_name = name
        self.name = name
        self.offset = [Fraction(0), Fraction(0), Fraction(0)]
        self.channels = []
        self.children = []
        self.parent = None
        self.col_start = 0

    def rotation_columns(self):
        return [(CHANNEL_AXIS[c], self.col_start + i)
                for i, c in enumerate(self.channels) if c in CHANNEL_AXIS]

    def position_columns(self):
        return [(POSITION_AXIS[c], self.col_start + i)
                for i, c in enumerate(self.channels) if c in POSITION_AXIS]

    def scale_columns(self):
        return [(SCALE_AXIS[c], self.col_start + i)
                for i, c in enumerate(self.channels) if c in SCALE_AXIS]


def tokenize(text):
    out = []
    for line in text.splitlines():
        for token in line.replace("{", " { ").replace("}", " } ").split():
            out.append(token)
    return out


class Reader:
    def __init__(self, tokens):
        self.tokens = tokens
        self.i = 0

    def peek(self):
        return self.tokens[self.i] if self.i < len(self.tokens) else None

    def next(self):
        token = self.tokens[self.i]
        self.i += 1
        return token


def parse_node(reader, parent):
    head = reader.next()
    if head == "End" and reader.peek() == "Site":
        reader.next()
        node = Node("End", None)
    elif head in ("ROOT", "JOINT"):
        node = Node(head, reader.next())
    else:
        raise ValueError("expected ROOT, JOINT or End Site, found %r" % head)
    node.parent = parent
    if reader.next() != "{":
        raise ValueError("expected {")
    while True:
        token = reader.next()
        if token == "}":
            break
        if token == "OFFSET":
            node.offset = [Fraction(reader.next()) for _ in range(3)]
        elif token == "CHANNELS":
            count = int(reader.next())
            node.channels = [reader.next() for _ in range(count)]
        elif token in ("JOINT", "End"):
            if token == "End":
                if reader.next() != "Site":
                    raise ValueError("expected Site")
                child = Node("End", None)
                if reader.next() != "{":
                    raise ValueError("expected {")
                if reader.next() != "OFFSET":
                    raise ValueError("expected OFFSET")
                child.offset = [Fraction(reader.next()) for _ in range(3)]
                if reader.next() != "}":
                    raise ValueError("expected }")
                child.parent = node
                node.children.append(child)
                continue
            reader.i -= 1
            node.children.append(parse_node(reader, node))
        else:
            raise ValueError("unexpected token %r" % token)
    return node


def assign_names(node, parent_name):
    if node.kind == "End":
        node.name = "%s/EndSite" % parent_name
    for child in node.children:
        assign_names(child, node.name)


def assign_columns(node, counter):
    node.col_start = counter[0]
    counter[0] += len(node.channels)
    for child in node.children:
        assign_columns(child, counter)


def walk(node):
    yield node
    for child in node.children:
        for item in walk(child):
            yield item


def parse_bvh(path):
    with open(path, "r", encoding="utf-8") as handle:
        text = handle.read()
    reader = Reader(tokenize(text))
    if reader.next() != "HIERARCHY":
        raise ValueError("expected HIERARCHY")
    root = parse_node(reader, None)
    assign_names(root, "")
    assign_columns(root, [0])
    if reader.next() != "MOTION":
        raise ValueError("expected MOTION")
    if reader.next() != "Frames:":
        raise ValueError("expected Frames:")
    frames = int(reader.next())
    if reader.next() != "Frame" or reader.next() != "Time:":
        raise ValueError("expected Frame Time:")
    frame_time = Fraction(reader.next())
    values = [Fraction(t) for t in reader.tokens[reader.i:]]
    width = sum(len(n.channels) for n in walk(root))
    if len(values) != frames * width:
        raise ValueError("data section holds %d values, expected %d"
                         % (len(values), frames * width))
    return root, frames, frame_time, values, width


def chain_to(root, terminal):
    hits = [n for n in walk(root) if n.name == terminal]
    if len(hits) != 1:
        raise ValueError("terminal %r matched %d nodes" % (terminal, len(hits)))
    path = []
    node = hits[0]
    while node is not None:
        path.append(node)
        node = node.parent
    path.reverse()
    return path


def to_mpf(value):
    return mp.mpf(value.numerator) / mp.mpf(value.denominator)


def rotation(axis, degrees):
    angle = to_mpf(degrees) * mp.pi / 180
    c = mp.cos(angle)
    s = mp.sin(angle)
    if axis == "X":
        return [[mp.mpf(1), mp.mpf(0), mp.mpf(0)],
                [mp.mpf(0), c, -s],
                [mp.mpf(0), s, c]]
    if axis == "Y":
        return [[c, mp.mpf(0), s],
                [mp.mpf(0), mp.mpf(1), mp.mpf(0)],
                [-s, mp.mpf(0), c]]
    return [[c, -s, mp.mpf(0)],
            [s, c, mp.mpf(0)],
            [mp.mpf(0), mp.mpf(0), mp.mpf(1)]]


def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)]
            for i in range(3)]


def mat_vec(a, v):
    return [sum(a[i][k] * v[k] for k in range(3)) for i in range(3)]


def identity():
    one, zero = mp.mpf(1), mp.mpf(0)
    return [[one, zero, zero], [zero, one, zero], [zero, zero, one]]


def fk(path, row, perturb=None):
    """Forward kinematics of one frame. perturb=(column, degrees) adds to one
    rotation channel before the chain is evaluated."""
    r_w = identity()
    s_w = [mp.mpf(1)] * 3
    p_w = [mp.mpf(0)] * 3
    for index, node in enumerate(path):
        t = [to_mpf(node.offset[k]) for k in range(3)]
        for axis, column in node.position_columns():
            t[axis] = t[axis] + to_mpf(row[column])
        s_l = [mp.mpf(1)] * 3
        for axis, column in node.scale_columns():
            s_l[axis] = to_mpf(row[column])
        r_l = identity()
        for axis, column in node.rotation_columns():
            degrees = row[column]
            if perturb is not None and column == perturb[0]:
                degrees = degrees + Fraction(perturb[1])
            r_l = mat_mul(r_l, rotation(axis, degrees))
        if index == 0:
            p_w = t
            r_w = r_l
            s_w = s_l
        else:
            scaled = [s_w[k] * t[k] for k in range(3)]
            moved = mat_vec(r_w, scaled)
            p_w = [p_w[k] + moved[k] for k in range(3)]
            r_w = mat_mul(r_w, r_l)
            s_w = [s_w[k] * s_l[k] for k in range(3)]
    return p_w


def deepest_rotation_column(path):
    """The last rotation column that actually moves the terminal.

    The terminal's own rotation does not move the terminal, so it is skipped:
    a probe that perturbs it would measure nothing and report a vacuous
    enclosure that is not vacuous at all.
    """
    for node in reversed(path[:-1]):
        cols = node.rotation_columns()
        if cols:
            return cols[-1][1]
    raise ValueError("the chain declares no rotation channel above its terminal")


def main(argv=None):
    parser = argparse.ArgumentParser(description="independent FK oracle for clipspan")
    parser.add_argument("--bvh", required=True)
    parser.add_argument("--certified", required=True)
    parser.add_argument("--probe", type=int, default=10)
    parser.add_argument("--probe-column", type=int, default=None,
                        help="which rotation column to perturb; default is the "
                             "deepest one on the chain")
    args = parser.parse_args(argv)

    with open(args.certified, "r", encoding="utf-8") as handle:
        certified = json.load(handle)
    report = certified["report"]
    boxes = certified["boxes"]["boxes"]
    lo = report["frames"]["lo"]
    hi = report["frames"]["hi"]
    pos_bits = report["pos_bits"]
    terminal = report["terminal"]
    scale = mp.mpf(2) ** pos_bits

    root, frames, _frame_time, values, width = parse_bvh(args.bvh)
    if hi > frames:
        raise ValueError("certified frame range reaches past the clip")
    path = chain_to(root, terminal)

    pi = report.get("pi")
    pi_ok = None
    if pi:
        denom = mp.mpf(2) ** pi["bits"]
        pi_ok = bool(mp.mpf(pi["lo"]) / denom <= mp.pi <= mp.mpf(pi["hi"]) / denom)

    probe_column = (args.probe_column if args.probe_column is not None
                   else deepest_rotation_column(path))
    probe_names = {}
    for node in walk(root):
        for _axis, column in node.rotation_columns():
            probe_names[column] = node.name
    misses = []
    span_misses = 0
    min_margin_box = None
    min_margin_span = None
    probe_excluded = 0
    true_lo = [None] * 3
    true_hi = [None] * 3
    span = report["span"]
    span_bounds = [(span[k]["lo"], span[k]["hi"]) for k in ("x", "y", "z")]

    for frame in range(lo, hi):
        row = values[frame * width:(frame + 1) * width]
        truth = fk(path, row)
        box = boxes[frame - lo]
        bounds = [(box[k]["lo"], box[k]["hi"]) for k in ("x", "y", "z")]
        inside = True
        for axis in range(3):
            scaled = truth[axis] * scale
            margin = min(scaled - mp.mpf(bounds[axis][0]),
                         mp.mpf(bounds[axis][1]) - scaled)
            if min_margin_box is None or margin < min_margin_box:
                min_margin_box = margin
            if margin < 0:
                inside = False
            span_margin = min(scaled - mp.mpf(span_bounds[axis][0]),
                              mp.mpf(span_bounds[axis][1]) - scaled)
            if min_margin_span is None or span_margin < min_margin_span:
                min_margin_span = span_margin
            if span_margin < 0:
                span_misses += 1
            if true_lo[axis] is None or truth[axis] < true_lo[axis]:
                true_lo[axis] = truth[axis]
            if true_hi[axis] is None or truth[axis] > true_hi[axis]:
                true_hi[axis] = truth[axis]
        if not inside:
            misses.append({
                "frame": frame,
                "true": [mp.nstr(v, 25) for v in truth],
                "box": bounds,
            })

        wrong = fk(path, row, perturb=(probe_column, args.probe))
        outside = any(
            not (bounds[axis][0] <= wrong[axis] * scale <= bounds[axis][1])
            for axis in range(3)
        )
        if outside:
            probe_excluded += 1

    checked = hi - lo
    result = {
        "bvh": args.bvh,
        "terminal": terminal,
        "depth": len(path),
        "frames": [lo, hi],
        "checked": checked,
        "pos_bits": pos_bits,
        "box_misses": len(misses),
        "span_misses": span_misses,
        "min_margin_box": None if min_margin_box is None else mp.nstr(min_margin_box, 20),
        "min_margin_span": None if min_margin_span is None else mp.nstr(min_margin_span, 20),
        "motion_range": [mp.nstr(true_hi[k] - true_lo[k], 20) for k in range(3)],
        "true_lo": [mp.nstr(v, 20) for v in true_lo],
        "true_hi": [mp.nstr(v, 20) for v in true_hi],
        "probe": {
            "degrees": args.probe,
            "column": probe_column,
            "joint": probe_names.get(probe_column),
            "frames_excluded": probe_excluded,
            "frames": checked,
        },
        "pi_bracket_ok": pi_ok,
        "first_miss": misses[0] if misses else None,
    }
    json.dump(result, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")
    return 0 if (not misses and span_misses == 0) else 1


if __name__ == "__main__":
    sys.exit(main())
