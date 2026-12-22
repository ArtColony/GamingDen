#!/usr/bin/env python3
"""Compare the PostScript dump with the oracle's expected.txt, by position id.

Usage: compare.py expected.txt actual.txt

Mismatches are described (seat, dice, position) from positions.json beside
this file, when the id is found there.

Prints the number of positions compared and the first 10 mismatching ids with
both outputs. Exit status 1 on any mismatch, missing id, extra id, duplicate
id or malformed line.
"""

import json
import os
import sys

SHOW = 10


def read_lines(path):
    table = {}
    order = []
    bad = []
    with open(path) as f:
        for n, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if "|" not in line:
                bad.append("line %d has no '|': %r" % (n, line[:120]))
                continue
            pid, rest = line.split("|", 1)
            if pid in table:
                bad.append("line %d: duplicate id %s" % (n, pid))
                continue
            table[pid] = rest
            order.append(pid)
    return table, order, bad


def describe_inputs():
    """id -> 'turn/dice/position' from positions.json beside this file."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "positions.json")
    try:
        with open(path) as f:
            corpus = json.load(f)["positions"]
    except (OSError, ValueError, KeyError):
        return {}
    info = {}
    for e in corpus:
        pos = ",".join(str(v) for v in e["board"] + e["bar"] + e["off"])
        info[e["id"]] = "seat %d to move, dice %s, position %s" % (
            e["turn"], e["dice"], pos)
    return info


def main(argv):
    if len(argv) < 3:
        sys.stderr.write(__doc__)
        return 2
    expected, exp_order, exp_bad = read_lines(argv[1])
    actual, _act_order, act_bad = read_lines(argv[2])
    info = describe_inputs()

    for b in exp_bad:
        print("expected: " + b)
    for b in act_bad[:SHOW]:
        print("postscript: " + b)
    if len(act_bad) > SHOW:
        print("postscript: ... %d malformed lines in all" % len(act_bad))

    missing = [p for p in exp_order if p not in actual]
    extra = [p for p in actual if p not in expected]
    differ = [p for p in exp_order if p in actual and actual[p] != expected[p]]
    compared = len(exp_order) - len(missing)
    order_only = 0

    shown = 0
    for pid in differ:
        e, a = expected[pid].split(";"), actual[pid].split(";")
        same_set = set(e) == set(a) and len(a) == len(set(a))
        if set(e) == set(a):
            order_only += 1
        if shown >= SHOW:
            continue
        shown += 1
        print("MISMATCH %s" % pid)
        if pid in info:
            print("  input:  %s" % info[pid])
        if same_set:
            print("  same set of positions, different ORDER")
        elif set(e) == set(a):
            print("  same set of positions, but the PostScript output has DUPLICATES")
        else:
            print("  only in oracle (%d): %s" % (len(set(e) - set(a)),
                                                 ";".join(sorted(set(e) - set(a)))))
            print("  only in postscript (%d): %s" % (len(set(a) - set(e)),
                                                     ";".join(sorted(set(a) - set(e)))))
        print("  oracle     (%d): %s" % (len(e), expected[pid]))
        print("  postscript (%d): %s" % (len(a), actual[pid]))

    print("positions compared: %d of %d expected" % (compared, len(exp_order)))
    print("mismatching: %d (of which same set but order/duplicates differ: %d)"
          % (len(differ), order_only))
    print("missing from postscript output: %d%s" % (
        len(missing), (" (first: %s)" % ", ".join(missing[:SHOW])) if missing else ""))
    print("extra ids in postscript output: %d%s" % (
        len(extra), (" (first: %s)" % ", ".join(extra[:SHOW])) if extra else ""))
    failed = bool(differ or missing or extra or act_bad or exp_bad or not exp_order)
    print("RESULT: %s" % ("FAIL" if failed else "PASS"))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
