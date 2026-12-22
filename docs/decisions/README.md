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

## Decisions recorded without an ADR

| Decision | Where recorded |
|---|---|
| Repository layout departs from INIT section 15: `lib/` is vendored upstream PostScript only, GamingDen's libraries are in `sdk/`, avatar packages in `cast/` (psavatar's format fixes the `lib/...` and `cast/...` paths) | ADR 0003; `lib/VENDORED.md`; [../../AGENTS.md](../../AGENTS.md) |
| Outward-facing actions are **not taken** and wait for the owner: creating the GitHub repository PSCatLabs/GamingDen, filing upstream issues, any release | This file; [../roadmap/issues.md](../roadmap/issues.md) GD-24 |
| Until the repository exists, the work ledger is [../roadmap/issues.md](../roadmap/issues.md), each entry written to be filed verbatim as a GitHub issue (INIT section 11 asks for GitHub issues as the ledger) | [../roadmap/issues.md](../roadmap/issues.md) |
| The stage is 1280 x 800 units, ticks are 30 Hz, time is host monotonic milliseconds | [../contracts/runtime.md](../contracts/runtime.md) section 1 |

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
| `speech` | `speak stop listen` | Audio devices, external synthesis and recognition programs, phoneme timing from the synthesiser. |
| `audio` | `play` | Audio device. |
| `catalog` | `rescan` | Directory walking and TOML parsing outside the entry files; validation before any package code runs (discovery must not execute packages). |
| `clock` | `wall` | The application is given only monotonic time for determinism; wall time is an explicit request so tests can fake it. |

**Drift found in the host on 2026-12-22** (read in `host/src/services.rs` and
`host/src/cli.rs`; the contract does not list these, so each needs either a contract
line or removal; work item GD-2):

| Item | What it is | Assessment |
|---|---|---|
| Service `debug` (ops `sleep`, `echo`) | A test-only service, refused unless the host is started with `--grant debug` | A justified test fixture (it is how timeout, cancel and backpressure are exercised), but it is an eighth service name and must be in runtime §5 as test-only |
| `speech` op `stop-listen` | Ends a push-to-talk capture | Needed by push-to-talk; missing from the runtime §5 table |
| `gdhost bench`, options `--deny SERVICE`, `--grant debug`, `--fresh`, `--seed`, `--scale`, `--probe`, `--paint` | Host commands and options | Missing from runtime §10 |
| `gdhost memory edit` | In social §5 and in the host | Missing from runtime §10 |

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

### Not PostScript and not host

| Item | Language | Why |
|---|---|---|
| Rules oracle (`tests/oracle/*.py`) | Python 3, standard library | An independent implementation written blind from the rules, used only to test the PostScript rules. Independence is the point; it is never shipped or loaded by the app. |
| Test and setup scripts (`scripts/*.sh`, `tests/**/*.sh`) | POSIX shell | Glue around `pscat` and `cargo`. |
| Avatar export | psavatar's `scripts/package.py`, run upstream at the pinned commit | Reuses psavatar's own tool (ADR 0003). |

### Logic kept in PostScript although native would be simpler or faster

| Item | Cost accepted |
|---|---|
| Actor pose evaluation (ADR 0004) | A port of psavatar's Rust evaluator to maintain; slower per frame. Gained: new avatars and several actors without a native build. |
| Match PRNG (31-bit LCG, pkboardgame section 3) | Weaker generator than a native one. Gained: replays do not depend on the interpreter's `rand`. |
| Prompt assembly, turn budgets and speaker selection in the director (social section 4) | String handling in PostScript is verbose. Gained: a social policy is a package. |
| Text input and widgets (`sdk/ui.ps`) | PSCat has no widget toolkit (audit). Gained: no native UI dependency. |
| Service-call bookkeeping and the topic bus (`sdk/kernel.ps`) | A few hundred steps per event. Gained: the same code under plain `pscat` and psanim. |

## Assumptions and tradeoffs

| # | Assumption or tradeoff | Risk if wrong | Revisit when |
|---|---|---|---|
| 1 | One interpreter is fast enough for rules, UI, four actors and the director inside a 2 s dispatch budget and 30 Hz ticks | Dropped frames; a need for native primitives or a second interpreter | The performance baseline (GD-17) |
| 2 | Per-layer damage is fine-grained enough | `/actors` repaint dominates with four avatars | GD-17 |
| 3 | The vendored libraries at `cea3fdc0` will ship in a pscat release without incompatible changes | Re-vendoring and porting work before stable | pscat's 0.9.0 milestone closes |
| 4 | psavatar's package format is stable enough to build personas on | `cast/` re-export and persona fixes | psavatar's first tagged release |
| 5 | Trusted local packages are acceptable for a development preview | None for the preview; blocks any public package distribution | Before any catalog of third-party packages (GD-29) |
| 6 | Full-text recall is enough for a character to seem to remember | Characters recall irrelevant or no notes | M3 evaluation |
| 7 | The Match contract (ordered commands, `/expect`, `/key`, observations by participant) is sufficient for remote play without schema change | Contract v2 and migration | M6 design review; open questions in [../architecture/AGORA-REQUIREMENTS.md](../architecture/AGORA-REQUIREMENTS.md) section 3 |
| 8 | Agora's component boundaries stay roughly as designed at `6f199f9` | The migration plan needs rework | Agora merges or rejects its review (PR #1) |
