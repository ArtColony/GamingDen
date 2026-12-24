# Testing

Every command runs from the repository root. Run `bash scripts/setup.sh` once first: it
installs the pinned `pscat` 0.8.0 CLI into `.tools/` and builds `gdhost`.

Results are recorded in [STATUS.md](STATUS.md), not here. The "Entry point" column was
checked against the tree on 2026-12-24: **present** means the file existed on that date.
`bash tests/run-all.sh` runs the suites of section 1 and the application and security
suites of section 6; it fails if one of them is missing.

## 1. Suites

| Suite | Command | Entry point | Covers |
|---|---|---|---|
| Rules (all) | `bash tests/run-rules.sh` (`-v` prints every test line; file arguments run a subset) | present | Runs every `sdk/tests/test-*.ps` and `games/*/tests/test-*.ps`, and checks the differential-test dump against its recorded sample |
| Game SDK alone | `.tools/bin/pscat --read-root . --headless sdk/tests/test-pkboardgame.ps` | present | `sdk/pkboardgame.ps` without backgammon |
| Rules: opening | `.tools/bin/pscat --read-root . --headless games/backgammon/tests/test-opening.ps` | present | Opening roll, first position, describe and evaluate |
| Rules: moves | `.tools/bin/pscat --read-root . --headless games/backgammon/tests/test-moves.ps` | present | Maximum dice use, higher-die rule, doubles, hits, bar entry, bearing off, blocked points, pips |
| Rules: cube | `.tools/bin/pscat --read-root . --headless games/backgammon/tests/test-cube.ps` | present | Doubling cube, scoring (single, gammon, backgammon), match play, Crawford, money game |
| Rules: others | `bash tests/run-rules.sh games/backgammon/tests/test-playout.ps games/backgammon/tests/test-legal-closure.ps` | present | Seeded playouts to completion; closure of the legal-action set |
| Rules: match | `.tools/bin/pscat --read-root . --headless games/backgammon/tests/test-match.ps` | present | `Match`: who may act, submit errors, keys, forced and drawn chance, log and listeners, snapshot, restore, replay |
| Rules oracle | `bash tests/oracle/run-diff.sh` | present | Differential test of legal maximal turns against the independent Python oracle over the generated corpus ([tests/oracle/README.md](../tests/oracle/README.md)) |
| Host | `cd host && cargo test` | present (`host/src/*.rs` unit tests, `host/tests/e2e.rs`) | Lifecycle, snapshot across processes, budgets, read roots, services (capability, backpressure, timeout, cancel), storage, memory, manifests, plain-data codec, layers, headless modes |
| Social | `bash tests/social/run.sh` (`--bench` adds timing) | present | Character instances, memory records, prompt assembly, the floor, budgets, behaviour when services fail, policy overrides, stand-in characters, rooms and their log (with a seeded random mix of restarts and storage failures); runs on the scripted host `tests/social/harness.ps`; also needs a built `gdhost` and `python3` |
| Actor | `bash tests/actor/run.sh` | present | Determinism for a seed, idle motion, cues, speech and visemes, four actors, personas on actors |
| Actor benchmark | `bash tests/actor/run.sh --bench` | present | Prints timing; not pass/fail |
| Personas | `.tools/bin/pscat --read-root . --headless tests/personas/check.ps` | present | Every `personas/<id>/` against social contract section 1 |
| Kernel | `.tools/bin/pscat --read-root . --headless tests/sdk/kernel_test.ps` | present | `gd-call`, stand-in services, topics, catalog and package loading under plain `pscat` |
| Contracts | `python3 tests/contracts.py` (`-v` prints the names) | present | `docs/contracts/` and the code name the same operators, services and ops, `gdhost` commands and options, and manifest fields; needs no build |
| UI demo | `.tools/bin/pscat --read-root . --png /tmp/gd-ui.png tests/ui/ui_demo.ps` | present | Drives the widget set with events, prints `PASS` lines and renders a PNG to look at |

A PostScript suite passes when its output ends with a `PASS` / `RESULT: PASS` line and
contains no `FAIL` line and no PostScript error. The shell wrappers turn that into an
exit status; a bare `pscat` invocation does not, so read the output.

Run everything:

```sh
bash scripts/setup.sh
bash tests/run-all.sh          # --quick skips the host's cargo tests and the oracle
```

The host cuts a call that takes more than 2 s of wall time, so on a very busy machine the
application suites can fail without a defect (#94). Repeat such a failure on an idle
machine or read the CI run before you look for a cause in the code.

## 2. Host headless modes (runtime contract section 10)

The window is not needed for most host testing. `gdhost` is at
`host/target/release/gdhost` after setup.

```sh
host/target/release/gdhost script tests/host/miniapp/smoke.jsonl --root tests/host/miniapp
host/target/release/gdhost shot --out /tmp/gd-shot.png --ticks 30 --root tests/host/miniapp
host/target/release/gdhost catalog --root tests/host/miniapp
host/target/release/gdhost catalog            # the packages of this repository
```

- `script` feeds one JSON event per line and prints the application's log lines; time
  advances only by `{"Name":"Tick","ticks":N}` lines, so a script is deterministic.
- `shot` does the same and writes the composited layers to a PNG.
- Both use the deterministic fake inference and silent speech adapters unless
  `--live-services` is given.
- `tests/host/miniapp/` is a minimal application with a valid game (`dice`), a package
  whose entry fails (`broken`) and a manifest that tries to leave its directory
  (`escape`).

The contract lists every command and option, and `python3 tests/contracts.py` holds it to
the binary's source.

## 3. Regenerating fixtures

```sh
python3 tests/oracle/gen_positions.py     # rewrites positions.json, positions.ps, expected.txt, scoring.json
bash scripts/gallery-characters.sh        # character sheets in gallery/characters/
bash scripts/gallery-actors.sh            # actor renders in gallery/actors/
bash scripts/gallery-board.sh             # board renders
```

`gen_positions.py` checks the oracle against hand-computed edge cases and symmetry
before it writes anything. Do not edit `tests/oracle/oracle.py` to make a PostScript
failure disappear: the oracle is independent on purpose; a disagreement is resolved from
the rules text.

## 4. What a change must run

| You changed | Run at least |
|---|---|
| `games/backgammon/rules.ps`, `sdk/pkboardgame.ps` | `bash tests/run-rules.sh` and the oracle differential |
| `games/backgammon/board.ps`, `themes.ps` | `bash scripts/gallery-board.sh` and look at the result |
| `sdk/actor.ps`, `cast/` | `bash tests/actor/run.sh` |
| `sdk/director.ps`, `sdk/memory.ps`, `sdk/characters.ps`, `sdk/room.ps`, `policies/` | `bash tests/social/run.sh` |
| `personas/` | The personas check and `bash tests/actor/run.sh` |
| `sdk/base.ps`, `sdk/kernel.ps` | The kernel test, then everything (all suites load them) |
| `host/` | `cd host && cargo test` |
| An operator, a service op, a `gdhost` command or option, a manifest field | `python3 tests/contracts.py`; the contract changes in the same commit |
| A contract in `docs/contracts/` | Everything; and the host and `sdk/` change in the same commit |

## 5. Tests that do not exist yet

- Remote play: reconnect, duplicate commands, authorisation, visibility (#26).
- Push-to-talk, and real speech and audio devices (#15). A real model: tried by hand only.
- The window itself: a person goes through section 7 before a release (#46).
- A room that loops or raises an error while it loads (#85), and the flood of requests the
  host answers at once (#83): both tried by hand.

CI (`.github/workflows/ci.yml`) runs every suite of `tests/run-all.sh` on each pull
request; its `ci-ok` job is the check `main` requires.

## 6. Application suites

| Suite | Command | Notes |
|---|---|---|
| Everything | `bash tests/run-all.sh` (`--quick` skips cargo and the oracle; names select suites) | Prints a summary table |
| Rules, three games and the SDK | `bash tests/run-rules.sh` (includes `games/checkers/tests`, `games/dominoes/tests`) | |
| Application, headless | `bash tests/integration.sh [match save cuts rooms chat lobby games packages security]` (`cuts`, added later and also a part of `save`: a dispatch cut inside a tick of the actors' or the board's clock, planted by `tests/app/cuts.ps` in a scratch copy; `rooms`, added later: the RoomInstance, its match, the room log and the characters across restarts, for the Den and the Terrace, with `tests/app/rooms_test.ps`) | Known limitations are printed as `KNOWN` and do not fail the run |
| Security | `bash tests/security/run.sh [budgets files manifests services prompt gaps snapshot outbound]` | `KNOWN` lines are open defects ([security.md](security.md) section 6) |
| Screenshots of the app | `bash tests/app/shots.sh` (into `gallery/app/`) | Look at them by hand |
| Performance | `bash tests/app/perf.sh`, `bash tests/app/perf.sh soak` | Results: `docs/performance.md` |
| Checkers pictures | `bash games/checkers/tests/gallery.sh` | Look at them by hand |

A change to `app.ps`, `sdk/kernel.ps` or `sdk/ui.ps` must run integration and security.
A change to a game package must run the rules suite. Findings: `docs/qa-report.md`.

## 7. Window checklist (for a person)

What the headless suites cannot show. Run it once on a named machine before a release
(#46), about 45 minutes with a match to 3. File an issue for each failure, with the item's
number and the end of the log (`gdhost.log` in the data directory below). It uses its own data directory, so your saved room stays as it is.
Begin every run of the list with a directory that does not exist yet (here: `run1`):

```sh
bash scripts/run.sh --data "$HOME/gamingden-check/run1"
```

Use the same command and directory each time an item says "start again". At the end, look
for errors in the log; a line printed here is a finding, even if nothing was visible:

```sh
grep -E '[^-]failed|handler-error|unfinished-dispatch|match-abandoned|Error:|panicked' "$HOME/gamingden-check/run1/gdhost.log"
```

| # | Do this | It passes when | Result |
|---|---|---|---|
| W1 | Start with the command above | The Den opens, and a character greets you within a few seconds | |
| W2 | Roll, then move by clicking a checker and a lit point | The line under the board says what to do at each step; only legal points light up; dice and checkers move smoothly | |
| W3 | Move by dragging; also drop one on a point that is not lit | The first lands; the second goes back and nothing changes | |
| W4 | Play one turn by keyboard: Space, Tab, arrows, Return, and U to undo | Each key does what the [play page](../site/play.html) says | |
| W5 | Offer the cube once, and answer one if it is offered | The stake and the buttons are right | |
| W6 | Type a question to the Professor while it is his turn | Your line and an answer appear; the game does not wait. On your own turn ask whose turn it is: the answer is right, and Tab and Space then play on the board without another click | |
| W7 | Listen while a character speaks | You hear the voice and the mouth moves with it | |
| W8 | Resize the window, make it full screen and go back, in the middle of a turn | The picture stays whole and clicks still land where you point | |
| W9 | In the middle of the match press Save & exit, then start again | Same position, cube, score and conversation; the greeting is for somebody known | |
| W10 | Close the window with its close button in the middle of a turn, then start again | As W9 | |
| W11 | Finish the match | The winner named under the board is right; Games starts another match | |
| W12 | Games: the Terrace, checkers, any opponent. Play some turns, exit, start again, finish | Capture chains work; the match is restored; the result is right | |
| W13 | Games: dominoes. Ask the Professor for a hint, play a hand, exit in the middle of it, start again | The Professor declines to name a move and tells nobody's tiles. You see only your own tiles, before and after the restart | |
| W14 | Exit. Put `GAMINGDEN_LLM=claude-cli` in front of the command and start again; ask a character about the position | A real answer in character; without one, an authored line after about 12 s, and the game goes on. This sends what you type and the state of the game to the model provider | |

Known and not to be filed again: characters use backgammon wording in other games (#42),
the lobby does not scroll (#67), a resized window looks soft because it is resampled, and
voice input was never run (#15).

| Run | Machine and system | Commit | By | Passed | Issues filed |
|---|---|---|---|---|---|
| none yet | | | | | |
