# ADR 0002: The live host embeds the released `pscat` crate, not a psanim `Movie`

Status: accepted, 2026-12-22. Decided by the architect.

## Context

INIT.md section 5 asks for "a persistent interpreter or equivalent stateful host" with
lifecycle operations and an asynchronous service bridge. Two released engines could host
the application:

- `pscat` 0.8.0 (crates.io): the embedding API has a persistent `Interp`,
  `register_operator`, `run_source`, `redraw_named`, `define_value`, step, time and
  memory limits and read roots.
- `psanim` 0.3.0 (crates.io): a `Movie` with stateful stepping, numeric and text signals,
  event times, `hits_at` and a layer cache.

## Decision

`gdhost` depends on `pscat = "=0.8.0"` and owns one persistent `Interp`:

- **dispatch** uses `run_source`, so definitions and state changes persist between host
  calls;
- **paint** uses `redraw_named`, which wraps the procedure in `save`/`restore` on a fresh
  page, so painting cannot change state.

psanim is not linked into `gdhost`. psanim 0.3.0 remains the **film and replay host** for
the same PostScript (gallery films now, broadcast later).

Reasons a `Movie` cannot be the live host:

1. A `Movie` has no `register_operator`. Without host operators there is no `gd.request`
   and therefore no service bridge.
2. A `Movie` accepts numeric signals, text signals and event times only. Dictionary
   events (pointer with coordinates, key with text, service results) cannot be delivered.
3. Its stateful mode is built around checkpoints and seeking for deterministic playback,
   which is the wrong shape for an open-ended interactive session.

## Consequences

- The application has two compatible hosts from the start: `gdhost` (live) and psanim
  (film), plus plain `pscat` for headless tests. This is the "second compatible host" of
  INIT section 5, with the limit that under psanim and plain `pscat` services answer
  `/unavailable` (the stand-ins in `sdk/base.ps`).
- State lives in the interpreter between dispatches; `gd-paint` must be pure. The runtime
  contract states this (section 2).
- psanim features that would have been free (layer cache, audio-driven clock when #718
  lands) are not available to the live host; layering is solved in ADR 0005.
- If psanim gains structured events and host operators on a stateful movie, the
  application could also run as a psanim widget. That request is drafted in
  [../audit/upstream-issues.md](../audit/upstream-issues.md).
- No engine change was needed. Agora's plan budgets "stateful host hooks" in pscat
  (Agora `ROADMAP.md`, release C); this ADR is evidence that the released API already
  carries a stateful application (see
  [../architecture/AGORA-REQUIREMENTS.md](../architecture/AGORA-REQUIREMENTS.md), AG-03).

## Evidence

- [../audit/compatibility.md](../audit/compatibility.md): capability rows "Embedding
  API", "`/redraw` convention", "Host-registered operators on a psanim `Movie`"; probe B
  (settled by reading the released API).
- `host/Cargo.toml`: `pscat = { version = "=0.8.0", default-features = false }`.
