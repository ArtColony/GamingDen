# Roadmap

Refines INIT.md section 12. Written 2026-12-22. Milestones are sequencing, not release
numbers or dates. Work items (GD-n) are in [issues.md](issues.md). What is done is in
[../STATUS.md](../STATUS.md); this file does not claim completion of anything.

## Milestones

| M | Name | Contains | Exit test | Items |
|---|---|---|---|---|
| M0 | Audit and contracts | Upstream audit and compatibility matrix; contracts v1 (runtime, pkboardgame, social); PRD; architecture; ADRs; this ledger; Agora requirements and migration; first human site; a minimal runnable vertical slice | Contracts agreed; the kernel test runs under plain `pscat`; the documents in [../README.md](../README.md) exist | GD-1, 2, 12, 14 |
| M1 | Headless game | `sdk/pkboardgame.ps`; backgammon rules, at least two strategies, deterministic replay; rules tests and the independent oracle. No avatar or host dependency | `bash tests/run-rules.sh` and `bash tests/oracle/run-diff.sh` pass; a seeded match plays to completion and replays to the same state | GD-3, 4, 5 |
| M2 | Playable 0.1 (development preview) | `gdhost` (lifecycle, layers, budgets, storage, services with fakes); `app.ps` shell; interactive board with animated dice and checkers; one embedded character opponent with authored lines; basic catalog; save and restore of a match | A person completes a game against a character; save, kill, restart restores the position; game playable with inference and speech off | GD-6, 7, 8 (one room), 9 (one persona), 10, 13, 15 (fakes), 21 |
| M3 | Persistent characters | Three personas; character instances; memory service in use; room restore with relationships; live voice (synthesis, push-to-talk); conversation with tools; memory inspection | Flagship steps J1 to J4 and J6 to J9 with one character; memory export and forget work | GD-9, 11, 15, 30 |
| M4 | Social gaming | Several simultaneous actors; spectator and commentator roles; checkers; four-seat dominoes with hidden information; director budgets under load; performance baseline | AC5 and AC6; J5; measurements recorded for 1 to 4 avatars | GD-17, 19, 20 |
| M5 | Portable packages | Install a game, persona or room into the user package directory with no rebuild; manifest digests; security tests; a decision and prototype for per-package isolation; second-host check | AC3 and AC8; security tests in [../security.md](../security.md) pass or the restriction stays | GD-16, 22, 29, 40, 41 |
| M6 | Shared spaces | Authority out of process; remote intents; authenticated identity; reconnect; invitations; permissions; asynchronous turns | AC7; J10 | GD-25, 26, 27, 43 |
| M7 | Agora integration | Service adapters to Agora components as they come to exist; migration tests; Agora-hosted run | The stages of [../architecture/AGORA-MIGRATION.md](../architecture/AGORA-MIGRATION.md) | GD-46 |

Cross-cutting, not tied to one milestone: GD-18 (gallery films), GD-23 (remove temporary
pins), GD-24 (owner actions: repository, upstream issues), GD-31 (release), GD-32 (CI and
SDLC), GD-33 (drift check), GD-42, GD-44, GD-45.

## Critical path

```
contracts v1 ─▶ pkboardgame + backgammon rules ─▶ board presentation ─┐
            └─▶ gdhost lifecycle + layers + storage ──────────────────┼─▶ app.ps shell ─▶ M2 playable
            └─▶ actor runtime ─▶ one persona + authored lines ────────┘
```

The longest chain to a playable build is **contracts → host → shell integration**: the
shell (GD-13) is the only item that needs every other M2 workstream, and it is marked
`open` in the ledger while its inputs are `in progress`. After M2 the critical path to the flagship
journey is memory and director (M3), then multi-actor performance (M4). M6 and M7 are off
the flagship path except for step J10.

External blockers on the path to a **stable** release (not to a preview): a pscat release
with the live libraries and a psavatar release (GD-23), both needing the upstream owner.

## Dependency graph

```mermaid
graph TD
  GD2[GD-2 contracts v1] --> GD3[GD-3 game SDK]
  GD2 --> GD6[GD-6 native host]
  GD2 --> GD10[GD-10 actor runtime]
  GD2 --> GD11[GD-11 director + memory]
  GD3 --> GD4[GD-4 backgammon rules]
  GD4 --> GD5[GD-5 rules oracle diff]
  GD4 --> GD7[GD-7 board presentation]
  GD9[GD-9 personas] --> GD11
  GD10 --> GD9
  GD6 --> GD13[GD-13 app shell + integration]
  GD7 --> GD13
  GD8[GD-8 rooms] --> GD13
  GD10 --> GD13
  GD11 --> GD13
  GD13 --> M2((M2 playable preview))
  GD6 --> GD21[GD-21 second adapter test]
  GD21 --> M2
  M2 --> GD15[GD-15 live voice]
  GD15 --> M3((M3 persistent characters))
  GD11 --> M3
  GD30[GD-30 memory inspection] --> M3
  M3 --> GD19[GD-19 checkers]
  M3 --> GD20[GD-20 dominoes, 4 seats]
  M3 --> GD17[GD-17 performance baseline]
  GD19 --> M4((M4 social gaming))
  GD20 --> M4
  GD17 --> M4
  M4 --> GD22[GD-22 install flow]
  GD16[GD-16 security tests] --> M5((M5 portable packages))
  GD22 --> M5
  GD29[GD-29 package isolation] --> M5
  GD40[GD-40 manifest digests] --> M5
  M5 --> GD43[GD-43 remote-safe Match]
  GD43 --> GD25[GD-25 authority process]
  GD25 --> GD26[GD-26 remote tests]
  GD26 --> M6((M6 shared spaces))
  M6 --> GD46[GD-46 Agora adapters]
  Agora[Agora services exist] --> GD46
  GD46 --> M7((M7 Agora integration))
  Up[pscat + psavatar releases] --> GD23[GD-23 remove pins]
  GD23 --> Stable((stable release))
  M5 --> Stable
```

## Effort estimates

Unit: **agent-day** = one coding agent working a full session with review and tests,
roughly what the parallel workstreams of this project produce per day each. These are
estimates made before M2 exists. No velocity has been measured in this repository; the
ranges are wide on purpose and should be replaced with measured numbers after M2.

| M | Estimate (agent-days) | Confidence | Main uncertainty |
|---|---|---|---|
| M0 | 4 to 6 | medium | Mostly done in parallel with M1/M2 workstreams |
| M1 | 3 to 5 | medium-high | Rule edge cases found by the oracle differential |
| M2 | 10 to 18 | medium | Shell integration across six workstreams; window and input on macOS; first performance surprises |
| M3 | 8 to 15 | low-medium | Speech timing and push-to-talk on real devices; whether full-text recall is good enough |
| M4 | 10 to 20 | low | Frame time with four actors in one interpreter (could force layer or actor redesign); dominoes hidden-information presentation |
| M5 | 8 to 16 | low | Per-package isolation: design choice depends on pscat interpreter start cost and on upstream (pscat #1813 phase 4) |
| M6 | 15 to 30 | low | Transport, identity and reconnect are new ground; no upstream precedent in this ecosystem |
| M7 | not estimated | n/a | Depends on Agora services that do not exist. Agora's own plan totals 108.5 to 216 engineer-days (its `ROADMAP.md`), disputed by its review |

Total to M4 (the flagship journey without the remote step): roughly 35 to 64 agent-days,
with parallelism reducing elapsed time to perhaps a third where workstreams are
independent. Owner approvals, upstream releases and hardware checks are excluded.

## Release boundaries

| Release | After | Conditions |
|---|---|---|
| 0.1.0 development preview | M2 | Trusted local packages only; temporary pins documented; STATUS.md filled with evidence |
| 0.2 preview | M3 | Memory privacy tools present |
| 0.3 preview | M4 | Performance baseline published |
| First stable | M5 plus GD-23 | No temporary pins; security tests pass or the trusted-only restriction is kept and stated |
