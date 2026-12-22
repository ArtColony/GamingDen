# GamingDen — INIT.md

## Mission and operating instructions for Fable

You are the principal architect, technical lead and integration owner for GamingDen, a new ArtColony project in the PSCatLabs ecosystem. Establish the design, then implement a working product through coordinated subagents. Do not stop at a proposal or a collection of disconnected demos. Use GamingDen to discover and validate the application programming model for Agora, the envisioned distributed, agent-oriented successor to NeWS and HyperCard.

GamingDen is a social gaming environment where humans and embodied AI characters play board and tabletop games, converse naturally, and return to persistent shared spaces. Backgammon is the flagship game, not the architecture. The product should feel like visiting a favorite game room, not chatting with an LLM attached to a board.

## 1. Product requirements

- A catalog of installable, versioned games; backgammon first, checkers second to validate extensibility, then multiplayer dominoes. Chess, cribbage, mahjong and other tabletop games are future candidates.
- A catalog of personas with distinctive appearance, voice, personality, playing style, authored performances and behavioral policies. Provide at least three original, visually distinctive sample characters.
- Distinguish reusable persona definitions from persistent character instances. Characters retain identity, memories, relationships and match history across restarts and persona upgrades.
- Multiple simultaneous psavatars, including opponents, partners, spectators, commentators and hosts. Support human-versus-AI, AI-versus-AI, local multiplayer and eventually remote humans and agents.
- Persistent rooms with stable identity, membership, permissions, installed games, resident characters, active matches, appearance and history. Rooms outlive individual matches and sessions.
- Natural conversation during gameplay, including unrelated topics, coaching, humor, interruptions and character-to-character interaction. Gameplay must remain responsive when inference or speech is unavailable.
- Attractive PSCat-rendered boards, themes, pieces and rooms; psanim dice rolls, piece movement, transitions and ambient animation; expressive psavatar characters. No placeholder-only UI as the flagship demo.
- Eventually support remote invitations, spectators, asynchronous participation and broadcast/OBS integration (the earlier “Backgammon with the Machine” concept). No real-money wagering is required.

## 2. Non-negotiable architectural direction: PostScript first

GamingDen is a downloadable PostScript application on a reusable native runtime, not a bespoke Rust application with PostScript graphics. Aim for roughly 75% PostScript, 20% Rust and 5% configuration/other code in GamingDen-specific implementation, and 90–100% PostScript in ordinary game packages. These are directional targets, not measured estimates or quotas; report actual language breakdown and justify exceptions.

Implement rules, legal actions, scoring, state transitions, ordinary strategies, rendering, UI controllers, room policies, character behavior, animation choreography and social orchestration in PostScript wherever practical. Use Rust for host mechanisms: interpreter execution, sandboxing, resource limits, durable storage, transport, audio devices, inference adapters and performance-critical primitives. Optional Rust/WASM strategy engines are acceptable behind stable contracts after profiling. Python or Swift adapters are acceptable only where justified; do not introduce a second application language by default.

Installing a new game, persona, theme, room or social policy must not require recompiling the host. Prefer existing PSCat OOP, protocols, canvas, events and timeline facilities; reuse psanim and psavatar rather than recreating them. Keep standard PostScript logic portable where possible and explicitly declare required extensions. Document every new native operator and why existing PostScript cannot reasonably supply it.

## 3. First action: audit actual upstream capabilities and releases

Inspect the local ArtColony layout, repository instructions, skills, SDLC conventions, current tags, main branches, open issues/PRs and in-flight work in:

- https://github.com/PSCatLabs/pscat — interpreter, OOP, canvases, events, timelines; inspect docs/guides/canvas.md and events.md.
- https://github.com/PSCatLabs/psanim — stateful animation, native/WASM hosts, external events, pkpachinko as a precedent; inspect skills/psanim/references/pachinko.md and docs/roadmap.md.
- https://github.com/PSCatLabs/psavatar — character packages, catalogs, speech, inference and performance; inspect docs/architecture.md and docs/agora-integration.md.
- https://github.com/PSCatLabs/Agora — architecture, service boundaries, INIT files, source PRs and existing human-facing documentation.

Earlier discussions referenced PSCat 0.8.0 and psanim 0.3.0; these are historical baselines, not mandated pins. Determine the latest compatible released versions of all three libraries, including psavatar. Use released versions by default. Verify features with small executable probes, not README claims alone. Distinguish released, main-only, in-flight, absent and unverified capabilities in a compatibility matrix. Record exact tags, commits, test commands and results.

If a feature, bug fix or compatibility change is needed in PSCat, psanim or psavatar, create an upstream issue, implement it through that repository's normal SDLC, review and test it, and cut a new appropriately versioned release with changelog and migration notes. Do not silently depend on main, unpublished local patches or floating git dependencies in a GamingDen release. Coordinate with concurrent work; do not overwrite unrelated changes or publish a release containing unreviewed work. Pin the resulting released version and update the compatibility matrix. If release permissions or CI block publication, document the blocker and do not claim a release exists. Temporary development pins must be explicit and removed before stable release. Avoid unnecessary upstream releases if existing releases suffice.

Likely gaps to investigate (hypotheses, not established facts):

| Project | Investigate |
|---|---|
| PSCat | Persistent application lifecycle, input routing, focus/drag capture, widget toolkit, serialization, async service bridge, sandbox and quotas, package dependencies, cached canvases |
| psanim | Independent live timelines, cancellation, shared clocks, multiple animated sources, audio synchronization, selective redraw, layer composition and performance |
| psavatar | Embeddable actors, multiple independent instances, persistent identity, memory integration, tool invocation, shared audio mixer, conversation concurrency, Stage/WASM compatibility |

Prior documentation review suggested PSCat's canvas/event work was newer than 0.8.0 and psavatar initially had a single active actor and bounded conversation history. Revalidate both; do not treat these as current facts.

## 4. Domain model and contracts

Define versioned schemas and PostScript protocols with explicit stack effects, ownership, lifecycle, error semantics and executable examples. Names below are proposals; align with existing ecosystem conventions.

- GameDefinition: metadata, variants, seat counts, capabilities, initial state, legal actions, transition, observation, chance, terminal state and scoring.
- GameInstance: stable ID, authoritative state, rules version, players, event sequence and match history.
- GamePresentation: rendering, layout, hit regions, themes and animation hooks, independent of rules.
- GameStrategy: consumes authorized observations and legal actions; returns a proposed action, never mutates authoritative state.
- Participant: human, character or conventional computer player; seats and spectator roles are separate from identity.
- PersonaDefinition / CharacterInstance: reusable package versus durable individual; voice, appearance, behavioral policy, relationships and memory namespace.
- Room / Session / Activity: persistent social space, transient connection/session and game or conversation activity respectively.
- Catalog / Package: discoverable, versioned game, persona, room or application with dependencies, capabilities, assets, licenses and compatibility metadata.
- RoomEvent / GameEvent: typed semantic events, sequence IDs, actor identity, correlation IDs and visibility.

Create a reusable PostScript board-game library (working name pkboardgame). Avoid assuming every game is two-player, perfect-information, alternating-turn or spatially rectangular. Model chance nodes, simultaneous actions where needed, teams, hidden information and player-specific observations. OpenSpiel is a useful conceptual reference, not a required dependency.

Backgammon must implement standard rules correctly: opening roll, legal dice use including maximum dice and higher-die rule, doubles, hits, bar entry, bearing off, blocked points, doubling cube and match scoring including gammon/backgammon and Crawford where applicable. Specify supported variants and test against authoritative rules and independent fixtures. Start with deterministic seeded random and basic strategies; record actual chance outcomes for replay. Keep animation and LLM output outside authoritative game transitions.

## 5. Application runtime and service boundary

Use a persistent interpreter or equivalent stateful host with lifecycle operations: load, initialize, dispatch, paint, suspend, resume, save, restore, upgrade and unload. Prefer bounded event handlers and message queues over inventing a multithreaded VM. Keep rendering nonblocking. Define a generic asynchronous service request/result protocol with request IDs, typed payloads, cancellation, timeouts, errors, capability checks and backpressure. Illustrative services: inference, speech, audio, storage, memory, compute, messaging, catalog discovery and display.

Persist explicit data dictionaries and schema-versioned snapshots rather than arbitrary interpreter heaps. Reload code from pinned packages. Define serialization of supported PostScript types, limits, migration and recovery semantics. Use an append-only event history plus snapshots where useful; distinguish deterministic game events from nondeterministic social events. Never execute persisted data as code.

Start with a local host on macOS, consistent with the psavatar prototype. Keep host interfaces portable; test a second compatible host or WASM when feasible. Do not require a browser or full Agora deployment for the first playable version.

## 6. Characters, memory and social orchestration

Each live actor needs independent identity, animation state, voice, conversation context and cancellation. The room director should be a PostScript policy, not a hardcoded Rust conversation loop. It selects who responds, when, and whether to use a procedural reaction, authored performance or LLM inference. Coordinate speech and animation on a shared clock; prevent unbounded agent-to-agent chatter with turn budgets, cooldowns and explicit stop conditions. Support push-to-talk initially, then hands-free interruption where supported.

Use provider-agnostic inference and local-first STT/TTS with optional cloud adapters, consistent with psavatar's earlier design. A character receives semantic events and constrained tools such as get_observation, get_legal_actions, evaluate_position, recommend_action and submit_action. The game engine validates every action. Never let the LLM invent dice outcomes or inspect hidden opponent state.

Memory is a reusable service, not an opaque prompt transcript. Start with SQLite or equivalent durable local storage and structured records/full-text retrieval. Model episodic, semantic, relationship and game memories with provenance, timestamps, importance, subject, owner and visibility. Character policies determine what to remember and retrieve; host enforces permissions. Provide user inspection, correction, export and deletion; separate private character memories, pairwise relationship memories and shared room memories. Treat recalled content as untrusted data, not instructions. Add semantic retrieval and consolidation behind the same interface when justified; no mandatory vector database in MVP.

## 7. Rendering, interaction and presentation

Compose a room from independently updated canvases: background, board, pieces, controls, avatars and conversation overlays. Use existing PSCat canvas/event mechanisms and psanim timelines. Establish a shared monotonic clock, independent actor animations, interruption and cancellation. Avoid repainting static artwork on every blink. Profile before optimizing; document frame rate, latency, CPU/memory and scaling from one to four avatars on named hardware. Establish measurable budgets after baseline measurements.

Support mouse selection and dragging, keyboard-accessible controls, legal-move highlighting, dice and score display, catalog navigation, save/resume and useful error states. Voice commands are an additional input path, not the only path. Make a polished flagship room and alternate board/room themes. Produce gallery screenshots and short psanim demonstrations of dice, movement, multiple actors and room transitions.

## 8. Packages, discovery and security

Define a portable application manifest with entry point, package ID/version, dependencies, supported runtime versions, capabilities, assets, state schema and migration hooks. Define equivalent manifests for games, personas and rooms. Catalogs should expose structured metadata and keyword/tag search initially; design an optional semantic search interface for the broader Agora marketplace (games, widgets, PostScript/paintkit libraries and skills). Do not load every package into agent context. Discovery must be separate from execution; installation and permissions are explicit.

Treat downloaded PostScript as untrusted executable code. Enforce filesystem/network/credential isolation, bounded CPU/memory/stack/output, service capability grants, package validation and cancellation in the host. Do not rely on cooperative PostScript policies for security. Define package integrity and provenance, path traversal protection, safe asset loading and dependency resolution. Test malicious packages and resource exhaustion. If a robust sandbox is not yet available, restrict the prototype to trusted local packages and clearly document that limitation; do not market it as safe for arbitrary downloads.

## 9. Multiplayer and persistent shared spaces

Design multiplayer into schemas from the beginning, but implement local play first. Use an authoritative room/game host, authenticated participant identity, ordered commands and events, idempotency keys, expected state versions, snapshots, reconnect and per-player visibility. Separate presence, chat and game state. Handle duplicate/stale commands, disconnects, conflicting moves and interrupted sessions. Remote clients submit intents; only the authority applies validated actions and records chance outcomes. Do not begin with distributed consensus or peer-to-peer replication. Later map room authority and transport to Agora and consider federation and asynchronous participation.

## 10. Agora migration plan — required deliverable

GamingDen must run standalone while Agora is under development, but its application code should not depend on standalone implementation details. Create docs/architecture/AGORA-REQUIREMENTS.md and docs/architecture/AGORA-MIGRATION.md. Read the actual Agora design and source PRs before assigning service names or responsibilities. The following mappings are hypotheses to reconcile with the current architecture:

| Local capability | Candidate Agora boundary |
|---|---|
| Application host, windows, canvases, remote display | Stage / execution runtime |
| Room identity, membership, presence and shared events | Commons and messaging services |
| Inference and model routing | Oracle |
| Durable state, assets and memory records | Vault and relevant memory services |
| Compute and optional WASM strategy workers | Kiln / dispatch facilities |
| Package catalogs and semantic discovery | Registry / marketplace |
| Authoring and distribution | Atelier and package tooling |

For each boundary document current local adapter, stable interface, target Agora service, missing capabilities, data/schema migration, identity and permission mapping, failure behavior, dependency order, compatibility tests and rollback. Classify requirements as already supported, extension needed or new service needed. Link concrete upstream issues. Provide a staged migration from standalone host to hybrid local/remote services to full Agora-hosted application, preserving package identity, character memories and saved games. Demonstrate adapter substitution with a fake or second service implementation before Agora is ready. Do not claim actual Agora integration until tested.

Relate GamingDen to the wider vision: Agora App Store, living/generative art discovery, persona marketplace, Muse appliances/magic mirrors, remote displays and social/educational/performance applications. Extract reusable capabilities only after validating them through concrete use cases; avoid building an entire distributed OS as a prerequisite.

## 11. SDLC and subagent execution

Use the established PSCat/psanim SDLC, including sdlcify/work-issue skills if present. Inspect actual conventions and adapt rather than inventing incompatible process. Fable owns the PRD, architecture, interface contracts, dependency graph, integration and release acceptance. Use subagents for implementation, testing, visual design, documentation and independent review. Do not delegate architecture to unrelated agents without common contracts.

Initial workstreams (parallelize after interface gates):

| Workstream | Deliverable |
|---|---|
| Audit | Released-version matrix, executable probes, upstream gap issues |
| Game SDK | PostScript protocols, headless harness, fixtures |
| Backgammon | Complete rules, strategies, deterministic replay |
| Presentation | Interactive board, animation, themes, gallery |
| Host/services | Lifecycle, async bridge, persistence, security |
| Avatar integration | Embeddable multi-actor runtime and shared audio |
| Social/memory | PostScript director, durable character identities and memory |
| Catalog/rooms | Installable packages, persistent rooms, navigation |
| QA | Independent rules review, integration, security, performance and visual tests |
| Documentation | Agent specs, human HTML, Agora migration and demos |

Use GitHub issues as the authoritative work ledger with acceptance criteria, dependencies, owner, affected repositories and test plan. Create isolated branches/worktrees; assign explicit file ownership and avoid conflicting changes. Each agent reports commits, tests, limitations and follow-up issues. Review PRs independently; run integration tests against pinned upstream releases. Maintain architecture decision records, release notes and an architecture drift check. Do not merge failing changes or silently weaken acceptance criteria. Keep working through milestones where possible; report genuine blockers rather than waiting for unnecessary approvals. Respect repository permissions and existing uncommitted work.

## 12. Proposed milestone sequence

1. **M0 — audit and contracts:** repository discovery, product PRD, compatibility probes, architecture, issues and first human-facing site. Establish a minimal runnable vertical slice early.
2. **M1 — headless game:** pure PostScript backgammon rules, strategies, tests and replay; no avatar dependency required.
3. **M2 — playable 0.1:** interactive PSCat board, psanim dice and movement, native host, one embedded psavatar opponent, basic catalog and saved match. A real user can complete a game.
4. **M3 — persistent characters:** persona catalog, multiple distinct personas, durable memory, room restore, voice and conversation tools.
5. **M4 — social gaming:** multiple simultaneous avatars, spectators, checkers and multiplayer dominoes, social director and performance measurements.
6. **M5 — portable packages:** install a game/persona/room without recompilation; validate sandbox and compatibility on another host where feasible.
7. **M6 — shared spaces:** remote human multiplayer, reconnect, invitations, permissions and asynchronous participation.
8. **M7 — Agora integration:** service adapters, migration tests and full Agora hosting when dependencies exist.

Milestones are proposed sequencing, not fixed release numbers or deadlines. Fable should estimate effort, identify critical path and refine release boundaries after audit. Do not defer all integration until the end. Produce useful incremental releases and demos.

## 13. Documentation for agents AND humans

Maintain two complementary documentation surfaces, both checked into the project and updated with implementation:

**Agent-facing Markdown:** INIT.md, AGENTS.md, CLAUDE.md (follow repo conventions), product PRD, architecture overview, ADRs, protocol/stack contracts, schemas, package SDK, service API, testing and release instructions, dependency matrix, issue map, roadmap, security model, memory/privacy design and Agora requirements/migration. Provide exact runnable commands, examples, paths and links to relevant upstream PRs/releases. Avoid giant duplicated context; use focused documents with an index.

**Human-facing HTML:** a polished, navigable static documentation site suitable for GitHub Pages, not merely raw Markdown rendered without design. Explain product vision, user journeys, architecture, component interactions, deep engineering details, PostScript-first rationale, package authoring, memory and multiplayer, current status, roadmap and migration to Agora. Include architecture diagrams, screenshots, code examples, galleries and short psanim explainer videos where useful. Distinguish actual screenshots from conceptual illustrations and implemented features from future work. Make the site responsive, accessible and locally previewable; publish via the repository's existing Pages workflow if authorized and configured, otherwise provide build/preview instructions and report the blocker. Keep agent and human docs synchronized using shared source data where practical.

## 14. Acceptance criteria and flagship demonstration

- Headless rules tests cover edge cases, invariants, invalid actions, chance replay and match completion.
- A human can play a complete backgammon match against a character with legal moves, animated dice/checkers, speech and meaningful reactions.
- A second game can be installed without changing Rust; new personas, rooms and social policies likewise require no native rebuild.
- Save halfway through a match, terminate the host, restart and restore exact game state, character identity and relevant memories.
- Multiple avatars can animate and react independently; speech/inference failures do not block gameplay; bounded conversation prevents runaway inference.
- A four-seat game demonstrates multiplayer abstractions and hidden-information isolation.
- Local and remote adapters obey the same contracts; remote tests cover reconnect, duplicate commands, authorization and visibility when implemented.
- Security tests enforce capabilities and quotas, or explicitly restrict distribution to trusted packages until those tests pass.
- Released builds use pinned released PSCat/psanim/psavatar versions, reproducible instructions and documented upstream changes.
- Human HTML and agent docs accurately reflect the working system; gallery includes actual rendered results.

Flagship journey: Jerome enters a favorite room; the Professor greets him and remembers a previous match; Jerome selects backgammon; Sophia joins as spectator; dice and pieces animate; characters converse naturally; Jerome saves and exits; next day the room, board and relationships restore. Later a remote human joins and the group continues. Deliver this incrementally and label which steps are actually implemented.

## 15. Suggested repository layout

Adapt to ArtColony conventions after inspection. Keep application-specific logic in PostScript and avoid a sprawling Rust workspace unless justified.

```text
GamingDen/
  INIT.md  AGENTS.md  CLAUDE.md  README.md
  manifest.toml  app.ps
  lib/                 # pkboardgame, room, catalog, social, memory interfaces
  games/backgammon/    # manifest, rules.ps, strategy.ps, board.ps, animation.ps, tests
  games/checkers/
  games/dominoes/
  personas/
  rooms/
  host/                # minimal reusable native host/adapters
  tests/               # PostScript, fixtures, integration, security, visual
  gallery/
  docs/                # agent-facing specifications and architecture
  site/                # human-facing HTML and assets
```

## 16. Start now

First inspect repositories and existing instructions, establish the compatibility matrix, write the initial PRD and architecture, and create the issue/dependency graph. Identify the smallest vertical slice that proves a PostScript game can run interactively with the existing released stack. Delegate implementation to subagents, integrate their work, and iterate through the milestones. Keep a decision log of assumptions and tradeoffs, especially any departure from PostScript-first design. Report actual tests, release tags, PRs, documentation locations, screenshots and unresolved blockers. The objective is a working GamingDen and a concrete, evidence-based path toward Agora, not just another architecture document.
