# ADR 0001: PostScript-first split between application and host

Status: accepted, 2026-12-22. Decided by the architect.

## Context

INIT.md section 2 requires GamingDen to be "a downloadable PostScript application on a
reusable native runtime, not a bespoke Rust application with PostScript graphics", with
directional targets of about 75% PostScript in GamingDen-specific code and 90 to 100% in
ordinary game packages. Installing a game, persona, theme, room or social policy must not
require recompiling the host. Every native operator must be documented with the reason
PostScript cannot supply it.

The audit ([../audit/compatibility.md](../audit/compatibility.md)) found that PSCat's
object system, canvases, events and timelines are pure PostScript libraries that run on
the released 0.8.0 engine (probe A), so the application layer does not need native help
for structure, hit testing, input routing or animation timing.

## Decision

**PostScript** (in `app.ps`, `sdk/`, `games/`, `personas/`, `rooms/`, `policies/`,
`themes/`):

- the application shell and its UI widgets (`sdk/ui.ps`);
- game rules, legal actions, scoring, strategies, the match authority and replay
  (`sdk/pkboardgame.ps`, `games/*`);
- board presentation and animation choreography;
- personas, rooms, the room director policy and prompt assembly;
- actor pose evaluation ([ADR 0004](0004-actor-in-postscript.md));
- the kernel: service-call bookkeeping, topic bus, package registry, snapshot migration
  (`sdk/kernel.ps`).

**Rust** (`host/`, binary `gdhost`), mechanisms only:

- the persistent PSCat interpreter and its budgets;
- the window, input translation and per-layer compositing;
- storage (SQLite) and the service adapters: `storage`, `memory`, `inference`, `speech`,
  `audio`, `catalog`, `clock`;
- manifest discovery and validation;
- exactly five native operators: `gd.request`, `gd.cancel`, `gd.damage`, `gd.log`,
  `gd.quit` ([../contracts/runtime.md](../contracts/runtime.md) section 5).

The justification for each operator and service is kept in one place: the decision log
in [README.md](README.md#decision-log-departures-from-postscript-first).

## Consequences

- A new game or persona is a directory with a manifest and PostScript. The host does not
  know any game.
- The same application runs without the host: `sdk/base.ps` defines PostScript stand-ins
  for the five operators when they are absent, so tests run under plain `pscat` and films
  under psanim (ADR 0002).
- Logic that would be faster in Rust (move generation, pose evaluation) stays in
  PostScript until a profile shows a budget is missed. Optional Rust or WASM strategies
  are allowed later behind pkboardgame section 4.
- The host cannot enforce application-level rules (turn budgets, memory policy). It
  enforces only what section 9 of the runtime contract lists; see ADR 0006.
- The language breakdown must be measured and reported at each release, not assumed
  (INIT section 2). Not yet measured.

## Evidence

- Probe A in [../audit/compatibility.md](../audit/compatibility.md#probes): the live
  libraries run on the released engine.
- `sdk/base.ps`: the stand-in operators. `tests/sdk/kernel_test.ps`: the kernel under
  plain `pscat` (see [../testing.md](../testing.md)).
