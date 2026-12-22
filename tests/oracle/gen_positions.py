#!/usr/bin/env python3
"""Generate the differential-test corpus for the backgammon rules engine.

Deterministic: one seeded random.Random, no sets iterated unsorted.

Writes, next to this file:
    positions.json   the corpus (id, board, bar, off, turn, dice)
    positions.ps     the same corpus as PostScript data (see DIFF-FORMAT.md)
    expected.txt     the oracle's canonical output for the corpus
    scoring.json     finished games with the expected result kind

Three kinds of position:
    edge-*   hand-written named edge cases. Each is written for seat 0 with a
             hand-computed list of expected turns, checked against the oracle
             here, and also emitted mirrored for seat 1.
    sp-*     positions met during random self-play from the start position,
             moves chosen from the oracle's own legal set.
    rnd-*    random legal-looking positions (15 checkers a side, never both
             colours on a point), not necessarily reachable.
"""

import json
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import oracle  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
SEED = 20261222
START = (-2, 0, 0, 0, 0, 5, 0, 3, 0, 0, 0, -5, 5, 0, 0, 0, -3, 0, -5, 0, 0, 0, 0, 2,
         0, 0, 0, 0)

N_SELF_PLAY = 2600
N_RANDOM = 700


# ------------------------------------------------------------ edge cases
#
# Each case is for seat 0 (moving from high index to low, home 0..5, entering
# from the bar with die d on index 24 - d). `mine` and `theirs` map board
# index -> checker count. Checkers not placed are counted as already borne
# off, so that both sides always total 15 (if that would leave the opponent
# with all 15 off, one of them is parked on the opponent's bar instead). `expect` is the hand-computed list
# of maximal turns, each a list of (from, to) with "bar" and "off"; the
# expected result set is what those turns produce when applied by the dumb
# applier below (which knows nothing about legality).

def E(name, mine, theirs, dice, expect, bar=(0, 0), note=""):
    return dict(name=name, mine=mine, theirs=theirs, dice=dice, expect=expect,
                bar=bar, note=note)


SIX_POINT_BOARD = {18: 2, 19: 2, 20: 2, 21: 2, 22: 2, 23: 2}

EDGE_CASES = [
    # ---- higher / lower die rules
    E("higher-die-only", {10: 1}, {3: 2}, [6, 1], [[(10, 4)]],
      note="6 or 1 playable, never both (3 blocked): the 6 must be played"),
    E("higher-die-only-dice-reversed", {10: 1}, {3: 2}, [1, 6], [[(10, 4)]],
      note="same, dice given low-high"),
    E("lower-die-only", {10: 1}, {4: 2, 3: 2}, [6, 1], [[(10, 9)]],
      note="6 blocked outright; 1 then 6 blocked: only the 1 is playable"),
    E("order-forced-low-then-high", {12: 1}, {6: 2}, [6, 1], [[(12, 11), (11, 5)]],
      note="6 first is blocked, 1 then 6 plays both"),
    E("order-forced-high-then-low", {12: 1}, {9: 2}, [4, 3], [[(12, 8), (8, 5)]],
      note="3 first is blocked, 4 then 3 plays both"),
    E("must-use-both-excludes-dead-end", {9: 1, 6: 1}, {2: 2, 1: 2}, [5, 2],
      [[(9, 4), (6, 4)]],
      note="9/7 with the 2 leaves the 5 unplayable, so it is illegal"),
    E("higher-die-only-from-bar", {}, {16: 2}, [5, 3], [[("bar", 19)]], bar=(1, 0),
      note="can enter with either; whichever enters, the other die is blocked"),
    E("fully-blocked", {12: 1}, {6: 2, 7: 2}, [6, 5], [[]],
      note="no legal move: position unchanged"),
    E("jump-prime-and-bear-off", {12: 1}, {11: 2, 10: 2, 9: 2, 8: 2, 7: 2}, [6, 6],
      [[(12, 6), (6, 0), (0, "off")]],
      note="home status is re-checked mid-turn; turn ends when the last checker is off"),

    # ---- bar
    E("bar-enter-then-any", {12: 1}, {}, [3, 1],
      [[("bar", 21), (21, 20)], [("bar", 21), (12, 11)], [("bar", 23), (12, 9)]],
      bar=(1, 0)),
    E("bar-all-entry-points-blocked", {12: 1}, SIX_POINT_BOARD, [6, 5], [[]], bar=(1, 0)),
    E("bar-all-blocked-doubles", {12: 1}, SIX_POINT_BOARD, [4, 4], [[]], bar=(1, 0)),
    E("bar-two-on-bar-one-enters", {}, {20: 2}, [4, 2], [[("bar", 22)]], bar=(2, 0)),
    E("bar-two-on-bar-both-enter", {10: 1}, {}, [4, 2], [[("bar", 20), ("bar", 22)]],
      bar=(2, 0)),
    E("bar-enter-hit-continue", {}, {21: 1, 18: 2}, [3, 6], [[("bar", 21), (21, 15)]],
      bar=(1, 0)),
    E("bar-enter-low-then-stuck", {}, {18: 2, 17: 2}, [6, 1], [[("bar", 23)]], bar=(1, 0)),
    E("bar-doubles-three-enter-fourth-blocked", {}, {20: 2}, [2, 2],
      [[("bar", 22), ("bar", 22), ("bar", 22)]], bar=(3, 0)),
    E("bar-doubles-blocked", {10: 1}, {20: 2}, [4, 4], [[]], bar=(1, 0)),
    E("bar-enter-then-other-checker", {10: 1}, {18: 2, 16: 2}, [6, 2],
      [[("bar", 22), (10, 4)]], bar=(1, 0)),
    E("bar-blocked-other-checker-may-not-move", {10: 1}, {18: 2, 22: 2}, [6, 2], [[]],
      bar=(1, 0), note="the checker on 10 could move, but the bar comes first"),
    E("bar-second-checker-stays-on-bar", {10: 1}, {18: 2}, [6, 2], [[("bar", 22)]],
      bar=(2, 0), note="one enters with the 2; the 6 may not be played from 10"),
    E("bar-both-sides-on-bar", {}, {19: 1}, [5, 4],
      [[("bar", 19), (19, 15)], [("bar", 20), (20, 15)]], bar=(1, 1)),
    E("bar-enter-on-own-point", {21: 2}, {}, [3, 3],
      [[("bar", 21), (21, 18), (21, 18), (21, 18)],
       [("bar", 21), (21, 18), (21, 18), (18, 15)],
       [("bar", 21), (21, 18), (18, 15), (15, 12)]],
      bar=(1, 0)),

    # ---- doubles
    E("doubles-four-steps", {20: 1}, {}, [3, 3],
      [[(20, 17), (17, 14), (14, 11), (11, 8)]]),
    E("doubles-two-then-blocked", {20: 1}, {11: 2}, [3, 3], [[(20, 17), (17, 14)]]),
    E("doubles-three-then-blocked", {20: 1, 9: 1}, {5: 2}, [5, 5],
      [[(20, 15), (15, 10), (9, 4)]]),
    E("doubles-none", {20: 1}, {14: 2}, [6, 6], [[]]),
    E("doubles-triple-hit", {12: 1}, {10: 1, 8: 1, 6: 1}, [2, 2],
      [[(12, 10), (10, 8), (8, 6), (6, 4)]]),

    # ---- bearing off
    E("bear-off-exact-or-move-down", {5: 1, 2: 1}, {}, [6, 3],
      [[(5, "off"), (2, "off")], [(5, 2), (2, "off")]],
      note="6/off 3/off, or 6/3 then the 6 bears off from the now-highest 3 point"),
    E("bear-off-overshoot-allowed", {3: 1, 1: 1}, {}, [6, 5], [[(3, "off"), (1, "off")]]),
    E("bear-off-overshoot-forbidden-behind", {5: 1, 1: 2}, {}, [4, 3],
      [[(5, 1), (1, "off")]],
      note="the 2 point may not be cleared with a 3/4 while the 6 point is occupied"),
    E("bear-off-gap", {5: 2, 2: 1}, {}, [5, 4], [[(5, 0), (5, 1)]],
      note="no checker on the 5 or 4 point: must move down from the 6 point"),
    E("bear-off-not-all-home", {7: 1, 0: 1}, {}, [6, 1],
      [[(7, 1), (1, 0)], [(7, 1), (0, "off")]],
      note="the ace may bear off only after the outside checker has come home"),
    E("bear-off-blocked-in-home", {5: 1}, {3: 2}, [2, 1], [[(5, 4), (4, 2)]]),
    E("bear-off-hit-in-home", {5: 1, 4: 1}, {2: 1}, [3, 6],
      [[(5, "off"), (4, 1)], [(5, 2), (4, "off")]]),
    E("bear-off-doubles-overshoot", {4: 1, 3: 1}, {}, [6, 6],
      [[(4, "off"), (3, "off")]]),
    E("bear-off-doubles-come-home-first", {6: 1, 0: 1}, {}, [1, 1],
      [[(6, 5), (0, "off"), (5, 4), (4, 3)], [(6, 5), (5, 4), (4, 3), (3, 2)]]),
    E("bear-off-after-being-hit", {20: 1, 2: 2}, {}, [2, 1],
      [[(20, 18), (18, 17)], [(20, 18), (2, 1)], [(20, 19), (2, 0)], [(2, 0), (2, 1)]],
      note="mover has 12 off but a checker far out: no bearing off"),
    E("bear-off-opponent-on-bar-irrelevant", {3: 1, 1: 1}, {}, [4, 2],
      [[(3, "off"), (1, "off")], [(3, 1), (1, "off")]], bar=(0, 2)),

    # ---- last checker
    E("last-checker-either-die", {0: 1}, {}, [6, 5], [[(0, "off")]]),
    E("last-checker-needs-both", {5: 1}, {}, [2, 1], [[(5, 3), (3, 2)]]),
    E("last-checker-one-or-two-steps", {3: 1}, {}, [3, 1], [[(3, "off")]],
      note="4/off, or 4/3/off: same final position, reported once"),
    E("last-two-checkers-doubles", {1: 1, 0: 1}, {}, [1, 1],
      [[(1, 0), (0, "off"), (0, "off")]]),

    # ---- hitting
    E("hit-then-continue", {12: 1}, {8: 1}, [4, 2],
      [[(12, 8), (8, 6)], [(12, 10), (10, 6)]],
      note="same destination, but one route hits"),
    E("hit-either-blot", {12: 1}, {10: 1, 8: 1}, [4, 2],
      [[(12, 10), (10, 6)], [(12, 8), (8, 6)]]),
    E("hit-during-bear-in", {7: 1, 3: 2}, {4: 1}, [3, 2],
      [[(7, 4), (4, 2)], [(7, 4), (3, 1)], [(7, 5), (5, 2)], [(7, 5), (3, 0)],
       [(3, 0), (3, 1)]]),
    E("hit-two-checkers-one-turn", {12: 1, 10: 1}, {9: 1, 6: 1}, [3, 4],
      [[(12, 9), (10, 6)], [(12, 9), (9, 5)], [(12, 8), (8, 5)], [(12, 8), (10, 7)],
       [(10, 7), (7, 3)], [(10, 6), (6, 3)]]),
]


def build_edge_position(case):
    board = [0] * 24
    for i, n in case["mine"].items():
        board[i] += n
    for i, n in case["theirs"].items():
        assert board[i] == 0, case["name"]
        board[i] -= n
    bar = list(case["bar"])
    off0 = 15 - sum(case["mine"].values()) - bar[0]
    off1 = 15 - sum(case["theirs"].values()) - bar[1]
    if off1 == 15:
        # The game would already be over. Park one opposing checker on the
        # opponent's bar, where it cannot affect the mover's options.
        bar[1] += 1
        off1 -= 1
    assert off0 >= 0 and off1 >= 0, case["name"]
    return tuple(board) + (bar[0], bar[1], off0, off1)


def dumb_apply(pos, turn):
    """Apply seat-0 (from, to) steps with no legality checking at all."""
    p = list(pos)
    for frm, to in turn:
        if frm == "bar":
            assert p[24] > 0
            p[24] -= 1
        else:
            assert p[frm] > 0
            p[frm] -= 1
        if to == "off":
            p[26] += 1
        else:
            assert p[to] >= -1
            if p[to] == -1:
                p[to] = 0
                p[25] += 1
            p[to] += 1
    return tuple(p)


def edge_entries():
    entries = []
    failures = []
    names = set()
    for case in EDGE_CASES:
        assert case["name"] not in names, case["name"]
        names.add(case["name"])
        pos = build_edge_position(case)
        dice = case["dice"]
        hand = set(dumb_apply(pos, t) for t in case["expect"])
        got = oracle.legal_results(pos, 0, dice)
        if got != hand:
            failures.append((case["name"], sorted(hand), sorted(got)))
        entries.append(entry("edge-%s-s0" % case["name"], pos, 0, dice, case["note"]))
        entries.append(entry("edge-%s-s1" % case["name"], oracle.mirror(pos), 1, dice,
                             case["note"]))
    # The start position with every roll, both seats (no hand expectation).
    for d1 in range(1, 7):
        for d2 in range(d1, 7):
            for seat in (0, 1):
                entries.append(entry("edge-start-%d%d-s%d" % (d1, d2, seat), START, seat,
                                     [d1, d2], "start position"))
    return entries, failures


def entry(pid, pos, turn, dice, note=""):
    e = {"id": pid, "board": list(pos[:24]), "bar": [pos[24], pos[25]],
         "off": [pos[26], pos[27]], "turn": turn, "dice": list(dice)}
    if note:
        e["note"] = note
    return e


# ------------------------------------------------------------ self-play

def pips(pos, seat):
    total = 25 * pos[24 + seat]
    for dist in range(1, 25):
        total += dist * oracle.own_at(pos, seat, dist)
    return total


def choose(rng, policy, results, seat):
    options = sorted(results)
    if policy == "race":       # run home: reaches bear-offs quickly
        best = min(pips(p, seat) for p in options)
        options = [p for p in options if pips(p, seat) == best]
    elif policy == "hitter":   # hit whenever possible: lots of bar play
        best = max(p[24 + (1 - seat)] for p in options)
        options = [p for p in options if p[24 + (1 - seat)] == best]
    elif policy == "builder":  # fewest blots: primes and blocked entries
        def blots(p):
            return sum(1 for d in range(1, 25) if oracle.own_at(p, seat, d) == 1)
        best = min(blots(p) for p in options)
        options = [p for p in options if blots(p) == best]
    return rng.choice(options)


def self_play_entries(rng, count):
    seen = set()
    entries = []
    policies = ["random", "race", "hitter", "builder"]
    while len(entries) < count:
        pos = START
        seat = rng.randrange(2)
        policy = [rng.choice(policies), rng.choice(policies)]
        for _turn in range(400):
            if pos[26] == 15 or pos[27] == 15:
                break
            dice = [rng.randint(1, 6), rng.randint(1, 6)]
            key = (pos, seat, tuple(dice))
            # keep about half the positions met, so games contribute evenly
            if key not in seen and rng.random() < 0.5 and len(entries) < count:
                seen.add(key)
                entries.append(entry("sp-%04d" % (len(entries) + 1), pos, seat, dice))
            # a little noise so that the fixed policies do not repeat games
            pol = policy[seat] if rng.random() < 0.8 else "random"
            pos = choose(rng, pol, oracle.legal_results(pos, seat, dice), seat)
            seat = 1 - seat
    return entries


# ------------------------------------------------------------ random positions

def random_position(rng, style):
    """15 checkers a side over board/bar/off, never both colours on a point."""
    board = [0] * 24
    bar = [0, 0]
    off = [0, 0]
    for seat in (0, 1):
        sign = 1 if seat == 0 else -1
        left = 15
        if style == "bearoff" and seat == 0 or style == "bearoff-both":
            # everything home for this seat (mirrored later for variety)
            off[seat] = rng.randint(0, 13)
            dists = list(range(1, 7))
        elif style == "bar":
            bar[seat] = rng.choice([0, 1, 1, 2, 3])
            off[seat] = rng.choice([0, 0, 0, rng.randint(0, 8)])
            dists = list(range(1, 25))
        else:
            bar[seat] = rng.choice([0, 0, 0, 0, 1, 2])
            off[seat] = rng.choice([0, 0, 0, rng.randint(0, 12)])
            dists = list(range(1, 25))
        left -= bar[seat] + off[seat]
        free = [d for d in dists if board[oracle.index_of(seat, d)] * sign >= 0
                and (board[oracle.index_of(seat, d)] == 0 or seat == 0)]
        # stack on a handful of points so that made points (blocks) are common
        points = rng.sample(free, min(len(free), rng.randint(2, 8)))
        while left > 0:
            d = rng.choice(points)
            board[oracle.index_of(seat, d)] += sign
            left -= 1
    return tuple(board) + (bar[0], bar[1], off[0], off[1])


def random_entries(rng, count):
    entries = []
    seen = set()
    styles = ["any", "any", "bar", "bar", "bearoff", "bearoff-both"]
    while len(entries) < count:
        pos = random_position(rng, rng.choice(styles))
        seat = rng.randrange(2)
        if seat == 1:
            pos = oracle.mirror(pos)
        dice = [rng.randint(1, 6), rng.randint(1, 6)]
        key = (pos, seat, tuple(dice))
        if key in seen:
            continue
        seen.add(key)
        entries.append(entry("rnd-%04d" % (len(entries) + 1), pos, seat, dice))
    return entries


# ------------------------------------------------------------ scoring fixtures
#
# Finished games. The winner has all 15 off; `loser` maps board index -> count
# (positive counts; the sign is applied for the loser's seat), with the rest
# of the loser's checkers on the bar (`bar`) or borne off.
# Standard rule: gammon when the loser has borne off none; backgammon when in
# addition the loser has a checker on the bar or in the WINNER's home board
# (0..5 when seat 0 wins, 18..23 when seat 1 wins); otherwise single.

def S(name, winner, loser, kind, bar=0, note=""):
    return dict(name=name, winner=winner, loser=loser, kind=kind, bar=bar, note=note)


SCORING = [
    # seat 0 wins: loser is seat 1 (home 18..23); seat 0's home is 0..5
    S("s0-single-one-off", 0, {18: 5, 19: 5, 20: 4}, "single"),
    S("s0-single-many-off", 0, {23: 1}, "single"),
    S("s0-single-loser-in-winners-home-but-has-borne-off", 0, {0: 2, 23: 12}, "single",
      note="near miss: a checker in the winner's home, but one checker is off"),
    S("s0-single-loser-on-bar-but-has-borne-off", 0, {20: 10}, "single", bar=2,
      note="near miss: on the bar, but three are off"),
    S("s0-gammon-all-home", 0, {18: 3, 19: 3, 20: 3, 21: 2, 22: 2, 23: 2}, "gammon",
      note="near miss for single: all home, none off"),
    S("s0-gammon-start-like", 0, {11: 5, 16: 3, 18: 5, 12: 2}, "gammon"),
    S("s0-gammon-just-outside-winners-home", 0, {6: 1, 18: 14}, "gammon",
      note="index 6 is the winner's bar point, outside the home board"),
    S("s0-gammon-outfield", 0, {6: 2, 7: 2, 12: 3, 17: 4, 23: 4}, "gammon"),
    S("s0-backgammon-in-winners-home", 0, {5: 1, 18: 14}, "backgammon",
      note="index 5 is the winner's six point"),
    S("s0-backgammon-on-winners-ace", 0, {0: 2, 11: 5, 16: 3, 18: 5}, "backgammon"),
    S("s0-backgammon-on-bar", 0, {18: 14}, "backgammon", bar=1),
    S("s0-backgammon-bar-and-home", 0, {2: 1, 20: 12}, "backgammon", bar=2),
    S("s0-backgammon-all-on-bar-and-back", 0, {0: 5, 1: 5}, "backgammon", bar=5),
    # seat 1 wins: loser is seat 0 (home 0..5); seat 1's home is 18..23
    S("s1-single-one-off", 1, {0: 5, 1: 5, 2: 4}, "single"),
    S("s1-single-many-off", 1, {0: 1}, "single"),
    S("s1-single-loser-in-winners-home-but-has-borne-off", 1, {23: 2, 0: 12}, "single",
      note="near miss: a checker in the winner's home, but one checker is off"),
    S("s1-single-loser-on-bar-but-has-borne-off", 1, {3: 10}, "single", bar=2),
    S("s1-gammon-all-home", 1, {0: 3, 1: 3, 2: 3, 3: 2, 4: 2, 5: 2}, "gammon"),
    S("s1-gammon-start-like", 1, {5: 5, 7: 3, 12: 5, 11: 2}, "gammon"),
    S("s1-gammon-just-outside-winners-home", 1, {17: 1, 5: 14}, "gammon",
      note="index 17 is the winner's bar point, outside the home board"),
    S("s1-gammon-outfield", 1, {17: 2, 16: 2, 11: 3, 6: 4, 0: 4}, "gammon"),
    S("s1-backgammon-in-winners-home", 1, {18: 1, 5: 14}, "backgammon",
      note="index 18 is the winner's six point"),
    S("s1-backgammon-on-winners-ace", 1, {23: 2, 12: 5, 7: 3, 5: 5}, "backgammon"),
    S("s1-backgammon-on-bar", 1, {5: 14}, "backgammon", bar=1),
    S("s1-backgammon-bar-and-home", 1, {21: 1, 3: 12}, "backgammon", bar=2),
    S("s1-backgammon-all-on-bar-and-back", 1, {23: 5, 22: 5}, "backgammon", bar=5),
]

POINTS = {"single": 1, "gammon": 2, "backgammon": 3}


def scoring_kind(pos, winner):
    """The standard rule, used only to cross-check the hand labels above."""
    loser = 1 - winner
    if pos[26 + loser] > 0:
        return "single"
    in_winner_home = any(oracle.own_at(pos, loser, d) > 0 for d in range(19, 25))
    if pos[24 + loser] > 0 or in_winner_home:
        return "backgammon"
    return "gammon"


def scoring_entries():
    out = []
    for s in SCORING:
        winner, loser = s["winner"], 1 - s["winner"]
        sign = 1 if loser == 0 else -1
        board = [0] * 24
        for i, n in s["loser"].items():
            board[i] = sign * n
        bar = [0, 0]
        off = [0, 0]
        bar[loser] = s["bar"]
        off[winner] = 15
        off[loser] = 15 - sum(s["loser"].values()) - s["bar"]
        assert off[loser] >= 0, s["name"]
        pos = tuple(board) + tuple(bar) + tuple(off)
        assert scoring_kind(pos, winner) == s["kind"], s["name"]
        e = {"id": "score-" + s["name"], "board": board, "bar": bar, "off": off,
             "winner": winner, "kind": s["kind"], "points": POINTS[s["kind"]]}
        if s["note"]:
            e["note"] = s["note"]
        out.append(e)
    return out


# ------------------------------------------------------------ checks

def check_corpus(entries):
    """Sanity checks on the corpus and on the oracle itself (mirror symmetry)."""
    problems = []
    ids = set()
    for e in entries:
        pos = oracle.position_tuple(e)
        seat, dice = e["turn"], e["dice"]
        assert e["id"] not in ids, e["id"]
        ids.add(e["id"])
        own0 = sum(v for v in pos[:24] if v > 0) + pos[24] + pos[26]
        own1 = -sum(v for v in pos[:24] if v < 0) + pos[25] + pos[27]
        assert own0 == 15 and own1 == 15, e["id"]
        assert pos[26] < 15 and pos[27] < 15, e["id"]
        results = oracle.legal_results(pos, seat, dice)
        total = sum(dice) * (2 if dice[0] == dice[1] else 1)
        for r in results:
            a = sum(v for v in r[:24] if v > 0) + r[24] + r[26]
            b = -sum(v for v in r[:24] if v < 0) + r[25] + r[27]
            if a != 15 or b != 15:
                problems.append((e["id"], "checker count"))
            if pips(pos, seat) - pips(r, seat) > total:
                problems.append((e["id"], "pip drop exceeds dice"))
            if r[24 + seat] > pos[24 + seat] or r[26 + (1 - seat)] != pos[26 + (1 - seat)]:
                problems.append((e["id"], "mover bar grew or opponent off changed"))
        mirrored = oracle.legal_results(oracle.mirror(pos), 1 - seat, dice)
        if set(oracle.mirror(r) for r in results) != mirrored:
            problems.append((e["id"], "mirror asymmetry"))
        if oracle.legal_results(pos, seat, dice[::-1]) != results:
            problems.append((e["id"], "dice order matters"))
    return problems


# ------------------------------------------------------------ PostScript data

def ps_array(values):
    return "[" + " ".join(str(v) for v in values) + "]"


def write_ps(entries, path):
    """PostScript data, as documented in games/backgammon/tests/DIFF-FORMAT.md."""
    with open(path, "w") as f:
        f.write("%!PS\n")
        f.write("% Backgammon differential-test corpus. GENERATED by\n")
        f.write("% tests/oracle/gen_positions.py - do not edit.\n")
        f.write("%% %d positions.\n" % len(entries))
        f.write("[\n")
        for e in entries:
            f.write("<< /id (%s) /board %s /bar %s /off %s /turn %d /dice %s >>\n" % (
                e["id"], ps_array(e["board"]), ps_array(e["bar"]), ps_array(e["off"]),
                e["turn"], ps_array(e["dice"])))
        f.write("]\n")


# ------------------------------------------------------------ main

def main():
    rng = random.Random(SEED)
    edges, failures = edge_entries()
    if failures:
        for name, hand, got in failures:
            sys.stderr.write("EDGE CASE DISAGREES WITH HAND EXPECTATION: %s\n" % name)
            sys.stderr.write("  hand:   %s\n" % [oracle.format_position(p) for p in hand])
            sys.stderr.write("  oracle: %s\n" % [oracle.format_position(p) for p in got])
        return 1
    entries = edges + self_play_entries(rng, N_SELF_PLAY) + random_entries(rng, N_RANDOM)
    problems = check_corpus(entries)
    if problems:
        for p in problems[:20]:
            sys.stderr.write("CHECK FAILED: %s: %s\n" % p)
        return 1

    with open(os.path.join(HERE, "positions.json"), "w") as f:
        f.write('{"format": 1, "seed": %d, "positions": [\n' % SEED)
        f.write(",\n".join(json.dumps(e) for e in entries))
        f.write("\n]}\n")
    write_ps(entries, os.path.join(HERE, "positions.ps"))
    with open(os.path.join(HERE, "expected.txt"), "w") as f:
        for e in entries:
            results = oracle.legal_results(oracle.position_tuple(e), e["turn"], e["dice"])
            f.write(oracle.canonical_line(e["id"], results) + "\n")
    scoring = scoring_entries()
    with open(os.path.join(HERE, "scoring.json"), "w") as f:
        f.write('{"format": 1, "games": [\n')
        f.write(",\n".join(json.dumps(e) for e in scoring))
        f.write("\n]}\n")

    kinds = {}
    for e in entries:
        k = e["id"].split("-")[0]
        kinds[k] = kinds.get(k, 0) + 1
    print("positions: %d %s; scoring fixtures: %d" % (len(entries), sorted(kinds.items()),
                                                      len(scoring)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
