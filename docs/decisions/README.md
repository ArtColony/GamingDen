# Architecture decision records

One file per decision: Context, Decision, Consequences, Evidence, with a Status line. A
decision is changed by a new ADR that supersedes the old one, not by editing history.

## Index

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-postscript-first-split.md) | Application, games, personas, rooms, director, UI, animation and actor pose evaluation are PostScript; the Rust host supplies mechanisms and five native operators | accepted |
| [0002](0002-live-host-embeds-pscat.md) | The live host embeds the released `pscat` 0.8.0 crate (persistent `Interp`); psanim 0.3.0 is the film and replay host | accepted |
| [0003](0003-temporary-development-pins.md) | PSCat's live libraries vendored at `cea3fdc0`, psavatar packages exported at `47eead1`; both temporary; 0.1 is a development preview | accepted, temporary |
| [0004](0004-actor-in-postscript.md) | The actor pose evaluator is reimplemented in PostScript (`sdk/actor.ps`) instead of linking psavatar's Rust evaluator | accepted (written by the actor workstream) |
| [0005](0005-layered-rendering.md) | The app declares layers; the host keeps a pixel buffer per layer and repaints only damaged ones | accepted |
| [0006](0006-trust-model.md) | 0.1 runs trusted local packages in one interpreter; the host enforces budgets, read roots, manifest validation and service grants | accepted |
| [0007](0007-persistence.md) | Schema-versioned plain-data snapshots as JSON in SQLite, an append-only game log with recorded chance, memory as a service | accepted |

### Since the ADRs were written

An ADR keeps its text. These statements in them no longer hold (checked on 2026-12-24,
[../audit/drift-2026-12-24.md](../audit/drift-2026-12-24.md)):

| ADR | Statement | Now |
|---|---|---|
| 0001 | The kernel does snapshot migration; packages live in `themes/` too | Neither exists yet. `app.ps` starts fresh when a snapshot's `/schema` is not its own |
| 0001 | The language breakdown is not yet measured | 69% PostScript, 29% Rust, 2% other for the implementation on 2026-12-24 (`site/tools/build.py`); what to do about it is #47 |
| 0003 | `lib/VENDORED.md` says that none of the six libraries is in v0.8.0 | Corrected there |
| 0005 | Four layers; performance not yet measured | Five, with `/board-bg` for the board's static art; [../performance.md](../performance.md) |
| 0006 | `requires.services` is checked at load | Only its syntax is |
| 0007 | `gd-migrate` migrates old snapshots; packages are reloaded at their recorded versions | Not written; the installed version is loaded, whatever the snapshot recorded |
| 0007 | Half-played animations are lost and restore starts from the last settled state | The snapshot's `/table` keeps the events not yet shown, the running animation and the strategies' states (#76) |

## Decisions recorded without an ADR

| Decision | Where recorded |
|---|---|
| Repository layout departs from INIT section 15: `lib/` is vendored upstream PostScript only, GamingDen's libraries are in `sdk/`, avatar packages in `cast/` (psavatar's format fixes the `lib/...` and `cast/...` paths) | ADR 0003; `lib/VENDORED.md`; [../../AGENTS.md](../../AGENTS.md) |
| Outward-facing actions waited for the owner. The repository exists and the upstream issues are filed (GD-24, done); **a release still waits for the owner** | This file; [../../SDLC.md](../../SDLC.md) |
| GitHub issues are the work ledger; [../roadmap/issues.md](../roadmap/issues.md) is the plan they were filed from | [../../SDLC.md](../../SDLC.md) |
| The stage is 1280 x 800 units, ticks are 30 Hz, time is host monotonic milliseconds | [../contracts/runtime.md](../contracts/runtime.md) section 1 |
| A match in progress is stored twice, in the application's snapshot and in the room's `/active-match`. The later one goes on (higher match number, then higher `/version`); when neither is later, the snapshot, because only it has the table. One that cannot be restored gives way to the other | `app.ps`, "which match goes on"; social contract section 6 |
| In a game with hidden hands nobody coaches: every character, partner and onlooker included, talks from the onlooker's view and names no move, because the whole room hears it (#107, 2026-12-24). The price: a hint in dominoes is declined | Social contract section 4 |
| Inference is off until a provider is chosen (`GAMINGDEN_LLM`), so nothing leaves the machine by default | Runtime contract section 11; `host/README.md` |

## Decision log: departures from PostScript-first

INIT.md section 2 and section 16 require every departure from PostScript-first to be
listed with its reason. This is the complete list for contract v1. Anything native that
is not on this list is a defect in the list or in the code.

### Native operators (runtime contract section 5)

| Operator | Stack | Why PostScript cannot supply it |
|---|---|---|
| `gd.request` | `dict -- id` | The interpreter has no network, file-write, process or device access (ADR 0006), and a call must not block the 30 Hz loop. Only the host can start work on another thread and deliver the result later as an event. |
| `gd.cancel` | `id --` | Cancels host-side work in flight. The request table and the worker threads are in the host. |
| `gd.damage` | `layer --` | The per-layer pixel buffers are in the host (ADR 0005). PostScript can decide what is stale but cannot reach the buffers. |
| `gd.log` | `string --` | The host's stderr and log file are outside the interpreter. Of the five this is the weakest case: it exists so that application diagnostics land in the same log as host errors, with one writer. |
| `gd.quit` | `--` | Ending the process and saving first is a host lifecycle action. |

`sdk/base.ps` defines PostScript stand-ins for all five when the host has not registered
them, so no application code depends on their being native.

### Services (behind `gd.request`)

| Service | Ops | Why native |
|---|---|---|
| `storage` | `put get append read` | Durable writes. The interpreter has no file-write operator, by design. |
| `memory` | `remember recall forget list export` | Durable storage, full-text search (SQLite FTS) and the permission check on `/owner`, which must be enforced outside the code it constrains. |
| `inference` | `chat` | Network or subprocess access to a model; seconds of latency; credentials that must not enter the interpreter. |
| `speech` | `speak stop listen stop-listen` | Audio devices, external synthesis and recognition programs, phoneme timing from the synthesiser. |
| `audio` | `play` | Audio device. |
| `catalog` | `rescan` | Directory walking and TOML parsing outside the entry files; validation before any package code runs (discovery must not execute packages). |
| `clock` | `wall` | The application is given only monotonic time for determinism; wall time is an explicit request so tests can fake it. |

**Drift found in the host on 2026-12-22** (read in `host/src/services.rs` and
`host/src/cli.rs`). All of it is in the contract since GD-2 (issue #2), and
`tests/contracts.py` fails on new drift:

| Item | What it is | Assessment |
|---|---|---|
| Service `debug` (ops `sleep`, `echo`) | A test-only service, refused unless the host is started with `--grant debug` | A justified test fixture (it is how timeout, cancel and backpressure are exercised), an eighth service name, listed in runtime §5 as test only |
| `speech` op `stop-listen` | Ends a push-to-talk capture | Needed by push-to-talk; in the runtime §5 table |
| `gdhost bench`, options `--deny SERVICE`, `--grant debug`, `--fresh`, `--seed`, `--scale`, `--probe`, `--paint` | Host commands and options | In runtime §10, with every other option |
| `gdhost memory edit` | In social §5 and in the host | In runtime §10 |

The native operator list was checked the same day: `register_operators` in
`host/src/runtime.rs` registers exactly the five above.

### Other host mechanisms

| Mechanism | Why native |
|---|---|
| The interpreter loop, step, time and memory budgets | Limits must be enforced outside the code they limit (INIT section 8). |
| Window, pointer and key translation, scaling to stage units | OS APIs. |
| Layer compositing | Pixel buffers; ADR 0005. |
| Manifest validation and path checks | Must run before, and not trust, package code. |
| JSON encoding of plain data (`host/src/plain.rs`) | The boundary format; also rejects procedures and over-deep or over-large values before they are stored. |
| Autosave (every 30 s) and the save when the window is closed | Only the host knows that the window closes, and only it can write; what is saved is decided by `gd-save`. |
| Error screen after three failed paints of a layer | It must work when the application's own painting does not. |
| Log file `gdhost.log` | File writes. |
| Deterministic fakes of the services and a clock moved by ticks, in the headless modes | They replace native adapters. |
| `gdhost memory list\|export\|forget\|edit` | The user's access to stored memories must not depend on the application. |

### Not PostScript and not host

| Item | Language | Why |
|---|---|---|
| Rules oracle (`tests/oracle/*.py`) | Python 3, standard library | An independent implementation written blind from the rules, used only to test the PostScript rules. Independence is the point; it is never shipped or loaded by the app. |
| Test and setup scripts (`scripts/*.sh`, `tests/**/*.sh`, `games/checkers/tests/gallery.sh`) | Shell: POSIX `sh` or bash, as the first line says | Glue around `pscat` and `cargo`. |
| Contract check (`tests/contracts.py`) | Python 3, standard library | Compares names in Markdown, Rust and PostScript text; needs no build. |
| Documentation site (`site/tools/build.py`, `site/assets/site.js`, HTML, CSS) | Python 3, JavaScript, HTML, CSS | A static site for browsers; not part of the application. |
| CI (`.github/workflows/*.yml`) | YAML | GitHub's format. |
| Avatar export | psavatar's `scripts/package.py`, run upstream at the pinned commit | Reuses psavatar's own tool (ADR 0003). |

### Logic kept in PostScript although native would be simpler or faster

| Item | Cost accepted |
|---|---|
| Actor pose evaluation (ADR 0004) | A port of psavatar's Rust evaluator to maintain; slower per frame. Gained: new avatars and several actors without a native build. |
| Match PRNG (31-bit LCG, pkboardgame section 3) | Weaker generator than a native one. Gained: replays do not depend on the interpreter's `rand`. |
| Prompt assembly, turn budgets and speaker selection in the director (social section 4) | String handling in PostScript is verbose. Gained: a social policy is a package. |
| Text input and widgets (`sdk/ui.ps`) | PSCat has no widget toolkit (audit). Gained: no native UI dependency. |
| Service-call bookkeeping and the topic bus (`sdk/kernel.ps`) | A few hundred steps per event. Gained: the same code under plain `pscat` and psanim. |

### Private names of vendored libraries

The libraries in `lib/` are not edited, and their public messages do not cover three needs. All
three uses must be checked again when the pin moves (#23).

| Where | Private names | Why |
|---|---|---|
| `free-clock` in `app.ps` | Fields `ticking`, `doing`, `queue`, `dirty` of a `Timeline` (`lib/timeline.ps`) | A budget cut inside a tick leaves the clock refusing every later tick; no message repairs it (#96; the cause is #53) |
| `bg--outside` and `Match` in `sdk/pkboardgame.ps` | `oop--state`, `oop--classmsgs` (`lib/oop.ps`) | Listeners run outside the match's own scope; `/restore` and `/replay` are class messages |
| `bg--plain` in `sdk/pkboardgame.ps`, `mem-plain-at` in `sdk/memory.ps` | Keys `oop--isa`, `oop--class` (`lib/oop.ps`) | An object or a class is a dictionary, and must not pass as plain data |

## Assumptions and tradeoffs

| # | Assumption or tradeoff | Risk if wrong | Revisit when |
|---|---|---|---|
| 1 | One interpreter is fast enough for rules, UI, four actors and the director inside a 2 s dispatch budget and 30 Hz ticks | Dropped frames; a need for native primitives or a second interpreter | Measured in [../performance.md](../performance.md): 14.7 ms a tick with two avatars and 18.5 ms with four at scale 2, of 33.3 ms. Again when a game or room is much heavier |
| 2 | Per-layer damage is fine-grained enough | `/actors` repaint dominates with four avatars | Measured: it does, at 11.5 ms on average at scale 2, within the frame. Again with more avatars |
| 3 | The vendored libraries at `cea3fdc0` will ship in a pscat release without incompatible changes | Re-vendoring and porting work before stable | pscat's 0.9.0 milestone closes |
| 4 | psavatar's package format is stable enough to build personas on | `cast/` re-export and persona fixes | psavatar's first tagged release |
| 5 | Trusted local packages are acceptable for a development preview | None for the preview; blocks any public package distribution | Before any catalog of third-party packages (GD-29) |
| 6 | Full-text recall is enough for a character to seem to remember | Characters recall irrelevant or no notes | M3 evaluation |
| 7 | The Match contract (ordered commands, `/expect`, `/key`, observations by participant) is sufficient for remote play without schema change | Contract v2 and migration | M6 design review; open questions in [../architecture/AGORA-REQUIREMENTS.md](../architecture/AGORA-REQUIREMENTS.md) section 3 |
| 8 | Agora's component boundaries stay roughly as designed at `6f199f9` | The migration plan needs rework | Agora merges or rejects its review (PR #1) |
