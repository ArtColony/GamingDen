# Status: implemented, verified, planned

**Owner: the integration lead.** This is the one place that says what works. Other
documents describe the design and point here. Pre-filled 2026-12-22 with every row
`not yet verified`; a row changes only when the evidence column names a command that was
run (with date and commit) or a file that exists.

Status values: `not yet verified` · `partly` (say which part) · `verified` (evidence
given) · `not implemented` · `blocked` (say by what).

## Release state

| Item | Value |
|---|---|
| Version | 0.1.0, **development preview** (not a stable release; [ADR 0003](decisions/0003-temporary-development-pins.md)) |
| Contract version | 1 |
| Engine | `pscat` 0.8.0 (released crate) |
| Temporary pins | pscat libraries at `cea3fdc0`, psavatar packages at `47eead1` (`lib/VENDORED.md`) |
| Packages | Trusted local packages only ([security.md](security.md)) |
| Agora | No integration. Plan only. |
| GitHub repository, upstream issues, releases | Repository: github.com/ArtColony/GamingDen (public). Upstream issues filed 2026-12-22 (docs/audit/upstream-issues.md). Releases: none |

## Acceptance criteria (INIT section 14)

| Id | Criterion | Status | Evidence (command, date, commit) |
|---|---|---|---|
| AC1 | Headless rules tests cover edge cases, invariants, invalid actions, chance replay and match completion | not yet verified | `bash tests/run-rules.sh`; `bash tests/oracle/run-diff.sh` |
| AC2 | A human can play a complete backgammon match against a character with legal moves, animated dice and checkers, speech and meaningful reactions | not yet verified | manual run of `bash scripts/run.sh`; `gdhost script` end-to-end script |
| AC3 | A second game can be installed without changing Rust; new personas, rooms and social policies likewise | not yet verified | |
| AC4 | Save half way through a match, terminate the host, restart and restore exact game state, character identity and relevant memories | not yet verified | |
| AC5 | Multiple avatars animate and react independently; speech and inference failures do not block gameplay; bounded conversation prevents runaway inference | not yet verified | `bash tests/actor/run.sh`; `bash tests/social/run.sh` |
| AC6 | A four-seat game demonstrates multiplayer abstractions and hidden-information isolation | not yet verified | |
| AC7 | Local and remote adapters obey the same contracts; remote tests cover reconnect, duplicate commands, authorisation and visibility when implemented | not yet verified | |
| AC8 | Security tests enforce capabilities and quotas, or distribution is explicitly restricted to trusted packages until those tests pass | not yet verified | Restriction is documented ([security.md](security.md), runtime §9); tests: `cd host && cargo test` |
| AC9 | Released builds use pinned released PSCat/psanim/psavatar versions, reproducible instructions and documented upstream changes | not yet verified | Known not met while ADR 0003 pins exist |
| AC10 | Human HTML and agent docs accurately reflect the working system; the gallery includes actual rendered results | not yet verified | |

## Flagship journey (INIT section 14)

| Id | Step | Status | Evidence |
|---|---|---|---|
| J1 | Jerome enters a favourite room | not yet verified | |
| J2 | The Professor greets him | not yet verified | |
| J3 | The Professor remembers a previous match | not yet verified | |
| J4 | Jerome selects backgammon | not yet verified | |
| J5 | Sophia joins as spectator | not yet verified | |
| J6 | Dice and pieces animate | not yet verified | |
| J7 | Characters converse naturally | not yet verified | |
| J8 | Jerome saves and exits | not yet verified | |
| J9 | Next day the room, board and relationships restore | not yet verified | |
| J10 | Later a remote human joins and the group continues | not yet verified | |

## Test suites

Commands are in [testing.md](testing.md).

| Suite | Status | Last run (date, commit, result) |
|---|---|---|
| Rules (`tests/run-rules.sh`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification (8 of 8 files, while other workstreams were still editing; one earlier run the same hour failed in a file that was being written) |
| Rules oracle differential (`tests/oracle/run-diff.sh`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification (0 mismatches) |
| Host (`cd host && cargo test`) | not yet verified | Not run by the docs agent |
| Social (`tests/social/run.sh`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification (7 files) |
| Actor (`tests/actor/run.sh`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification (6 files) |
| Personas (`tests/personas/check.ps`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification (6 personas) |
| Kernel and UI (`tests/sdk/kernel_test.ps`) | not yet verified | 2026-12-22, working tree (uncommitted), PASS; run by the docs agent, not an integration verification |
| Security (malicious package, exhaustion, out-of-root read) | not yet verified | |
| Second storage/memory adapter | not yet verified | |

## Service adapters

| Service | Adapter | Status | Evidence |
|---|---|---|---|
| storage | SQLite | not yet verified | |
| memory | SQLite + FTS | not yet verified | |
| inference | fake | not yet verified | |
| inference | local endpoint | not yet verified | |
| speech | fake | not yet verified | |
| speech | flite / say | not yet verified | |
| speech | listen (push-to-talk) | not yet verified | |
| audio | play | not yet verified | |
| catalog | manifest scanner | not yet verified | |
| clock | wall | not yet verified | |
| all | PostScript stand-ins under plain `pscat` (`sdk/base.ps`) | not yet verified | `tests/sdk/kernel_test.ps` |

## Measurements owed

| Measurement | Status |
|---|---|
| Language breakdown (PostScript / Rust / other), INIT section 2 | not yet verified |
| Frame time, latency, CPU, memory for 1 to 4 avatars on named hardware, INIT section 7 | not yet verified |
