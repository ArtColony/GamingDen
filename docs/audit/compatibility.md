# Upstream audit and compatibility matrix

Audited 2026-12-22. Commits are recorded, not `--version` strings (pscat `main` still
reports 0.7.1 and psanim `main` 0.2.0 in `Cargo.toml`; the release lines are separate
branches that have not been forwarded).

## Releases and pins

| Project | Latest release | Release commit | `main` at audit | GamingDen pin |
|---|---|---|---|---|
| PSCatLabs/pscat | v0.8.0 (2026-12-04), crates.io `pscat 0.8.0` | `a684c21a` | `cea3fdc0` (59 commits not in v0.8.0; v0.8.0 has 2 not on main) | **engine: `=0.8.0` released.** Libraries `oop canvas events timeline functional aspect`: vendored from `cea3fdc0` (temporary development pin, `lib/VENDORED.md`) |
| PSCatLabs/psanim | v0.3.0 (2026-12-17), crates.io `psanim 0.3.0`, `psanim-cli 0.3.0` | tag `v0.3.0` | `ca1bb5a` (2 commits each way; forward PR #716 open) | `0.3.0` released, as the film and replay host only (not linked into `gdhost`) |
| PSCatLabs/psavatar | **none** (no tag, `publish = false`) | n/a | `47eead1` | Character packages exported with its `scripts/package.py` at `47eead1` (temporary development pin). No Rust dependency. |
| PSCatLabs/Agora | none (design repository) | n/a | `6f199f9` | Read for docs/architecture/AGORA-*.md. Nothing to link. |

## Capability matrix

Status: **released** (in the pinned release), **main-only**, **in-flight** (open PR),
**absent**, **unverified**. "Probe" is something that was run, not a README claim.

| Capability | Where | Status | Evidence |
|---|---|---|---|
| Embedding API: `Interp`, `register_operator`, `redraw_named`, `define_value`, `Value`, limits, read roots, interrupt, hit regions | pscat `src/host.rs` | released 0.8.0 | Signatures read in the published crate source; exercised by `host/` tests |
| `/redraw` convention (pure paint under save/restore) | pscat | released 0.8.0 | docs/guides/interactive-programs.md at v0.8.0 |
| Classes and messages `lib/oop.ps` | pscat | **main-only** | `git show v0.8.0:lib/oop.ps` fails; present at `cea3fdc0` |
| Nested canvases, pick, Surface tick `lib/canvas.ps` | pscat | **main-only** (#1825) | Probe A |
| Events, interests, focus, replay log `lib/events.ps` | pscat | **main-only** (#1826) | Probe A |
| Timers and tweens `lib/timeline.ps` | pscat | **main-only** (#1827) | Probe A |
| The four libraries on the released engine | pscat | works | **Probe A**: `examples/canvas_frame.ps`, `events_radio.ps`, `timeline_board.ps` from `cea3fdc0` run to completion under the 0.8.0 binary with the libraries read from disk |
| Persistent application lifecycle (load, dispatch, paint, save) | pscat | absent as a product; achievable with the released API | `run_source` keeps state, `redraw_named` paints purely; `gdhost` implements it |
| Async service bridge | pscat | absent | `gdhost` adds `gd.request`/`gd.cancel` (docs/contracts/runtime.md) |
| Retained or cached canvases | pscat | absent by design (live-canvas.md section 9) | `gdhost` composites per-layer pixel buffers instead |
| Widget toolkit, text input | pscat | absent | `sdk/ui.ps` |
| Sandbox and quotas | pscat | released: step, time and memory limits, read roots; no write or network operators | `host/` tests cover budget cut-off and out-of-root reads |
| Stateful movies (`step`), signals, text signals, events, `hits_at`, layer cache | psanim | released 0.3.0 | docs/rust.md and `engine.rs` at v0.3.0 |
| Host-registered operators on a psanim `Movie` | psanim | absent | No `register_operator` on `Movie`; this is why the live host embeds pscat directly (ADR 0002) |
| Playing a canvas/timeline program as a film | psanim | works per pscat's timeline guide | to be re-probed by the film task |
| Audio-driven clock, `analyze` | psanim | in-flight (#718, #717) | not used |
| Several avatars in one interpreter | psavatar packages | works | **Probe C**: three `cast/*/load.ps` loaded into one 0.8.0 interpreter, two drawn side by side with different directions, 47 ms for the page |
| Avatar as a self-contained PostScript package | psavatar | main-only (#5, #8), unreleased | `scripts/package.py` export used |
| Multiple live actors, embeddable runtime | psavatar | **absent**: one thread-local surface (`src/host.rs`), actor catalog compiled in, 4-pair chat history | read in source; GamingDen ports the pose evaluator to PostScript (`sdk/actor.ps`, ADR 0004) |
| Local speech and model tools: Flite with phoneme durations, Whisper, a llama.cpp server script | psavatar | main-only, built under its `target/` | reused as optional tools by the `speech` and `inference` services |
| Shared audio mixer, hands-free barge-in | psavatar | absent (its M5) | push-to-talk and one voice at a time in 0.1 |
| Stage/WASM compatibility | psavatar | absent (its M6/M7) | not claimed |
| Agora services (Stage, Commons, Oracle, Vault, Kiln, Registry, Atelier) | Agora | design only | docs/architecture/AGORA-REQUIREMENTS.md |

## Probes

```sh
# Probe A: main's live libraries on the released engine (run in an export of pscat@cea3fdc0)
pscat --read-root . --headless examples/canvas_frame.ps     # ok
pscat --read-root . --headless examples/events_radio.ps     # ok
pscat --read-root . --headless examples/timeline_board.ps   # ok
# Probe C: several avatars, one interpreter (run in psavatar@47eead1)
pscat --read-root . --png two.png two.ps                    # ok, 0.047 s
```

Probe B (where state lives) was settled by reading the released API: `redraw` wraps the
procedure in `save`/`restore`, so state changes happen in `run_source` dispatches and
painting stays pure. A psanim `Movie` cannot register host operators and only takes
numeric, text and event-time inputs, so it cannot carry the service bridge.

## Upstream requests (drafted, not yet filed)

See docs/audit/upstream-issues.md. Summary:

1. pscat: cut a release that embeds `oop`, `canvas`, `events`, `timeline` (GamingDen's
   only reason to vendor). Owner-approved release step per pscat's SDLC.
2. psavatar: a first tagged release with versioned character packages; an embeddable
   multi-actor pose evaluator (offer `sdk/actor.ps` upstream).
3. psanim: forward 0.3.0 to main (#716 already open); a way to feed structured events to
   a stateful movie would let the same application run as a psanim widget.
