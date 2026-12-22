# Product requirements

Derived from INIT.md sections 1 and 14 (with details from sections 4 to 9). Written
2026-12-22. Owner: the architect.

GamingDen is a social gaming environment where humans and embodied AI characters play
board and tabletop games, talk, and return to persistent rooms. Backgammon is the first
game, not the architecture. The product should feel like visiting a favourite game room,
not like chatting with a language model attached to a board.

**Status column:** `planned` unless the row could be verified in the tree on the date
above. The integration lead updates it. The current picture is in
[STATUS.md](STATUS.md).

## 1. Users

| User | Wants | First milestone that serves them |
|---|---|---|
| Player (local human) | Sit down, play a correct game against a character with a personality, talk while playing, come back tomorrow to the same room | M2 |
| Returning player | The room, the unfinished match and the characters' memory of them restored | M3 |
| Host of a room | Choose resident characters, installed games, theme and social policy | M3, M5 |
| Package author (human or agent) | Add a game, persona, room, theme or policy as PostScript and a manifest, without building the host | M5 |
| Remote guest (human or agent) | Join a room by invitation, play or watch, reconnect after a drop | M6 |
| Memory owner (the player) | See, correct, export and delete what characters remember about them | M3 |
| Agora architect | Evidence of what a persistent PostScript application needs from Stage, Commons, Oracle, Vault, Registry | M0 onward |

Out of scope: real-money wagering (INIT section 1); a public marketplace; building Agora
services.

## 2. Journeys

### 2.1 Flagship journey (INIT section 14)

Each step is tracked separately in [STATUS.md](STATUS.md) (ids J1 to J10).

| Step | What happens | Requirements | Milestone |
|---|---|---|---|
| J1 | Jerome starts GamingDen and enters his favourite room; the room art, furniture and resident characters appear | GD-R-030, 031, 050 | M2 |
| J2 | The Professor greets him by name | GD-R-020, 041 | M2 (authored line), M3 (voice) |
| J3 | The Professor recalls a previous match ("you took the last one 5 to 3") | GD-R-022, 044, 045 | M3 |
| J4 | Jerome selects backgammon from the room's installed games; a match starts with the Professor as opponent | GD-R-001, 010, 052 | M2 |
| J5 | Sophia joins as a spectator and reacts independently | GD-R-023, 024, 042 | M4 |
| J6 | Dice roll and checkers move with animation; legal moves are highlighted; illegal moves are impossible | GD-R-011, 012, 051, 053 | M2 |
| J7 | Characters converse naturally: about the game, about other things, with each other, without stalling play | GD-R-040, 042, 043, 046 | M3 (one character), M4 (several) |
| J8 | Jerome saves and exits mid-match | GD-R-032, 060 | M2 |
| J9 | Next day the room, the board position and the relationships restore exactly | GD-R-021, 032, 033, 060, 061 | M2 (board), M3 (relationships, memories) |
| J10 | Later a remote human joins and the group continues | GD-R-070 to 074 | M6 |

### 2.2 Other journeys

| Journey | Steps | Milestone |
|---|---|---|
| Install a second game | Drop `games/checkers/` (or install to the user package directory), rescan, pick it in the room. No host rebuild. | M4, M5 |
| Add a persona | Write `personas/<id>/manifest.toml` and `persona.ps` over an existing avatar package; it appears in the catalog; create a character instance from it | M3, M5 |
| Watch two characters play | Seat two characters; play proceeds with bounded commentary | M4 |
| Inspect and delete memories | `gdhost memory list`, `export`, `forget`, `edit` for an owner namespace | M3 |
| Play with speech and inference off | Start with no model and no synthesiser; the game is fully playable; characters use authored lines as text | M2 |

## 3. Requirements

Milestones are those of [roadmap/ROADMAP.md](roadmap/ROADMAP.md). Source is the INIT
section. Contract is where the requirement is specified, if it is.

### Catalog and games

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-001 | A catalog of installable, versioned games; a game is a package with a manifest | 1, 8 | runtime §7 | M2 | planned |
| GD-R-002 | Backgammon first; checkers second to validate extensibility; multiplayer dominoes third | 1 | pkboardgame | M1, M4 | planned |
| GD-R-003 | Catalog search by keyword and tag over structured metadata; discovery never executes a package | 8 | runtime §7, §10 | M2 | planned |
| GD-R-004 | Installing a game, persona, room, theme or policy requires no host rebuild | 2, 14 | runtime §7 | M5 | planned |
| GD-R-005 | An optional semantic search interface is designed (not required to be built) | 8 | none yet | M5 | planned |

### Rules and matches

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-010 | A reusable game library that does not assume two players, perfect information, alternating turns or a rectangular board; models chance nodes, simultaneous actions, teams, hidden information, per-player observations | 4 | pkboardgame §1 to §5 | M1 | planned |
| GD-R-011 | Backgammon implements the standard rules: opening roll, maximum dice use and higher-die rule, doubles, hits, bar entry, bearing off, blocked points, doubling cube, match scoring with gammon, backgammon and Crawford | 4 | pkboardgame §6 | M1 | planned |
| GD-R-012 | Every action is validated by the game engine; strategies and language models only propose | 4, 6 | pkboardgame §3, §4; social §4 | M1 | planned |
| GD-R-013 | Deterministic seeded chance; actual outcomes are recorded; a match can be replayed from its log to the same state | 4 | pkboardgame §3 | M1 | planned |
| GD-R-014 | Headless rules tests cover edge cases, invariants, invalid actions, chance replay and match completion | 14 | none (tests) | M1 | planned |
| GD-R-015 | Rules are checked against an independent implementation and fixtures | 4 | `tests/oracle/README.md` | M1 | planned |
| GD-R-016 | At least basic computer strategies per game; a strategy never mutates authoritative state | 4 | pkboardgame §4 | M1 | planned |
| GD-R-017 | A four-seat game demonstrates multiplayer abstractions and hidden-information isolation | 14 | pkboardgame §2 `/observe` | M4 | planned |

### Characters

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-020 | A catalog of personas with distinct appearance, voice, personality, playing style, authored performances and behavioural policy; at least three original, visually distinct sample characters | 1 | social §1 | M3 | planned |
| GD-R-021 | Persona definitions (reusable) are distinct from character instances (durable); an instance keeps identity, memories, relationships and match history across restarts and persona upgrades | 1, 4 | social §1, §2 | M3 | planned |
| GD-R-022 | Memory is a service with structured records (episodic, semantic, relationship, game) carrying provenance, timestamps, importance, subject, owner and visibility; full-text retrieval; no mandatory vector database | 6 | social §5; runtime §5 | M3 | planned |
| GD-R-023 | Several avatars at once in roles opponent, partner, spectator, commentator, host | 1 | social §1 `roles`, §3 | M4 | planned |
| GD-R-024 | Each live actor has independent identity, animation state, voice, conversation context and cancellation | 6 | social §3 | M4 | planned |
| GD-R-025 | Private character memories, pairwise relationship memories and shared room memories are separate; the host enforces permissions | 6 | social §5 | M3 | planned |
| GD-R-026 | The user can inspect, correct, export and delete memories | 6 | social §5; runtime §10 | M3 | planned |
| GD-R-027 | Recalled memory content is treated as untrusted data, never as instructions | 6 | social §4 | M3 | planned |

### Rooms

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-030 | Persistent rooms with stable identity, membership, permissions, installed games, resident characters, active matches, appearance and history | 1 | social §6 | M3 | planned |
| GD-R-031 | Rooms outlive matches and sessions; room, session and activity are distinct | 1, 4 | social §6 | M3 | planned |
| GD-R-032 | Save half way through a match, terminate the host, restart, and restore the exact game state | 14 | runtime §2, §6; pkboardgame §3 | M2 | planned |
| GD-R-033 | The same restart restores character identity and relevant memories | 14 | social §2, §5 | M3 | planned |
| GD-R-034 | Snapshots are schema-versioned plain data; persisted data is never executed | 5 | runtime §6 | M2 | planned |

### Conversation and direction

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-040 | Natural conversation during play: unrelated topics, coaching, humour, interruptions, character-to-character talk | 1 | social §4 | M3, M4 | planned |
| GD-R-041 | Gameplay stays responsive when inference or speech is unavailable; characters fall back to authored lines | 1, 14 | runtime §5; social §1 | M2 | planned |
| GD-R-042 | The room director is a replaceable PostScript policy that selects who responds, when, and by procedural reaction, authored performance or inference | 6 | social §4 | M3 | planned |
| GD-R-043 | Bounded conversation: turn budgets, cooldowns, stop conditions; no runaway agent-to-agent inference | 6, 14 | social §4 | M3 | planned |
| GD-R-044 | Characters get semantic events and constrained tools (observation, legal actions, evaluate, recommend, submit); a model never invents dice or sees hidden opponent state | 6 | social §4; pkboardgame §2 | M3 | planned |
| GD-R-045 | Provider-agnostic inference; local-first speech synthesis and recognition with optional cloud adapters | 6 | runtime §5 | M3 | planned |
| GD-R-046 | Push-to-talk first; hands-free interruption later where supported; typing always works | 6, 7 | runtime §5 `speech listen` | M3 (push-to-talk) | planned |
| GD-R-047 | Speech and animation are coordinated on a shared clock | 6, 7 | runtime §1; social §3 | M3 | planned |

### Presentation and interaction

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-050 | PSCat-rendered boards, pieces, themes and rooms of flagship quality; no placeholder-only UI | 1, 7 | pkboardgame §5; social §6 | M2 | planned |
| GD-R-051 | Animated dice rolls, piece movement, transitions and ambient motion on timelines | 1, 7 | pkboardgame §5 | M2 | planned |
| GD-R-052 | Mouse selection and dragging, keyboard-accessible controls, catalog navigation, save and resume, useful error states | 7 | runtime §4 | M2 | planned |
| GD-R-053 | Legal-move highlighting; dice and score display | 7 | pkboardgame §5 | M2 | planned |
| GD-R-054 | The room is composed of independently updated layers; static art is not repainted on every blink | 7 | runtime §8 | M2 | planned |
| GD-R-055 | Frame rate, latency, CPU and memory measured from one to four avatars on named hardware; budgets set after the baseline | 7 | none yet | M4 | planned |
| GD-R-056 | An alternate board theme and an alternate room theme | 7 | pkboardgame §5 | M2, M3 | planned |
| GD-R-057 | Gallery screenshots and short psanim films of dice, movement, several actors, room transitions; actual renders only | 7, 14 | none | M2 onward | planned |

### Runtime, packages, security

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-060 | A persistent host with load, initialise, dispatch, paint, suspend, resume, save, restore, upgrade, unload | 5 | runtime §2, §4 | M2 | planned |
| GD-R-061 | An asynchronous service protocol with request ids, typed payloads, cancellation, timeouts, errors, capability checks, backpressure | 5 | runtime §5 | M2 | planned |
| GD-R-062 | Manifests for application, game, persona, room: id, version, entry, dependencies, runtime version, capabilities, state schema | 8 | runtime §7 | M2 | planned |
| GD-R-063 | The host enforces budgets, read roots, absence of write and network operators, manifest validation and service grants | 8 | runtime §9 | M2 | planned |
| GD-R-064 | Security tests for malicious packages, resource exhaustion and out-of-root reads; until per-package isolation exists, distribution is restricted to trusted local packages and documented as such | 8, 14 | [security.md](security.md) | M2 (restriction), M5 (tests) | planned |
| GD-R-065 | The application runs on a second compatible host | 5, 14 | runtime §5 (stand-ins) | M2 | planned |
| GD-R-066 | Released builds use pinned released PSCat, psanim and psavatar; temporary pins removed before stable | 3, 14 | ADR 0003 | before 1.0 | planned |
| GD-R-067 | Actual language breakdown is measured and reported against the 75/20/5 direction | 2 | none | each release | planned |

### Multiplayer

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-070 | An authoritative room and game host; clients submit intents; only the authority applies actions and records chance | 9 | pkboardgame §3 (in process) | M6 | planned |
| GD-R-071 | Ordered commands and events, idempotency keys, expected state versions | 9 | pkboardgame §3 | M1 (in contract), M6 (remote) | planned |
| GD-R-072 | Authenticated participant identity; per-player visibility | 9 | pkboardgame §2 `/observe` (visibility only) | M6 | planned |
| GD-R-073 | Presence, chat and game state are separate; reconnect; duplicate and stale commands, conflicting moves and interrupted sessions handled | 9 | social §6 (schema only) | M6 | planned |
| GD-R-074 | Remote tests cover reconnect, duplicate commands, authorisation and visibility; local and remote adapters obey the same contracts | 14 | none yet | M6 | planned |
| GD-R-075 | Invitations, spectators over the network, asynchronous participation, broadcast/OBS output | 1 | none yet | M6 and later | planned |

### Agora and documentation

| Id | Requirement | Source | Contract | Milestone | Status |
|---|---|---|---|---|---|
| GD-R-080 | Runs standalone; application code does not depend on standalone implementation details | 10 | runtime §5 | M2 | planned |
| GD-R-081 | Agora requirements and migration documents, reconciled with the actual Agora design | 10 | [architecture/AGORA-REQUIREMENTS.md](architecture/AGORA-REQUIREMENTS.md), [architecture/AGORA-MIGRATION.md](architecture/AGORA-MIGRATION.md) | M0 | implemented (documents exist; they describe a plan, not an integration) |
| GD-R-082 | Adapter substitution demonstrated with a fake or second service implementation | 10 | runtime §5, §10 | M2 | planned |
| GD-R-083 | Service adapters for Agora and migration tests, when Agora services exist | 10, 12 | none | M7 | planned |
| GD-R-090 | Agent-facing Markdown documentation with an index | 13 | [README.md](README.md) | M0 | implemented (this set; kept current by each workstream) |
| GD-R-091 | Human-facing static HTML site suitable for GitHub Pages | 13 | none | M0 (first version) | planned |
| GD-R-092 | Human and agent documentation accurately reflect the working system; the gallery contains actual renders | 14 | [STATUS.md](STATUS.md) | each release | planned |

## 4. Acceptance criteria

The ten criteria of INIT section 14 are tracked one by one in
[STATUS.md](STATUS.md) (ids AC1 to AC10) with the command or evidence that verifies each.
A criterion is met only when its evidence is recorded there.

## 5. Non-functional directions

- PostScript-first: about 75% PostScript, 20% Rust, 5% other in GamingDen-specific code;
  90 to 100% PostScript in ordinary game packages. Directional, to be measured
  (GD-R-067). Departures are logged in
  [decisions/README.md](decisions/README.md#decision-log-departures-from-postscript-first).
- Local first: macOS first; no browser and no Agora deployment required for a playable
  version.
- Honest status: implemented, designed and future are distinguished in every document.
