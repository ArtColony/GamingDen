# Backgammon rules oracle

An independent reference implementation of backgammon move legality, used to
differentially test the PostScript rules engine in `games/backgammon`. It was written
blind (without reading the PostScript rules) from the US Backgammon Federation rules and
the state schema in `docs/contracts/pkboardgame.md` section 6. The file formats are those
of `games/backgammon/tests/DIFF-FORMAT.md`.

## Files

| File | What it is |
|---|---|
| `oracle.py` | The oracle. Python 3, standard library only. Brute force: enumerate every way to play the dice step by step, keep the longest turns, apply the higher-die rule. `python3 oracle.py positions.json` prints the canonical lines. |
| `gen_positions.py` | Generates the corpus and all the data files below. Seeded (`SEED`), deterministic. Also checks the oracle: every hand-written edge case against its hand-computed expected turns, mirror symmetry (seat 0 vs seat 1) and dice-order independence over the whole corpus, checker counts and pip arithmetic of every result. It refuses to write anything if a check fails. |
| `positions.json` | The corpus: `{"positions": [{id, board, bar, off, turn, dice, note?}]}`. Generated. |
| `positions.ps` | The same corpus as a PostScript array of dictionaries, the input of the PostScript dump. Generated. |
| `expected.txt` | The oracle's output for the corpus: one line `id|pos;pos;...` per position, each `pos` 28 comma-separated ints (24 board, bar0, bar1, off0, off1), the deduplicated, string-sorted set of positions after every maximal legal turn; the unchanged position when there is no legal move. Generated. |
| `scoring.json` | 26 finished games with the expected result: `{id, board, bar, off, winner, kind, points}`; `kind` is `single`, `gammon` or `backgammon`, `points` is 1/2/3 (cube at 1). Hand-labelled in `gen_positions.py` (`SCORING`) and cross-checked there against the rule. Generated. |
| `run-diff.sh` | Runs the PostScript dump over `positions.ps` (through `games/backgammon/tests/dump.sh`; falls back to `pscat --call bkgdump` on `dump.ps`) and compares with `expected.txt`. |
| `compare.py` | The comparison used by `run-diff.sh`: matches lines by id, reports the count compared and the first 10 mismatches with both outputs, exit status 1 on any mismatch, missing id or extra id. |

## Corpus

Ids are prefixed by kind:

- `edge-<name>-s0` / `-s1`: hand-written named edge cases (higher die only, forced order,
  bar entry, blocked bar, partial doubles, bear-off exact / overshoot / gap, hits, last
  checker). Each is written for seat 0 with hand-computed expected turns; the `-s1`
  entry is the mirrored position for seat 1. `edge-start-<dice>-s<seat>` is the start
  position with each of the 21 rolls.
- `sp-NNNN`: positions met in random self-play from the start position (a mix of random,
  racing, hitting and point-building policies, moves taken from the oracle's legal set).
- `rnd-NNNN`: random positions, 15 checkers a side, never both colours on a point; not
  necessarily reachable. Includes all-home bear-off positions and heavy bar positions.

No position in the corpus is a finished game.

## Regenerate

```sh
python3 tests/oracle/gen_positions.py    # positions.json positions.ps expected.txt scoring.json
```

## Run the differential test

From anywhere:

```sh
tests/oracle/run-diff.sh                 # exit 0 = identical
PS_OUT=/tmp/out-ps.txt tests/oracle/run-diff.sh   # keep the PostScript output
```

After any change to `oracle.py` or the corpus, regenerate before running the diff.

## Scoring rule used in `scoring.json`

The winner has borne off all 15. Single (1 point): the loser has borne off at least one
checker. Gammon (2): the loser has borne off none. Backgammon (3): the loser has borne off
none and has a checker on the bar or in the winner's home board (index 0..5 when seat 0
wins, 18..23 when seat 1 wins). The cube multiplier is not included.

`scoring.json` is data only: `run-diff.sh` does not exercise it. A PostScript test has to
load each game and compare the engine's result kind with `kind`.
