# Work ledger

INIT.md section 11 asks for GitHub issues as the authoritative work ledger. The
repository PSCatLabs/GamingDen has **not been created** (it waits for the owner), so the
ledger is this file. Each entry is written so it can be filed verbatim as a GitHub issue;
when the repository exists, file them in order, record the issue number beside each id
here, and from then on GitHub is authoritative (GD-24).

Status values: `open`, `in progress`, `done` (evidence in [../STATUS.md](../STATUS.md)),
`blocked` (say by what). Statuses below were set on 2026-12-22 from the workstreams
running that day; the integration lead maintains them.

Owner roles: architect, host, game, presentation, avatar, social, docs, qa, owner (the
human owner of PSCatLabs).

## Index

| Id | Title | Milestone | Status |
|---|---|---|---|
| GD-1 | Upstream audit and compatibility matrix | M0 | open (matrix written; issues not filed) |
| GD-2 | Contract drift check for runtime, pkboardgame and social contracts | M0 | open |
| GD-3 | Game SDK: `sdk/pkboardgame.ps`, headless harness, fixtures | M1 | in progress |
| GD-4 | Backgammon: complete rules, strategies, deterministic replay | M1 | in progress |
| GD-5 | Independent rules oracle and differential test | M1 | in progress |
| GD-6 | Native host `gdhost`: lifecycle, layers, budgets, storage, services, headless modes | M2 | in progress |
| GD-7 | Backgammon board presentation, animation and themes | M2 | in progress |
| GD-8 | Rooms: room packages, RoomInstance, restore | M2, M3 | in progress |
| GD-9 | Characters and personas: three sample personas over avatar packages | M2, M3 | in progress |
| GD-10 | Actor runtime in PostScript (`sdk/actor.ps`) | M2 | in progress |
| GD-11 | Director and memory (`sdk/director.ps`, `sdk/memory.ps`) | M3 | in progress |
| GD-12 | Agent-facing documentation | M0 | in progress |
| GD-13 | Application shell `app.ps` and integration of the vertical slice | M2 | open |
| GD-14 | Human-facing HTML site | M0 | open |
| GD-15 | Live voice: speech synthesis with visemes, push-to-talk | M3 | open |
| GD-16 | Security tests: malicious package, resource exhaustion, out-of-root read | M5 | open |
| GD-17 | Performance baseline, one to four avatars | M4 | open |
| GD-18 | Gallery films through psanim 0.3.0 | M2 onward | open |
| GD-19 | Checkers as a second game with no Rust change | M4 | open |
| GD-20 | Four-seat dominoes with hidden information | M4 | open |
| GD-21 | Second storage and memory adapter and the shared adapter test | M2 | open |
| GD-22 | Package install flow into the user package directory | M5 | open |
| GD-23 | Remove temporary pins | before stable | open (blocked on upstream releases) |
| GD-24 | Owner actions: create the repository, file upstream issues, move this ledger | M0 | open (owner) |
| GD-25 | Room authority out of process; remote intents | M6 | open |
| GD-26 | Remote tests: reconnect, duplicates, authorisation, visibility | M6 | open |
| GD-27 | Invitations and asynchronous participation | M6 | open |
| GD-28 | Broadcast / OBS output | later | open |
| GD-29 | Per-package isolation | M5 | open |
| GD-30 | Memory inspection, correction, export, deletion; privacy document | M3 | open |
| GD-31 | Release 0.1.0 development preview | after M2 | open |
| GD-32 | CI and SDLC adoption (sdlcify, work-issue) | M0 | open |
| GD-33 | Architecture drift check | each milestone | open |
| GD-40 | Manifest digest and optional signer | M5 | open |
| GD-41 | Keep the pre-upgrade snapshot for rollback | M5 | open |
| GD-42 | Storage and memory import/export commands | M5 | open |
| GD-43 | Remote-safe Match: session-derived actor, `/conflict`, key retention | M6 | open |
| GD-44 | Asynchronous strategy path (`compute` service) | when profiled | open |
| GD-45 | Semantic inspection labels for a view | M7 | open |
| GD-46 | Agora service adapters and migration tests | M7 | open (blocked: no Agora services) |

## Entries

### GD-1 Upstream audit and compatibility matrix
- **What:** Determine released, main-only, in-flight and absent capabilities of pscat, psanim, psavatar and Agora with executable probes; record tags and commits; draft upstream issues.
- **Acceptance:** `docs/audit/compatibility.md` has a pins table, a capability matrix with evidence per row, and probe commands; `docs/audit/upstream-issues.md` has drafts that reference existing upstream issues; probe B and the "film" row re-probed.
- **Depends on:** none. **Owner role:** architect. **Repos:** GamingDen (read-only: pscat, psanim, psavatar, Agora).
- **Test plan:** rerun the probe commands in the matrix against the pinned commits.
- **Status:** open. The matrix and drafts exist; remaining: filing (GD-24) and the re-probe noted in the matrix.

### GD-2 Contract drift check
- **What:** A check that the contracts and the code agree: the operator list in runtime §5 against `sdk/base.ps` stand-ins and the host's registrations; the service/op table against the host; manifest fields against `host/src/manifest.rs`.
- **Acceptance:** one command fails when an operator, service op or manifest field exists in code but not in the contract, or the reverse. Known discrepancies at the time of writing are fixed or recorded: `gd-load-package` is in `sdk/base.ps` while runtime §7 says `sdk/kernel.ps`; the host has a test-only `debug` service, a `speech stop-listen` op, a `bench` command, options (`--deny`, `--grant`, `--fresh`, `--seed`, `--scale`, `--probe`, `--paint`) and `memory edit` that runtime §5 and §10 do not list; `sdk/characters.ps` exists and `sdk/room.ps` does not, the reverse of the social contract's library list; `lib/VENDORED.md` says `functional.ps` and `aspect.ps` are not in v0.8.0, but they are.
- **Depends on:** GD-6. **Owner role:** architect. **Repos:** GamingDen.
- **Test plan:** the check itself, run in CI (GD-32).
- **Status:** open.

### GD-3 Game SDK
- **What:** `sdk/pkboardgame.ps`: class `Match`, deep equality and clone helpers, PRNG, registration of definitions, strategies and presentations; a headless harness.
- **Acceptance:** every message of pkboardgame §2 to §4 has a test; `/submit` covers `/not-seated /not-your-turn /illegal /stale /terminal`, duplicate `/key`; `/snapshot`, `/restore`, `/replay` round-trip; runs under `.tools/bin/pscat --headless`.
- **Depends on:** contracts v1. **Owner role:** game. **Repos:** GamingDen.
- **Test plan:** `bash tests/run-rules.sh`.
- **Status:** in progress.

### GD-4 Backgammon rules, strategies, replay
- **What:** `games/backgammon/`: GameDefinition per pkboardgame §6, at least two strategies, a seeded match that plays to completion.
- **Acceptance:** opening roll; maximum dice use and higher-die rule; doubles; hits; bar entry; bearing off; blocked points; cube with Crawford; gammon and backgammon scoring; match completion; invariants (15 checkers a side, pip arithmetic); invalid actions refused; replay of a recorded log equals the snapshot.
- **Depends on:** GD-3. **Owner role:** game. **Repos:** GamingDen.
- **Test plan:** `bash tests/run-rules.sh`; `bash tests/oracle/run-diff.sh`.
- **Status:** in progress.

### GD-5 Rules oracle and differential test
- **What:** An independent implementation written blind from the rules (`tests/oracle/oracle.py`), a generated corpus, and a comparison against the PostScript rules through `games/backgammon/tests/dump.ps`.
- **Acceptance:** `bash tests/oracle/run-diff.sh` reports the number of positions compared and zero mismatches; scoring fixtures (`tests/oracle/scoring.json`) checked by the PostScript scorer.
- **Depends on:** GD-4 (for `dump.ps`). **Owner role:** qa. **Repos:** GamingDen.
- **Test plan:** the command above; `python3 tests/oracle/gen_positions.py` self-checks.
- **Status:** in progress.

### GD-6 Native host `gdhost`
- **What:** `host/`: persistent interpreter, the five operators, event loop, layers and damage, budgets, read roots, manifest scanner, SQLite storage and memory, service workers with fake adapters, `run`, `shot`, `script`, `catalog`, `memory` commands (runtime §2 to §10).
- **Acceptance:** `cd host && cargo test` passes and covers: lifecycle round trip (init, dispatch, paint, save, restart with snapshot); budget cut-off on a runaway dispatch; out-of-root read refused; ungranted service refused; 33rd in-flight request refused; cancel and timeout events; plain-data encode/decode incl. names; manifest validation (bad id, `..` in entry, symlink out); `script` mode is deterministic.
- **Depends on:** contracts v1. **Owner role:** host. **Repos:** GamingDen.
- **Test plan:** `cd host && cargo test`; `gdhost script` fixtures under `tests/host/`.
- **Status:** in progress.

### GD-7 Board presentation, animation, themes
- **What:** `games/backgammon` presentation per pkboardgame §5: board, checkers, dice, cube, highlights, drag and click input, tweens for moves, hits and dice; two themes.
- **Acceptance:** `/sync` reproduces any observation without animation; `/on-event` animates each event of pkboardgame §6; only legal destinations accept a drop; keyboard path for every action; spectator view draws from the spectator observation; renders at 1280 x 800 without clipping; `/detach` cancels its timelines.
- **Depends on:** GD-4. **Owner role:** presentation. **Repos:** GamingDen.
- **Test plan:** headless render of fixed observations compared by eye and kept in `gallery/`; an event-script test that drags a checker and checks the submitted action.
- **Status:** in progress.

### GD-8 Rooms
- **What:** `sdk/room.ps`, a flagship room package under `rooms/`, RoomInstance persistence, seating, room log, restore (social §6).
- **Acceptance:** entering a room creates or loads its RoomInstance; residents are instantiated once and reused; `/active-match` survives restart; RoomEvents appended with increasing `/seq`; a second room theme.
- **Depends on:** contracts v1; GD-6 for persistence. **Owner role:** presentation, social. **Repos:** GamingDen.
- **Test plan:** `bash tests/social/run.sh`; a `gdhost script` save and restore fixture.
- **Status:** in progress.

### GD-9 Characters and personas
- **What:** Three original personas under `personas/` over avatar packages in `cast/`, each with manifest, PersonaDefinition, authored lines for every situation of social §1, performances and a play style.
- **Acceptance:** `.tools/bin/pscat --read-root . --headless tests/personas/check.ps` validates every persona against social §1 (required keys, line arrays non-empty, expressions and gestures from the allowed sets, avatar package present); character sheets in `gallery/characters/`.
- **Depends on:** GD-10 for live use. **Owner role:** avatar. **Repos:** GamingDen (psavatar read-only).
- **Test plan:** the command above; `bash scripts/gallery-characters.sh`.
- **Status:** in progress.

### GD-10 Actor runtime in PostScript
- **What:** `sdk/actor.ps`: class `Actor` per social §3; port of psavatar's pose evaluator; ADR 0004.
- **Acceptance:** several actors with independent state in one interpreter; `/tick` is deterministic for a seed; `/stop` cancels speech and cues; damage only above the pose threshold; differences from psavatar's evaluator listed in ADR 0004.
- **Depends on:** contracts v1. **Owner role:** avatar. **Repos:** GamingDen.
- **Test plan:** `bash tests/actor/run.sh`.
- **Status:** in progress.

### GD-11 Director and memory
- **What:** `sdk/director.ps` and `sdk/memory.ps` per social §4 and §5; a default policy package.
- **Acceptance:** every budget of social §4 has a test (floor, cooldown, agent chain, inference per minute, in flight, reply timeout, human priority); with all services `/unavailable` the director still produces authored reactions; prompts quote recalled notes as data; tool calls are executed by the director against the character's observation only; memory records match the schema.
- **Depends on:** GD-9, GD-10. **Owner role:** social. **Repos:** GamingDen.
- **Test plan:** `bash tests/social/run.sh`.
- **Status:** in progress.

### GD-12 Agent-facing documentation
- **What:** The documents indexed in `docs/README.md`, root `AGENTS.md`, `CLAUDE.md`, `README.md`.
- **Acceptance:** every command in the docs runs from the repository root or is marked "expected, verify"; implemented, designed and future are distinguished; `docs/STATUS.md` is the only place that claims something works.
- **Depends on:** none. **Owner role:** docs. **Repos:** GamingDen.
- **Test plan:** link check; run each command in `docs/testing.md`.
- **Status:** in progress.

### GD-13 Application shell and integration
- **What:** `app.ps` and `manifest.toml` at the root: lifecycle procedures, lobby and catalog navigation, entering a room, starting a match, conversation panel, save and resume, error states; `scripts/setup.sh` and `scripts/run.sh`.
- **Acceptance:** AC2 and AC4 for the game state; the shell runs under `gdhost run`, `gdhost script` and plain `pscat` (stand-ins); no game- or persona-specific code in the shell.
- **Depends on:** GD-3, 4, 6, 7, 8, 9, 10, 11. **Owner role:** architect. **Repos:** GamingDen.
- **Test plan:** an end-to-end `gdhost script` that plays a short match, saves, restarts and compares state; manual play.
- **Status:** open.

### GD-14 Human-facing HTML site
- **What:** `site/`: a static, navigable site (vision, journeys, architecture, PostScript-first rationale, package authoring, memory, multiplayer, status, roadmap, Agora migration) with actual screenshots labelled as such.
- **Acceptance:** previews locally with one command; responsive; each status statement agrees with `docs/STATUS.md`; conceptual pictures are labelled conceptual.
- **Depends on:** GD-12; screenshots need GD-13. **Owner role:** docs. **Repos:** GamingDen.
- **Test plan:** local preview; link check; compare status tables with `docs/STATUS.md`.
- **Status:** open.

### GD-15 Live voice
- **What:** `speech` adapters for Flite (phoneme durations to visemes) and macOS `say`; `listen` with a local recogniser; `audio play`.
- **Acceptance:** `speak` returns `/started /duration /visemes /envelope` then `/done`; `stop` silences within one tick; with no synthesiser installed the service answers `/unavailable` and the game is unaffected; push-to-talk returns text.
- **Depends on:** GD-6. **Owner role:** host. **Repos:** GamingDen (psavatar tools reused, read-only).
- **Test plan:** host tests with the fake adapter; a manual device check recorded in STATUS.md with hardware named.
- **Status:** open.

### GD-16 Security tests
- **What:** The test list of `docs/security.md` section 6.
- **Acceptance:** each listed test exists and passes, or the trusted-only restriction remains and STATUS.md says which tests are missing.
- **Depends on:** GD-6. **Owner role:** qa. **Repos:** GamingDen.
- **Test plan:** `cd host && cargo test`; fixture packages under `tests/security/`.
- **Status:** open.

### GD-17 Performance baseline
- **What:** Measure frame time per layer, dispatch time per tick, input-to-photon latency, CPU and memory with one, two, three and four actors on named hardware; then set budgets.
- **Acceptance:** a table in `docs/` with hardware, commit, method and numbers; budgets derived from it; the assumptions 1 and 2 in `docs/decisions/README.md` confirmed or reopened.
- **Depends on:** GD-13. **Owner role:** qa. **Repos:** GamingDen.
- **Test plan:** a `gdhost script` scenario with timing output.
- **Status:** open.

### GD-18 Gallery films
- **What:** Short psanim 0.3.0 films of dice, movement, several actors and room transitions from the same PostScript.
- **Acceptance:** films render with the released `psanim` CLI from files in this repository; `psanim check` passes; the compatibility matrix row "playing a canvas/timeline program as a film" is re-probed.
- **Depends on:** GD-7, GD-10. **Owner role:** presentation. **Repos:** GamingDen.
- **Test plan:** render commands recorded beside the films.
- **Status:** open.

### GD-19 Checkers
- **What:** `games/checkers/` as a second game.
- **Acceptance:** installed and played with zero changes under `host/` and zero changes to `sdk/pkboardgame.ps` (or each needed change recorded as a contract finding); rules tests incl. forced captures and kings.
- **Depends on:** M2. **Owner role:** game. **Repos:** GamingDen.
- **Test plan:** headless rules tests; `git diff --stat host/` empty for the change.
- **Status:** open.

### GD-20 Four-seat dominoes
- **What:** `games/dominoes/`: four seats, teams optional, hidden hands, a boneyard as chance.
- **Acceptance:** `/observe` for a seat never contains another seat's hand (a test compares every observation with the state); spectator view hides all hands; four participants seated, mixed human and character.
- **Depends on:** M2. **Owner role:** game. **Repos:** GamingDen.
- **Test plan:** headless tests of observation isolation over random play.
- **Status:** open.

### GD-21 Second storage and memory adapter
- **What:** A second implementation of `storage` and `memory` (in-memory or JSON files) and one shared test run against both.
- **Acceptance:** the ten assertions of `docs/architecture/AGORA-MIGRATION.md` section 5 pass for both adapters.
- **Depends on:** GD-6. **Owner role:** host. **Repos:** GamingDen.
- **Test plan:** `cd host && cargo test`.
- **Status:** open.

### GD-22 Package install flow
- **What:** Install a package into `~/Library/Application Support/GamingDen/packages/<kind>s/`, rescan, show it in the catalog, show its requested services before first load.
- **Acceptance:** AC3: a game, a persona, a room and a policy each installed with no rebuild; an invalid manifest is reported and skipped.
- **Depends on:** GD-13. **Owner role:** host, architect. **Repos:** GamingDen.
- **Test plan:** `gdhost catalog` before and after; a script that loads the installed game.
- **Status:** open.

### GD-23 Remove temporary pins
- **What:** Replace vendored `lib/` PSCat libraries with those embedded in a pscat release; replace `cast/` and psavatar's `lib/` files with a released, versioned export.
- **Acceptance:** `lib/VENDORED.md` has no row; `requires.pscat` names the release; all tests pass; the compatibility matrix updated.
- **Depends on:** upstream releases (drafts P-1 and V-1 in `docs/audit/upstream-issues.md`). **Owner role:** architect. **Repos:** GamingDen; pscat, psavatar through their own SDLC.
- **Test plan:** full test list of `docs/testing.md` after the switch.
- **Status:** open, blocked on upstream.

### GD-24 Owner actions
- **What:** Create PSCatLabs/GamingDen; file the drafted upstream issues (`docs/audit/upstream-issues.md`) and Agora issues (`docs/architecture/AGORA-REQUIREMENTS.md` section 7); file this ledger as issues.
- **Acceptance:** each draft has an issue number recorded beside it or a note that the owner declined it; this file's index has issue numbers.
- **Depends on:** the owner. **Owner role:** owner. **Repos:** GamingDen, pscat, psanim, psavatar, Agora.
- **Test plan:** none.
- **Status:** open.

### GD-25 Room authority out of process
- **What:** Run `Match` and the room log in an authority process; clients send intents and receive results, observations and events over a local socket first.
- **Acceptance:** the in-process and out-of-process authority give identical logs for the same command script; a client never receives the state, only observations.
- **Depends on:** GD-43. **Owner role:** host, game. **Repos:** GamingDen.
- **Test plan:** GD-26.
- **Status:** open.

### GD-26 Remote tests
- **What:** Reconnect with a lost event, duplicate command, stale command, command from an unauthorised identity, visibility of hidden information.
- **Acceptance:** AC7.
- **Depends on:** GD-25. **Owner role:** qa. **Repos:** GamingDen.
- **Test plan:** scripted two-client runs with fault injection.
- **Status:** open.

### GD-27 Invitations and asynchronous participation
- **What:** Invite a participant to a room; take a turn while the other is away.
- **Acceptance:** an invitation carries a reference, not a grant; a turn taken offline by one party is delivered once.
- **Depends on:** GD-25. **Owner role:** social. **Repos:** GamingDen.
- **Test plan:** to be written with the design.
- **Status:** open.

### GD-28 Broadcast / OBS output
- **What:** A spectator view suitable for capture ("Backgammon with the Machine").
- **Acceptance:** a second window or frame stream showing the spectator observation only.
- **Depends on:** M4. **Owner role:** presentation. **Repos:** GamingDen.
- **Test plan:** to be written.
- **Status:** open.

### GD-29 Per-package isolation
- **What:** Choose and prototype isolation between packages: one interpreter per package with a message bridge, or capability-scoped dictionaries if the engine enforces access flags.
- **Acceptance:** a hostile game package cannot read a persona's data or issue a service request it was not granted; cost measured (start time, memory, latency).
- **Depends on:** GD-16; upstream pscat #1790, #1791, #1813 phase 4. **Owner role:** architect, host. **Repos:** GamingDen, possibly pscat.
- **Test plan:** the malicious-package tests of `docs/security.md` with the restriction lifted.
- **Status:** open.

### GD-30 Memory inspection and privacy
- **What:** `gdhost memory list|export|forget|edit`; a memory and privacy document for users.
- **Acceptance:** every record a character can recall is listable, editable, exportable and deletable by the user; deletion is reflected in the next recall.
- **Depends on:** GD-6, GD-11. **Owner role:** host, docs. **Repos:** GamingDen.
- **Test plan:** host tests; a scripted remember, edit, recall, forget sequence.
- **Status:** open.

### GD-31 Release 0.1.0 development preview
- **What:** Tag and notes for the preview.
- **Acceptance:** STATUS.md filled with evidence; language breakdown measured; release notes state: development preview, trusted local packages only, temporary pins; reproducible setup from a clean checkout.
- **Depends on:** M2; GD-24 (repository). **Owner role:** architect, owner. **Repos:** GamingDen.
- **Test plan:** clean-checkout run of `bash scripts/setup.sh` and every command of `docs/testing.md`.
- **Status:** open.

### GD-32 CI and SDLC adoption
- **What:** Adopt the PSCat/psanim lifecycle (issue, branch, PR, independent review, merge) with `sdlcify` and `work-issue`; CI running the test list.
- **Acceptance:** `SDLC.md` generated; a required check that runs `docs/testing.md`'s commands.
- **Depends on:** GD-24. **Owner role:** architect. **Repos:** GamingDen.
- **Test plan:** a trial PR.
- **Status:** open.

### GD-33 Architecture drift check
- **What:** At each milestone compare code with ADRs, contracts and the departure log.
- **Acceptance:** a dated note listing drift found and its resolution; the native operator list still has five entries or an ADR explains the sixth.
- **Depends on:** none. **Owner role:** architect. **Repos:** GamingDen.
- **Test plan:** GD-2's check plus review.
- **Status:** open.

### GD-40 Manifest digest and optional signer
- **What:** Compute a content digest per package; optional signer field; verify on load.
- **Acceptance:** a changed file changes the digest; a package whose digest does not match its recorded install is refused.
- **Depends on:** GD-22. **Owner role:** host. **Repos:** GamingDen.
- **Test plan:** host tests with a tampered fixture.
- **Status:** open.

### GD-41 Pre-upgrade snapshot for rollback
- **What:** Keep the snapshot taken before a package upgrade so that the previous package version can be restored with its state.
- **Acceptance:** upgrade, migrate, roll back: the old package loads the old snapshot.
- **Depends on:** GD-22. **Owner role:** host. **Repos:** GamingDen.
- **Test plan:** scripted upgrade and rollback of a fixture game with a schema change.
- **Status:** open.

### GD-42 Storage and memory import/export
- **What:** `gdhost` commands to export all storage namespaces, logs and memories as JSON and import them idempotently.
- **Acceptance:** export, wipe, import gives identical data; importing twice changes nothing.
- **Depends on:** GD-6. **Owner role:** host. **Repos:** GamingDen.
- **Test plan:** round-trip test.
- **Status:** open.

### GD-43 Remote-safe Match
- **What:** Close the gaps between the local Match and a remote authority: actor derived from the session rather than `/by`; a decision on a reused `/key` with a different action (v1 returns the first result; the Commons draft says conflict); key retention limits; enforcement of RoomInstance `/permissions`.
- **Acceptance:** a contract change (pkboardgame v1.1 or v2) with tests; local play unchanged.
- **Depends on:** architect decision (open questions in `docs/architecture/AGORA-REQUIREMENTS.md` section 3). **Owner role:** architect, game. **Repos:** GamingDen.
- **Test plan:** `bash tests/run-rules.sh` extended.
- **Status:** open.

### GD-44 Asynchronous strategy path
- **What:** A `compute` service and a strategy wrapper that answers later, for strategies too slow for a dispatch.
- **Acceptance:** only if a profile shows a strategy exceeding its budget; the PostScript strategy remains the fallback.
- **Depends on:** GD-17. **Owner role:** host, game. **Repos:** GamingDen.
- **Test plan:** to be written.
- **Status:** open.

### GD-45 Semantic inspection labels
- **What:** A plain-data description of the current view (labels, available actions) for an agent client.
- **Acceptance:** a `describe` result that lists the room, the match description for the spectator, and available commands.
- **Depends on:** GD-13. **Owner role:** architect. **Repos:** GamingDen.
- **Test plan:** to be written.
- **Status:** open.

### GD-46 Agora service adapters and migration tests
- **What:** Host adapters that speak the Commons provider contract for inference (Oracle), storage (Vault) and catalog (Registry); the per-boundary compatibility tests of `docs/architecture/AGORA-MIGRATION.md`.
- **Acceptance:** each adapter passes the same test as its local counterpart; no claim of integration before that.
- **Depends on:** the Agora services existing; GD-21, GD-42. **Owner role:** host. **Repos:** GamingDen, Agora.
- **Test plan:** `docs/architecture/AGORA-MIGRATION.md` section 4.
- **Status:** open, blocked.
