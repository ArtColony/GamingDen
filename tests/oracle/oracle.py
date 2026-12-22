#!/usr/bin/env python3
"""Independent reference oracle for backgammon move legality.

Written from the official rules of backgammon (US Backgammon Federation), in
the plainest style that could be made to work: enumerate every way of playing
the dice one checker step at a time, keep the longest turns, then apply the
"higher die" rule. Nothing here is optimised, on purpose.

Position (see docs/contracts/pkboardgame.md section 6), as a tuple of 28 ints:

    p[0..23]  the board. >0: seat 0 checkers, <0: seat 1 checkers.
    p[24]     seat 0 checkers on the bar      p[25]  seat 1 checkers on the bar
    p[26]     seat 0 checkers borne off       p[27]  seat 1 checkers borne off

Seat 0 moves from high index to low (home 0..5), seat 1 from low to high
(home 18..23).

To keep the two directions from being written twice, every rule below is
phrased in terms of a checker's DISTANCE: how many pips it is from being borne
off. A checker on the mover's own ace point is at distance 1, on the far point
at distance 24, and a checker on the bar is at distance 25. The mover's home
board is distances 1..6. A die d takes a checker from distance s to s - d.

Usage:
    oracle.py positions.json            # canonical lines on stdout
    oracle.py positions.json -o out.txt
"""

import json
import sys

BAR = 25  # distance of a checker on the bar


# ---------------------------------------------------------------- geometry

def index_of(seat, dist):
    """Board index of the point at the given distance (1..24) for a seat."""
    return dist - 1 if seat == 0 else 24 - dist


def own_at(pos, seat, dist):
    """How many of the seat's checkers sit at this distance (25 = bar)."""
    if dist == BAR:
        return pos[24 + seat]
    v = pos[index_of(seat, dist)]
    if seat == 0:
        return v if v > 0 else 0
    return -v if v < 0 else 0


def opp_at(pos, seat, dist):
    """How many OPPOSING checkers sit on the point at this distance (1..24)."""
    v = pos[index_of(seat, dist)]
    if seat == 0:
        return -v if v < 0 else 0
    return v if v > 0 else 0


def all_home(pos, seat):
    """True when every checker of the seat still in play is in its home board."""
    for dist in range(7, 26):  # points 7..24 and the bar
        if own_at(pos, seat, dist) > 0:
            return False
    return True


# ------------------------------------------------------------- one step

def apply_step(pos, seat, src, die):
    """Move one of the seat's checkers from distance src by die. No checks."""
    p = list(pos)
    sign = 1 if seat == 0 else -1
    # lift the checker
    if src == BAR:
        p[24 + seat] -= 1
    else:
        p[index_of(seat, src)] -= sign
    dst = src - die
    if dst <= 0:
        p[26 + seat] += 1  # borne off
    else:
        i = index_of(seat, dst)
        if opp_at(pos, seat, dst) == 1:  # hit the blot
            p[i] = 0
            p[24 + (1 - seat)] += 1
        p[i] += sign
    return tuple(p)


def legal_steps(pos, seat, die):
    """All legal single-checker steps with one die: list of (src, new_pos)."""
    # A checker on the bar must enter before anything else may move.
    if own_at(pos, seat, BAR) > 0:
        sources = [BAR]
    else:
        sources = [d for d in range(1, 25) if own_at(pos, seat, d) > 0]

    steps = []
    for src in sources:
        dst = src - die
        if dst >= 1:
            # Ordinary move or entry: the point must not be held by 2+ opponents.
            if opp_at(pos, seat, dst) >= 2:
                continue
        else:
            # Bearing off: only when all fifteen are home.
            if not all_home(pos, seat):
                continue
            if dst < 0:
                # Die larger than needed: only from the highest occupied point.
                higher = any(own_at(pos, seat, d) > 0 for d in range(src + 1, 7))
                if higher:
                    continue
        steps.append((src, apply_step(pos, seat, src, die)))
    return steps


# ------------------------------------------------------------- whole turn

def all_sequences(pos, seat, dice_left):
    """Every way to keep playing until no remaining die can be played.

    Returns a list of (dice_played_in_order, final_position).
    """
    results = []
    stuck = True
    for die in sorted(set(dice_left)):
        rest = list(dice_left)
        rest.remove(die)
        for _src, nxt in legal_steps(pos, seat, die):
            stuck = False
            for played, final in all_sequences(nxt, seat, rest):
                results.append(([die] + played, final))
    if stuck:
        results.append(([], pos))
    return results


def legal_results(pos, seat, dice):
    """Set of positions resulting from every maximal legal turn."""
    pos = tuple(pos)
    d1, d2 = dice
    dice_left = [d1] * 4 if d1 == d2 else [d1, d2]

    sequences = all_sequences(pos, seat, dice_left)

    # Rule: as many dice as possible must be played.
    longest = max(len(played) for played, _ in sequences)
    sequences = [s for s in sequences if len(s[0]) == longest]

    # Rule: if either die can be played but not both, the higher must be played.
    if d1 != d2 and longest == 1:
        high = max(d1, d2)
        if any(played == [high] for played, _ in sequences):
            sequences = [s for s in sequences if s[0] == [high]]

    return set(final for _, final in sequences)


# ------------------------------------------------------------- formatting

def format_position(pos):
    return ",".join(str(v) for v in pos)


def canonical_line(pid, results):
    return "%s|%s" % (pid, ";".join(sorted(format_position(r) for r in results)))


def position_tuple(entry):
    return tuple(entry["board"]) + tuple(entry["bar"]) + tuple(entry["off"])


def mirror(pos):
    """The same position seen from the other seat."""
    board = tuple(-v for v in reversed(pos[:24]))
    return board + (pos[25], pos[24], pos[27], pos[26])


def main(argv):
    if len(argv) < 2:
        sys.stderr.write(__doc__)
        return 2
    with open(argv[1]) as f:
        corpus = json.load(f)
    out = sys.stdout
    if len(argv) >= 4 and argv[2] == "-o":
        out = open(argv[3], "w")
    for entry in corpus["positions"]:
        results = legal_results(position_tuple(entry), entry["turn"], entry["dice"])
        out.write(canonical_line(entry["id"], results) + "\n")
    if out is not sys.stdout:
        out.close()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
