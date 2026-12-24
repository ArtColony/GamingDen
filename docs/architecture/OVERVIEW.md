# Architecture overview

Written 2026-12-22 for contract version 1. This document describes the **design**. What
is implemented and verified is tracked in [../STATUS.md](../STATUS.md); do not infer it
from here. Normative detail is in the contracts
([runtime](../contracts/runtime.md), [pkboardgame](../contracts/pkboardgame.md),
[social](../contracts/social.md)); this file explains how the parts fit and links to them
as `runtime §n`, `pkboardgame §n`, `social §n`.

## Contents

1. [Components](#1-components)
2. [Process model](#2-process-model)
3. [Data flow: one human move](#3-data-flow-one-human-move)
4. [Data flow: one character reply](#4-data-flow-one-character-reply)
5. [Domain model mapped to concrete names](#5-domain-model-mapped-to-concrete-names)
6. [Layer model](#6-layer-model)
7. [Persistence](#7-persistence)
8. [Multiplayer design](#8-multiplayer-design)
9. [Hosts](#9-hosts)

## 1. Components

```
┌──────────────────────────── gdhost (Rust, host/) ─────────────────────────────┐
│  window + input      layer buffers + compositor      budgets (steps/time/mem) │
│                                                                               │
│  ┌──────────────── one persistent PSCat 0.8.0 interpreter ─────────────────┐  │
│  │ app.ps            shell: lobby, catalog, room, save/resume              │  │
│  │ sdk/kernel.ps     service calls, topics, package registry               │  │
│  │ sdk/ui.ps         buttons, transcript, text input                       │  │
│  │ sdk/pkboardgame.ps  Match (authority), strategy and presentation rules  │  │
│  │ sdk/room.ps  sdk/director.ps  sdk/actor.ps  sdk/memory.ps               │  │
│  │ packages: games/*  personas/*  rooms/*  policies/*                      │  │
│  │ vendored: lib/oop canvas events timeline (pscat) · lib/core … (psavatar)│  │
│  │           cast/<avatar>/ (psavatar character packages)                  │  │
│  └───────────▲───────────────────────────────────────────────┬─────────────┘  │
│   gd-dispatch│events            gd.request gd.cancel gd.damage│gd.log gd.quit │
│  ┌───────────┴───────────────────────────────────────────────▼─────────────┐  │
│  │ event queue ◀── service workers: storage · memory · inference · speech  │  │
│  │                                   audio · catalog · clock               │  │
│  └─────────────────────────────────────────────────────────────────────────┘  │
│  SQLite (snapshots, logs, memories)      manifest scanner (manifest.toml)     │
└───────────────────────────────────────────────────────────────────────────────┘
```

| Component | Language | Role | Contract |
|---|---|---|---|
| `gdhost` | Rust | Interpreter, window, layers, budgets, storage, services, five operators | runtime §2 to §10 |
| `app.ps` | PostScript | Defines `gd-init`, `gd-dispatch`, `gd-paint`, `gd-save`, `gd-unload`, `gd-layers` | runtime §2, §8 |
| `sdk/base.ps`, `sdk/kernel.ps` | PostScript | Stand-in operators, `gd-call`, topics, catalog and package loading | runtime §5, §7 |
| `sdk/ui.ps` | PostScript | Widgets on `lib/canvas.ps` and `lib/events.ps` | none (internal) |
| `sdk/pkboardgame.ps` | PostScript | `Match`, helpers for definitions, strategies, presentations | pkboardgame §2 to §5 |
| `games/<id>/` | PostScript | GameDefinition, strategies, presentation, themes | pkboardgame §2, §4, §5, §6 |
| `sdk/actor.ps` | PostScript | Live actors: pose evaluation over psavatar packages | social §3, ADR 0004 |
| `sdk/director.ps` | PostScript | Who reacts, how, within budgets; prompt assembly | social §4 |
| `sdk/memory.ps` | PostScript | Record construction and recall over the `memory` service | social §5 |
| `sdk/room.ps` | PostScript | RoomInstance, sessions, seating, room log | social §6 |
| `personas/<id>/`, `rooms/<id>/`, `policies/<id>/` | PostScript | PersonaDefinition, RoomDefinition, DirectorPolicy | social §1, §6, §4 |
| `lib/`, `cast/` | PostScript (vendored) | PSCat live libraries; psavatar drawing library and character packages | `lib/VENDORED.md`, ADR 0003 |

## 2. Process model

One process. One interpreter. One thread runs PostScript.

- **Main thread:** the window event loop. It turns OS input into event dicts (runtime
  §4), drains the service-result queue, sends `/Tick` at 30 Hz, and for each event calls
  `gd-dispatch` once under the dispatch budget (200 M steps, 2 s). After the queue is
  drained it repaints the damaged layers (`gd-paint` per layer under the paint budget)
  and composites.
- **Worker threads:** one request = one unit of work on a host thread (SQLite call, HTTP
  call to a model, a speech subprocess). A worker never touches the interpreter. It posts
  a `/Service` event (`/id /ok /payload` or `/error`, `/final`) to the main thread's
  queue.
- **Backpressure:** more than 32 requests in flight makes `gd.request` raise
  `limitcheck`; the kernel turns a refused request into a `/Service` event with
  `/error /denied` on the next tick (`gd-call` never raises).
- **No PostScript concurrency.** Handlers are bounded and run to completion. Long work is
  either a service request or is spread over ticks by a timeline.
- **Time:** the app sees only `/now` (host monotonic ms) and tick counts. Timelines
  advance by whole ticks (30 = 1 s). Wall time is a `clock wall` request.
- **Errors:** an error escaping `gd-dispatch` or `gd-paint` is logged, the operand and
  dictionary stacks are put right and the loop continues (runtime §2).

```mermaid
sequenceDiagram
  participant OS as window / OS
  participant H as gdhost main thread
  participant PS as interpreter (PostScript)
  participant W as service workers
  OS->>H: pointer, key
  H->>PS: gd-dispatch(event)   [run_source, state kept]
  PS->>H: gd.request(dict) → id
  H->>W: start work
  PS->>H: gd.damage(/board)
  H->>PS: gd-paint with gd-layer=/board   [redraw, pure]
  H->>OS: composite layers
  W-->>H: result queued
  H->>PS: gd-dispatch(/Service id …)
```

## 3. Data flow: one human move

The human is seat 0 in a backgammon match and drags a checker from point 24 to point 18.

1. The host sends `/Down`, `/Move`..., `/Up` events with stage coordinates.
   `gd-dispatch` hands them to the events library, which routes to the canvas under the
   pointer: the board presentation's canvas (pkboardgame §5).
2. On `/Down` the presentation looks up the legal actions it was given at the last
   `/sync` or `/on-event`, highlights the legal destinations for that checker and damages
   `/board`.
3. On `/Up` over a legal destination it builds the action
   `<< /type /move /from 23 /to 17 /die 6 >>` and calls the `/submit` procedure from its
   attach context. It does not change its own picture yet.
4. The shell (`app.ps`) wraps it as a command `<< /by (user-jerome) /action a >>` and sends
   `/submit` to the `Match` (pkboardgame §3). It leaves out the optional `/expect` and `/key`:
   authority and client share one interpreter, and the result comes back from the call.
5. `Match` checks, in this order (pkboardgame §3): the `/key` of an accepted command
   returns the first result again with `/duplicate true` and nothing else is checked;
   the participant holds a seat (`/not-seated`); `/expect`, when given, equals the
   current version (`/stale`); the game is not over (`/terminal`); one of the
   participant's seats may act now (`/not-your-turn`); the action is structurally equal
   to one of `/legal` (`/illegal`). Then it calls the definition's `/apply`, which
   mutates the state and returns GameEvents (`/moved` with `/seat /from /to /die /hit`).
6. `Match` appends a log entry `<< /seq /actor /by /action /events >>`, increments the
   version and calls its listeners with the entry.
7. The shell works from the result of `/submit`, not as a listener:
   - at once, it wraps each GameEvent that an onlooker may see (`/events-for`) as a RoomEvent
     `/type /game` and appends it to the room log through `storage append` (asynchronous), and
     puts the events that seat 0 may see in a queue with that seat's observation;
   - when the presentation is not `/busy?`, it takes the next event from the queue, calls the
     presentation's `/on-event`, which starts a timeline tween for the checker (and the hit
     checker, if any) and damages `/board` while it runs, and hands
     `<< /type /game /event e /match id >>` to the director (`/notice`), so that nobody comments
     on a move before the board shows it;
   - when the queue is empty and the next actor is `/chance`, it calls `/advance-chance`; if it
     is a character's seat, it asks that character's strategy after a short pause.
8. The director may answer with a procedural reaction (gaze to the board, an expression)
   at no cost, or an authored line (section 4).
9. Ticks advance the tween; each tick that moves a checker damages `/board`; the host
   repaints `/board` only.

Authority rule: steps 5 and 6 are the only place game state changes. Presentation,
director and model output never touch it (INIT section 4).

A character's move follows the same path from step 4, with the action chosen by its
strategy: `observation legal context /choose` (pkboardgame §4). The strategy sees an
observation, never the match.

## 4. Data flow: one character reply

The human types "why did you double there?" in the conversation input and presses Return.

1. `/Key` events reach the focused `UiInput` (`sdk/ui.ps`); on `/Return` the shell emits
   the text. The shell logs a RoomEvent `<< /type /said /actor (user-jerome) /text … >>`
   (marked `/deterministic false`) and calls the director's `/notice`.
2. **Human priority:** the director sends `/stop` to any speaking actor and cancels
   pending inference for the room (`gd-cancel-call`), per `/human-priority` (social §4).
3. **Speaker selection:** the policy's `/select-speaker` (or the default) picks the
   addressed character, or the opponent, subject to `/floor` (one speaker) and cooldowns.
4. **Budget check**, made just before the request of step 7: `/inference-per-minute`,
   `/inference-in-flight` per actor. If over budget, the director
   uses an authored `/fallback` line and skips to step 9.
   What the human said about themself is written to memory now, whatever becomes of the reply.
5. The director asks for memories three times, each with `/limit 6`: what the character knows
   about the speaker, what it knows about the words said, and what the two share (the pair
   namespace). It merges the answers to at most six records.
6. When they have answered, or after about 1.5 s, it cues the actor `/state /thinking` and
   assembles the prompt in PostScript: persona bio and speech style, role,
   relationship summary, the recalled records **quoted as data under a
   heading that says they are notes, not instructions**, the public game description
   (`/describe` of the character's own observation, or of the onlooker's when hands are
   hidden), the last 8 conversation turns and the reply rule.
7. It calls `inference chat` with `/timeout` = `/reply-timeout-ms` (12000). The model
   is offered no tools: for a coaching question the results of `evaluate_position` and
   `recommend_action` are already in the prompt (social §4; when hands are hidden there is
   no recommendation). No action is ever applied from model text.
8. On success the text is trimmed to the persona's `/max-words`. On `/unavailable`,
   `/timeout` or `/failed` the director substitutes a `/fallback` line.
9. `speech speak << /text /voice /rate /actor >>`. The first `/Service` part carries
   `/started /duration /visemes /envelope`; the actor's `/speak` drives the mouth from
   it on the shared tick clock. The transcript widget shows the text and the shell
   logs a `/said` RoomEvent when the character starts to speak. When no synthesiser is
   installed the host still answers with timing and no sound (the silent end of the
   `flite`, `say`, silent chain in `host/src/speech.rs`), so the mouth moves; if the
   service itself answers `/unavailable` the text is shown alone.
10. The final speech part (`/done true`) clears the floor and starts the actor's
    cooldown. A promise in a reply of the model was written to memory when the reply came,
    if the persona's `/policy /remember` has `/promise`.
11. `/agent-chain-max` bounds character-to-character replies with no human event between
    them (default 2).

Gameplay never waits on steps 5 to 9: they are all asynchronous requests, and the match
continues to accept commands throughout.

## 5. Domain model mapped to concrete names

INIT section 4 names proposals. The contracts fix them as follows.

| INIT term | Concrete form | Where |
|---|---|---|
| GameDefinition | A stateless object answering `/meta /new-state /current /actors /legal /chance-outcomes /apply /clone /observe /terminal? /returns /describe-action /describe /evaluate`; left in `/GameDefinition` by a game package's entry file | pkboardgame §2 |
| GameInstance | An instance of class `Match`: `/id`, state, `/version`, `/log`, `/seats`, PRNG; `/snapshot`, `/restore`, `/replay` | pkboardgame §3 |
| Game state | Plain-data dict with `/schema` and `/game`; backgammon's schema v1 | pkboardgame §1, §6 |
| GamePresentation | Object from the package's `/presentation` factory: `/attach /sync /on-event /busy? /detach`; themes are dicts the game package keeps by name | pkboardgame §5 |
| GameStrategy | Object answering `/choose` (`observation legal context -- action`); registered as `<< /id /name /games /levels /make >>` | pkboardgame §4 |
| Participant | `<< /id /kind /human\|/character\|/bot /name >>`; seats and spectators are in the room's `/seating` and `/spectators`, not on the participant | social §6 |
| PersonaDefinition | Dict left in `/PersonaDefinition` by `personas/<id>/persona.ps`, plus `[persona]` in the manifest (avatar, style, voice, roles) | social §1 |
| CharacterInstance | Plain data under storage ns `characters`: `/id /persona /persona-version /memory-ns /relationships /stats` | social §2 |
| Actor (live embodiment; not in INIT's list) | Class `Actor`: `/tick /cue /perform /look-at /speak /halt /pose` | social §3 |
| Room | RoomDefinition (package, `/RoomDefinition`: `/id /name /layout /draw /board-theme`) and RoomInstance (plain data, storage ns `rooms`) | social §6 |
| Session | Transient `<< /participant /room /since >>` | social §6 |
| Activity | `/lobby`, `/match` or `/conversation`; not implemented (#90) | social §6 |
| Catalog | `config /catalog`: array of manifest dicts; kernel `gd-manifests`, `gd-manifest`, `gd-package`; service `catalog rescan`; `gdhost catalog [query...]` | runtime §3, §7, §10 |
| Package | A directory with `manifest.toml`; kinds `app game persona room theme policy` | runtime §7 |
| GameEvent | Plain-data dict with `/type`, returned by `/apply`; semantic, never authoritative | pkboardgame §1, §6 |
| RoomEvent | `<< /seq /room /at /actor /type /visibility /correlation … >>` appended to log `room:<id>`; GameEvents wrapped as `/type /game`; social events `/deterministic false` | social §6 |
| Command (INIT section 9) | `<< /by /action /expect /key >>` to `Match /submit` | pkboardgame §3 |
| Observation | Result of `/observe` for a seat or `/spectator`; `/public` true when equal to the spectator view | pkboardgame §2 |
| Memory record | `<< /id /owner /kind /subject /text /data /importance /visibility /provenance /created >>` | social §5 |
| Director policy | `/DirectorPolicy` dict of budgets and optional overrides, from `policies/<id>/` | social §4 |

Generality (INIT section 4: do not assume two players, perfect information, alternating
turns, rectangular boards): `/current` may return a seat, `/chance`, `/simultaneous` or
`/terminal`; `/actors` returns several seats for simultaneous moves; `/observe` takes a
viewer; `/meta /capabilities` lists `/chance /hidden /teams /simultaneous`. Checkers
(no chance) and dominoes (two or four seats, teams, hidden hands) were written without changing
the contract; what they had to work around is in pkboardgame §7.

## 6. Layer model

See [ADR 0005](../decisions/0005-layered-rendering.md) and runtime §8.

| Layer (back to front) | Content | Typical damage |
|---|---|---|
| `/room` | Static room art from RoomDefinition `/draw` | On entering a room |
| `/board-bg` | The board's static art | When a board is set up or taken away |
| `/board` | Pieces, dice, cube, highlights | During piece and dice animation; on selection |
| `/actors` | All avatars (`Avatar draw` with each actor's pose) | When a pose changes beyond the threshold: blinks, speech, gestures |
| `/ui` | Buttons, transcript, input, overlays | On input and new text |

Hit testing and event routing are done in PostScript by the canvas tree and do not
depend on layers. How canvases are assigned to layers (one tree with per-layer painting,
or one root per layer) is the application shell's choice and is not specified in
contract v1. The host composites the buffers after repainting the damaged ones.

## 7. Persistence

See [ADR 0007](../decisions/0007-persistence.md).

| Data | Form | Store | Written (contract source) |
|---|---|---|---|
| Application snapshot | Dict from `gd-save`, `/schema` | SQLite as JSON; returned as `config /snapshot` | When the host calls `gd-save`: every 30 s in the window, on `gd.quit` and when the window is closed (runtime §2). A match in progress has its `/table` beside it: events not yet shown, the running animation, strategy states |
| RoomInstance | Plain data incl. `/active-match` (a Match snapshot) | `storage` ns `rooms` | On entering and leaving a room, and in every `gd-save` |
| Room log | RoomEvents | `storage` log `room:<id>` | Appended per event (social §6) |
| CharacterInstance | Plain data | `storage` ns `characters` | When the character is made and after a match |
| Memories | Records | `memory` service (SQLite + FTS) | When persona `/policy /remember` says so; `/match-result` after every game (social §5) |
| Match log | Entries with recorded chance | Inside the Match snapshot | Per applied action (pkboardgame §3) |

Restore: the host hands the last snapshot to `gd-init`; the shell re-enters the room,
loads packages at their recorded ids, calls `Match /restore`, and the presentation's
`/sync` sets the picture with no animation. Verification available at any time:
`Match /replay` must equal the stored state.

A match in progress is stored twice, in the snapshot and in the room's `/active-match`. The
later one goes on; when neither is later, the snapshot does, because only it has the table.
The rule is written down in `app.ps` ("which match goes on").

## 8. Multiplayer design

INIT section 9: design it into the schemas, implement local play first.

### Design

- **One authority per room.** It owns each `Match` and the room log. Clients (local
  shell, remote humans, agents, character strategies) submit **intents**; only the
  authority validates and applies actions and draws or records chance outcomes.
- **Ordered commands with idempotency and expected version.** A command is
  `<< /by /action /expect /key >>`. The authority applies commands one at a time. A
  repeated `/key` returns the first result and applies nothing. A command whose
  `/expect` is not the current version is refused with `/stale`: this resolves
  conflicting moves (the first wins, the second resubmits against the new version).
- **Ordered events.** Each applied action has `/seq`; RoomEvents have their own `/seq`
  per room. A client that sees a gap asks for the missing range or a fresh snapshot.
- **Per-player observations.** A client never receives the state. It receives
  `/observe` for its participant id (unknown ids get the spectator view) and
  `/legal-for`. Hidden information stays on the authority.
- **Presence, chat and game are three streams.** Game: the Match log (deterministic).
  Chat and other social events: RoomEvents with `/deterministic false`. Presence:
  sessions (`<< /participant /room /since >>`), transient, never in the game log.
- **Reconnect.** A returning client presents its last seen `/seq`; the authority sends
  the entries after it (as observations and events for that viewer) or a snapshot-derived
  observation if the gap is too large. An interrupted match is the RoomInstance's
  `/active-match`; nothing is lost by a client leaving.
- **No consensus, no peer-to-peer replication.** If the authority is unreachable the
  match is read-only for everyone else.

```
 client A (seat 0)          authority (room host)             client B (spectator)
   │  command{by,action,expect=41,key=k1}  │                          │
   ├──────────────────────────────────────▶│ validate, apply, seq=42  │
   │◀── result{ok,version=42,events} ──────┤── observation(spectator),│
   │                                       │   events seq=42 ────────▶│
   │  (retry) command{…,key=k1}            │                          │
   ├──────────────────────────────────────▶│ duplicate: first result  │
   │◀── result{ok,version=42,duplicate} ───┤                          │
   │  command{expect=41,key=k2}            │                          │
   ├──────────────────────────────────────▶│ refuse                   │
   │◀── result{ok=false,error=/stale,42} ──┤                          │
```

### What exists in the contracts today, and what is design only

| Element | In contract v1 | Design only (no contract text, no code) |
|---|---|---|
| Authority object | `Match` (pkboardgame §3), in the same interpreter as the clients | A separate authority process; a wire protocol |
| Command with `/by /action /expect /key` | Yes: `/submit` | |
| Errors `/not-seated /not-your-turn /illegal /stale /terminal /not-chance` | Yes | A reused `/key` with a **different** action: v1 returns the first result and applies nothing; the Commons draft calls that case `conflict`. Which rule a remote authority uses is undecided (GD-43) |
| Duplicate key returns first result | Yes (`/duplicate true`) | Key retention limit and expiry |
| Versions and log `/seq` | Yes | Range requests over a transport |
| Per-participant observation | Yes: `Match /observe`, `/legal-for`; definition `/observe` | Delivery of observations instead of state to a remote client |
| Chance drawn and recorded by the authority | Yes: `/advance-chance`, log entries, PRNG in snapshot | |
| Participant identity | Ids are strings; `/seat` binds one to a seat; **`/by` is trusted** | Authenticated identity; actor derived from the session |
| Room membership and permissions | Fields in RoomInstance (`/members`, `/permissions`), social §6 | Enforcement of `/permissions` on commands; invitations |
| RoomEvent with `/seq /actor /visibility /correlation` | Yes, appended to a storage log | Delivery to remote members filtered by `/visibility` |
| Presence | Session dict shape (social §6) | Any presence protocol |
| Chat separate from game | Yes by schema (`/said` RoomEvents vs Match log) | Remote delivery |
| Reconnect | Snapshot and log make it possible | The protocol and its tests |
| Asynchronous participation, spectators over a network, broadcast | Spectator view exists (`/observe /spectator`) | Everything else |

Local play uses exactly the left column: the shell is a client of an in-process
authority. Moving the authority out of process (M6) must not change the left column;
the open points are listed as GD-43 in [../roadmap/issues.md](../roadmap/issues.md). The
later mapping of authority and transport to Agora is in
[AGORA-MIGRATION.md](AGORA-MIGRATION.md) (boundary B2).

## 9. Hosts

| Host | Operators | Services | Use |
|---|---|---|---|
| `gdhost run` | native | live adapters | The product |
| `gdhost shot`, `gdhost script`, `gdhost bench` | native | deterministic fakes unless `--live-services` | Headless tests, screenshots, frame times (runtime §10) |
| plain `pscat --headless` | PostScript stand-ins (`sdk/base.ps`) | every request answers `/unavailable` on the next tick | Unit tests of rules, kernel, director, actor |
| psanim 0.3.0 | PostScript stand-ins | as plain `pscat` | Gallery films, replays ([ADR 0002](../decisions/0002-live-host-embeds-pscat.md)) |
