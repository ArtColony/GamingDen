# Differential test format: backgammon maximal-turn results

Two independent implementations (the PostScript rules in `games/backgammon/rules.ps` and a
blind oracle) read the same position file and must print byte-identical output.

## Input: a position file

A text file holding **one PostScript array of dictionaries** and nothing else that
executes (comments starting with `%` are allowed). It is plain data; whitespace and line
breaks are free. ASCII only.

```postscript
[
<< /id (start-31) /board [ -2 0 0 0 0 5  0 3 0 0 0 -5  5 0 0 0 -3 0  -5 0 0 0 0 2 ]
   /bar [0 0] /off [0 0] /turn 0 /dice [3 1] >>
<< /id (p2) /board [ 2 2 2 0 0 0  0 0 0 0 0 0  0 0 0 0 0 0  0 0 0 0 -2 -2 ]
   /bar [0 1] /off [9 10] /turn 1 /dice [6 6] >>
]
```

Fields (all required):

| Key | Value |
|---|---|
| `/id` | a string in parentheses, characters `[A-Za-z0-9_.-]` only (no spaces, no `|`, no parentheses) |
| `/board` | 24 integers, index 0..23. `> 0`: that many checkers of seat 0. `< 0`: that many of seat 1. |
| `/bar` | `[bar0 bar1]`: checkers on the bar for seat 0 and seat 1 |
| `/off` | `[off0 off1]`: checkers borne off |
| `/turn` | `0` or `1`: the seat that has just rolled and must now play |
| `/dice` | `[a b]`, each 1..6, the roll as rolled. `a == b` is a double (up to four plays). |

Geometry (contract `docs/contracts/pkboardgame.md` section 6): seat 0 moves from high
index to low, its home board is index 0..5, it bears off below index 0, and it enters from
the bar with die `d` on index `24 - d`. Seat 1 moves from low to high, home 18..23, bears
off above 23, enters with die `d` on index `d - 1`.

The position is the start of the turn: no die has been played yet. Positions need not be
reachable in a real game and need not hold 15 checkers a side, but each side has at most
15 checkers, and a point never holds both colours.

## Output: one line per input position, in input order

```
id|pos;pos;pos
```

- `id` is the `/id` string, then a `|`.
- Each `pos` is a **resulting position after one complete maximal turn** by `/turn` with
  `/dice`: 28 integers joined by `,` with no spaces:
  `board[0],...,board[23],bar0,bar1,off0,off1`. Negative numbers are written with a
  leading `-` (`-2`), zero as `0`, never `+` or `-0`.
- The set of positions is **deduplicated** (different move orders that reach the same
  position count once) and **sorted lexicographically as byte strings** (Python:
  `sorted(set(strings))`; ASCII order, so `,` < `-` < `0`..`9`).
- Positions are joined by `;`. No trailing `;`, no trailing spaces. Lines end with `\n`.
- When the side to move has **no legal move at all**, the line holds exactly one position:
  the unchanged input position.

"Maximal turn" is the standard rule: as many dice as possible must be played (both dice
of a non-double, up to four of a double); when either die of a non-double can be played
but not both, the higher must be played; when only one specific die can be played, that
one is. A turn that bears off the last checker simply ends there (it is maximal if no
longer sequence exists). Only turns of maximal length (subject to the higher-die rule)
appear in the output.

No other lines are printed on stdout (no header, no summary).

Verified examples (real output of `dump.sh` for `data/positions-sample.ps`):

```
closed-out|3,3,3,3,3,0,0,0,0,0,0,0,0,0,0,0,0,0,-2,-2,-2,-2,-2,-2,1,0,0,3
bearoff-high|2,2,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,-3,-3,-3,-2,-2,-2,0,0,10,0
```

`closed-out`: seat 0 is on the bar against six closed points, so the position is
unchanged. `bearoff-high`: seat 0 has `[2 2 0 3 0 0]` at home and rolls 6-5; both dice
bear off from index 3, the highest occupied point. The first sample position (`start-31`,
seat 0 rolling 3-1 from the start) has 16 results; the full expected output is in
`data/positions-sample.expected.txt`.

## Running the PostScript side

From the repository root:

```sh
games/backgammon/tests/dump.sh PATH/TO/positions.ps > out-ps.txt
```

which is

```sh
.tools/bin/pscat --read-root . --headless \
  --call bkgdump --define positions=PATH/TO/positions.ps \
  games/backgammon/tests/dump.ps
```

The position file must be inside the repository (the interpreter's read root). A sample
file is `games/backgammon/tests/data/positions-sample.ps`. Compare with
`diff out-ps.txt out-oracle.txt`; any difference is a rules disagreement.
