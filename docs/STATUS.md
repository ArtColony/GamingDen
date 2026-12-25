# Status: implemented, verified, planned

**Owner: the integration lead.** This is the one place that says what works. Other
documents describe the design and point here. Suites last rerun 2026-12-24 on `aa2aa96` by the integration lead, on macOS (Apple M4) and in CI on Linux, and those named with `320a1f5` in CI on that commit; a row changes only when the evidence column names a command that was
run (with date and commit) or a file that exists.

Status values: `not yet verified` · `partly` (say which part) · `verified` (evidence
given) · `not implemented` · `blocked` (say by what).

## Release state

| Item | Value |
|---|---|
| Version | 0.1.0, **development preview** (not a stable release; [ADR 0003](decisions/0003-temporary-development-pins.md)) |
| Contract version | 1 |
| Engine | `pscat` 0.8.0 (released crate) |
| Licence | Code MIT OR Apache-2.0, images and look and feel CC0-1.0, by path in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |
| Temporary pins | pscat libraries at `cea3fdc0`, psavatar packages at `47eead1` (`lib/VENDORED.md`) |
| Packages | Trusted local packages only ([security.md](security.md)) |
| Agora | No integration. Plan only. |
| GitHub repository, upstream issues, releases | Repository: github.com/ArtColony/GamingDen (public). Upstream issues filed 2026-12-22 (docs/audit/upstream-issues.md). Releases: none |

## Acceptance criteria (INIT section 14)

| Id | Criterion | Status | Evidence (command, date, commit) |
|---|---|---|---|
| AC1 | Headless rules tests cover edge cases, invariants, invalid actions, chance replay and match completion | verified | `bash tests/run-rules.sh` 20 of 20 files; `bash tests/oracle/run-diff.sh` 3436 positions, 0 mismatches (2026-12-24, `aa2aa96`) |
| AC2 | A human can play a complete backgammon match against a character with legal moves, animated dice and checkers, speech and meaningful reactions | partly | Whole matches run headless with a strategy in the human seat; a human turn by keyboard and mouse events is tested (`bash tests/integration.sh match`, 2026-12-24, `aa2aa96`). A whole match by a person at the window is not done (issue #46) |
| AC3 | A second game can be installed without changing Rust; new personas, rooms and social policies likewise | verified | Checkers and dominoes added with no change under `host/`; copied persona, room and policy load with the same binary (`bash tests/integration.sh match games packages`, 2026-12-24, `aa2aa96`) |
| AC4 | Save half way through a match, terminate the host, restart and restore exact game state, character identity and relevant memories | verified | State digest, character ids, transcript and memories restore exactly in a new process, and the match then goes on action for action like an uninterrupted run, for every strategy and level of the three games. The room, its seats and its event log persist as well, and the match comes back from the room when the snapshot is missing or damaged (`bash tests/integration.sh save rooms`, 2026-12-24, `aa2aa96`) |
| AC5 | Multiple avatars animate and react independently; speech and inference failures do not block gameplay; bounded conversation prevents runaway inference | partly | Inference or speech denied does not block play; inference stays within the policy budget over 20 000 idle ticks (`bash tests/integration.sh chat`, 2026-12-24, `aa2aa96`). Independent animation is seen in screenshots, not asserted |
| AC6 | A four-seat game demonstrates multiplayer abstractions and hidden-information isolation | partly | Four-seat dominoes runs in the app with events filtered per viewer (`bash tests/integration.sh match games`; `games/dominoes/tests/test-hidden.ps`, 2026-12-24, `aa2aa96`). No character names a hidden tile, aloud or in the prompt of a model, also when asked for a hint: an opponent, a partner and an onlooker were asked (`bash tests/integration.sh chat`, 2026-12-24, `320a1f5`; #107). In-memory isolation between packages is by convention |
| AC7 | Local and remote adapters obey the same contracts; remote tests cover reconnect, duplicate commands, authorisation and visibility when implemented | not implemented | No remote adapter exists. Design only: `docs/architecture/AGORA-MIGRATION.md` |
| AC8 | Security tests enforce capabilities and quotas, or distribution is explicitly restricted to trusted packages until those tests pass | partly | Met only in the restricted form: distribution is limited to trusted local packages (`security.md`). `bash tests/security/run.sh`: 85 passed, 5 known gaps (2026-12-24, `aa2aa96`) |
| AC9 | Released builds use pinned released PSCat/psanim/psavatar versions, reproducible instructions and documented upstream changes | blocked | By pscat #1845 and psavatar #13: the canvas libraries and character packages are vendored development pins (ADR 0003). No release has been cut |
| AC10 | Human HTML and agent docs accurately reflect the working system; the gallery includes actual rendered results | partly | Site built from this file and real captures (`bash scripts/build-site.sh`, link check passes, 2026-12-24). One of nine pages reviewed by the integration lead |

## Flagship journey (INIT section 14)

| Id | Step | Status | Evidence |
|---|---|---|---|
| J1 | Jerome enters a favourite room | verified | `bash tests/integration.sh lobby rooms` (Den and Terrace) |
| J2 | The Professor greets him | verified | First-visit and known-player greetings: `bash tests/integration.sh save` |
| J3 | The Professor remembers a previous match | verified | A match-result memory is written and the next greeting is about it: `bash tests/integration.sh match`, `tests/social/greet_test.ps` |
| J4 | Jerome selects backgammon | verified | `bash tests/integration.sh lobby` |
| J5 | Sophia joins as spectator | partly | Sophia is seated as a spectator from the start; she does not arrive |
| J6 | Dice and pieces animate | partly | Seen in screenshots, films and a 14 second window run; not asserted by a test |
| J7 | Characters converse naturally | partly | Typed conversation with the fake adapter is tested. A real model in the app is not verified (issue #46) |
| J8 | Jerome saves and exits | verified | `bash tests/integration.sh save` |
| J9 | Next day the room, board and relationships restore | verified | `bash tests/integration.sh save rooms`: board, transcript, characters, memories, the room and its log |
| J10 | Later a remote human joins and the group continues | not implemented | Design only |

## Test suites

Commands are in [testing.md](testing.md).

| Suite | Status | Last run (date, commit, result) |
|---|---|---|
| Rules (`tests/run-rules.sh`) | verified | 2026-12-24, `f397d60`, PASS, 20 of 20 files |
| Rules oracle differential (`tests/oracle/run-diff.sh`) | verified | 2026-12-24, `aa2aa96`, PASS, 0 mismatches |
| Host (`cd host && cargo test`) | verified | 2026-12-24, `aa2aa96`, PASS, 41 unit and 15 end-to-end |
| Social, with the room library (`tests/social/run.sh`) | verified | 2026-12-24, `aa2aa96`, PASS |
| Actor (`tests/actor/run.sh`) | verified | 2026-12-24, `aa2aa96`, PASS |
| Personas (`tests/personas/check.ps`) | verified | 2026-12-24, `aa2aa96`, PASS, 6 checks |
| Kernel and UI (`bash tests/run-all.sh kernel ui`) | verified | 2026-12-24, `aa2aa96`, PASS |
| Contracts (`python3 tests/contracts.py`) | verified | 2026-12-24, `aa2aa96`, PASS, 9 comparisons |
| Application (`tests/integration.sh`: match, save, cuts, rooms, chat, lobby, games, packages) | verified | 2026-12-24, `320a1f5`: PASS, 167 passed, 0 failed, 2 known limitations (`bash tests/run-all.sh integration` in CI; the same groups pass on macOS in parallel parts, `games` together with `match`, #100) |
| Security (malicious package, exhaustion, out-of-root read) | verified | `bash tests/security/run.sh`, 2026-12-24, `320a1f5`: 85 passed, 0 failed, 5 known gaps |
| Second storage and memory adapter (one JSON file, for tests only) | verified | It and SQLite pass the same ten assertions (`cd host && cargo test adapter_contract`, part of the host row) |

## Service adapters

| Service | Adapter | Status | Evidence |
|---|---|---|---|
| storage | SQLite | verified | host tests; `tests/integration.sh save` |
| memory | SQLite + FTS | verified | host tests; `tests/integration.sh chat` |
| inference | fake | verified | `tests/integration.sh chat` |
| inference | local endpoint | partly | OpenAI-compatible and Anthropic adapters pass host tests against a local stub server; no real model run in the app |
| speech | fake | verified | `tests/integration.sh chat` |
| speech | flite / say | partly | flite ran in a 14 second window run by the integration lead; no test |
| speech | listen (push-to-talk) | not yet verified | Never run |
| audio | play | partly | Used by the window run; no test |
| catalog | manifest scanner | verified | host tests; `tests/security/run.sh manifests` |
| clock | wall | verified | host tests |
| all | PostScript stand-ins under plain `pscat` (`sdk/base.ps`) | verified | `tests/sdk/kernel_test.ps` |

## Measurements owed

| Measurement | Status |
|---|---|
| Language breakdown (PostScript / Rust / other), INIT section 2 | verified: implementation 69% PostScript, 29% Rust, 2% other; with tests 71 / 18 / 11 (2026-12-24); game packages 99% PostScript (`bash scripts/build-site.sh`). Above INIT's Rust direction: issue #47 |
| Frame time, latency, CPU, memory for 1 to 4 avatars on named hardware, INIT section 7 | verified: `docs/performance.md` (Apple M4): a bot match costs 5.2 ms a tick with 2 avatars and 6.8 ms with 4 at scale 1, 14.7 and 18.5 ms at scale 2, against a 33.3 ms frame |
