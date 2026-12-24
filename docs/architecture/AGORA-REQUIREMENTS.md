# Agora requirements: what GamingDen needs from each Agora boundary

Written 2026-12-22. Required by INIT.md section 10. Companion:
[AGORA-MIGRATION.md](AGORA-MIGRATION.md) (staging, data migration, rollback, adapter
substitution).

**No Agora integration exists.** GamingDen runs standalone. Agora is a design repository
with no running service (see "Sources"). Every classification below is a judgement
against design documents, not against code. Nothing in this file may be read as "GamingDen
works with Agora".

## Contents

1. [Sources and how to read the citations](#1-sources-and-how-to-read-the-citations)
2. [INIT's hypothesised mapping, reconciled](#2-inits-hypothesised-mapping-reconciled)
3. [Wire-level mapping: `gd.request` and Match against the Commons provider contract](#3-wire-level-mapping)
4. [Boundaries B1 to B7](#4-boundaries)
5. [Capabilities with no Agora owner](#5-capabilities-with-no-agora-owner)
6. [Requirement summary](#6-requirement-summary)
7. [Drafted upstream issues for Agora](#7-drafted-upstream-issues-for-agora-draft-not-filed)

## 1. Sources and how to read the citations

| Source | Revision | Nature |
|---|---|---|
| PSCatLabs/Agora `main` | `6f199f9` | Design proposal, "working names only" (`DESIGN.md` title block). 20 component folders, each a `DESIGN.md` plus an `INIT.md` that repeats it, 20 build briefs in `briefs/`. No source code for any service. |
| PSCatLabs/Agora PR #1 (open, unmerged) | `05d167f` | Independent architecture review (`reviews/2026-12-15-architecture-review.md`), findings F1 to F9, and one comment: a response by Codex that accepts most findings and amends some remedies. Both are **proposals about a proposal**. |
| GamingDen contracts | this tree | [runtime.md](../contracts/runtime.md), [pkboardgame.md](../contracts/pkboardgame.md), [social.md](../contracts/social.md). Normative for GamingDen 0.1. |

Citations are written `A:<file> §<heading>` for Agora main at `6f199f9`, `PR1:F<n>` for
a review finding and `PR1:response` for the Codex comment. Contract citations are
`runtime §5` and so on.

Agora main carries **two milestone vocabularies**. `A:ROADMAP.md` uses release letters A
to H; `A:README.md` calls that "the earlier sequence" and says the field guide has "a
revised milestone proposal based on review #1". The briefs use the revised names (`A`,
`M1 "The board stays up"`, `NeWS`, `M5`; `A:briefs/stage-brief.md §Integration context`).
This document names both where a dependency is stated: the letter from `ROADMAP.md` and,
where the briefs differ, the brief's name.

Classification vocabulary (INIT section 10):

- `already supported`: the Agora **design** as written covers the requirement. It is not
  running; "supported" means no design change is needed.
- `extension needed`: a named Agora component owns the area but its design does not cover
  the requirement.
- `new service needed`: no Agora component owns it.

## 2. INIT's hypothesised mapping, reconciled

| INIT section 10 hypothesis | What the Agora documents say | Verdict |
|---|---|---|
| Application host, windows, canvases, remote display → **Stage / execution runtime** | Stage is a "display server and window policy": it owns "display resources, surface handles, event routing, focus, placement and semantic inspection" (`A:stage/DESIGN.md §Ownership`). It is not an execution runtime: programs run in PSCat ("imaging engine", `A:README.md §Project directory`) and psanim ("clock and animation runtime"). "On macOS and a Linux desktop the system window manager retains authority" and "keep a compositor and a privileged policy interpreter optional" (`A:DESIGN.md §System map`). Remote and appliance display is **Muse**, which "consume[s] the same presentation contract as a desktop" (`A:muse/DESIGN.md §Ownership`). | **Differs.** The boundary is three components (Stage for presentation, PSCat/psanim for execution, Muse for appliances). No document describes how a program on a surface calls a provider. |
| Room identity, membership, presence, shared events → **Commons and messaging** | Commons owns "peer identity, membership, discovery, scoped grants, provider registration, resource resolution, lease lifecycle, events and audit" and keeps "large payloads, UI state and scheduling policy outside" (`A:commons/DESIGN.md §Ownership, §Boundary`). Membership there is membership of peers, not of a room. Post is "recipient-specific envelopes" with "no global chat history" (`A:commons-post/DESIGN.md §Ownership, §Boundary`). Speakeasy has "one signing publisher per feed" and defers "collaborative edits ... until a dataset needs multiple writers" (`A:DESIGN.md §One collection run, many readers`). | **Differs.** Commons gives identity, grants, discovery and an event channel (the Observation family, `A:PROTOCOL.md §Registration and calls`). Nothing in Agora is a room, presence or live chat. The authoritative room/game host is a new provider. |
| Inference and model routing → **Oracle** | "Expose model descriptions, streaming chat and embeddings with hard locality, retention and spend constraints" (`A:oracle/DESIGN.md §Ownership`). First built at release F (`A:ROADMAP.md §F`). Tools are not mentioned. | **Matches**, with gaps (tool definitions; late in the build order). Speech is not part of Oracle. |
| Durable state, assets, memory records → **Vault and relevant memory services** | "Vault stores bytes" (`A:vault/DESIGN.md §Boundary`): "a limited get, put, head, list and delete profile" with conditional writes and scoped prefix grants. There is **no memory service** anywhere in Agora, no full-text search and no append-only log. | **Partly.** Snapshots and blobs fit Vault. Memory is a new service. The game log needs an extension or an emulation over conditional writes. |
| Compute and optional WASM strategy workers → **Kiln / Dispatch** | Kiln: "run approved modules against declared inputs" with fuel, memory, time and output limits; "keep third-party modules disabled until isolation review" (`A:kiln/DESIGN.md §Ownership, §Boundary`). Dispatch is "an optional provider representing a pool"; "no mandatory proxy for direct resources" (`A:DESIGN.md §System map`, `A:dispatch/DESIGN.md §Boundary`). | **Matches the names**, but Kiln is a batch job contract (`submit`, `status`, `cancel`), not an interactive per-move call, and GamingDen has **no local compute adapter today** (runtime §5 lists no `compute` service; strategies run in the interpreter). |
| Package catalogs and semantic discovery → **Registry / marketplace** | Registry "resolve[s] versioned names to immutable bundles, provenance, permission requests, dependencies and compatibility ranges"; "No public marketplace required" (`A:agora-registry/DESIGN.md §Ownership, §Boundary`). It starts as "a local index and digest-pinned artifacts". No search, keyword or semantic, is described. | **Partly.** Distribution and install approval fit. A marketplace and semantic discovery are not in the Agora design. |
| Authoring and distribution → **Atelier and package tooling** | Atelier is "persistent application authoring": "inspect, propose, validate, commit and rollback" of revisions of a running application, and it keeps "executable bundle approval separate from data edits" (`A:atelier/DESIGN.md §Ownership, §Boundary`). Distribution of software is Registry; distribution of data is Speakeasy ("Registry distributes software. Speakeasy distributes subscribed data", `A:agora-registry/DESIGN.md §Boundary`). | **Differs.** Atelier is live editing, not package tooling. No Agora component owns "build a bundle from a package directory". |

Further facts that the hypothesis table did not anticipate:

- **Durable application identity has no settled owner.** `A:atelier/DESIGN.md §Ownership`
  persists application ids at release G. `PR1:F1` says no component owns a running
  application's identity before G and proposes a Stage-owned app record; `PR1:response`
  agrees. `A:briefs/stage-brief.md §First build` already describes that record ("install
  an owner-approved app record"), while `A:stage/DESIGN.md` does not. Treat it as
  unsettled.
- **The provider families do not cover storage, inference or messaging** (`PR1:F3`:
  Vault and Post fit none of the six families in `A:PROTOCOL.md`, Oracle fits partially).
  `PR1:response` asks for fake storage, messaging and streaming-inference conformance
  fixtures before the contract is called v1. GamingDen's service set (runtime §5) is
  exactly such a fixture set; see section 7, draft A-3.
- **Stage's isolation unit is the surface**, not the package: "two isolated live
  surfaces", "kill a runaway surface while the second keeps responding"
  (`A:stage/DESIGN.md §C, §Evidence required`); pscat is to "confine each surface to its
  own interpreter" (`A:briefs/pscat-brief.md §First build`). GamingDen 0.1 loads every
  package into one interpreter ([ADR 0006](../decisions/0006-trust-model.md)).

## 3. Wire-level mapping

How the GamingDen service protocol (runtime §5) and the Match authority (pkboardgame §3)
line up with the Commons provider contract draft 0.1 (`A:PROTOCOL.md`). This is the
mapping a future `agora` service adapter in the host would implement.

| GamingDen | Commons draft 0.1 | Note |
|---|---|---|
| `gd.request` dict `/service /op /payload` | `{"api":"commons/1","request":..,"method":..,"resource":..,"params":..}` | `/service` selects a provider kind; a `resource` handle has no counterpart yet (the app names services, not resources). |
| request id (int, host-assigned) | `request` (string, caller-assigned) | Adapter keeps the table. |
| `/timeout` ms, default 30000 | `deadlineMs` | Direct. |
| `limitcheck` at more than 32 in flight | `exhausted` ("bounded queues and return exhausted under pressure") | Direct. |
| errors `/timeout /cancelled /unavailable /denied /invalid /failed` | `denied, expired, stale_epoch, conflict, unsupported, offline, exhausted, integrity_failed, outcome_unknown` | `offline`, `unsupported` → `/unavailable`; `denied`, `expired` → `/denied`; `integrity_failed` → `/failed`. **No GamingDen code for `outcome_unknown`, `conflict` or `stale_epoch`.** Contract v1 has no service call with an external side effect that cannot be repeated, so none is needed yet; conditional writes to a shared store (B4) will need `conflict`. |
| `invalidaccess` when the service is not granted (manifest `requires.services`) | `grantRef` resolved by the session ("never accept a caller's assertion of its own identity") | GamingDen grants are per application, static, by service name. Agora grants are per principal, per resource, per action, with expiry (`A:DESIGN.md §Authority and failure` item 3). `extension needed` on the GamingDen side. |
| `/Service` event with `/final false` parts | Oracle `chunk(seq, text)*` (`A:briefs/oracle-brief.md`); Observation family events with cursor | Streaming is not in the six families (`PR1:F3`). |
| `gd.cancel` | Execution family `cancel` | Direct for Execution; unspecified for other families. |
| Match `/submit` `/key` | `idempotencyKey` | Same intent, one difference. pkboardgame §3: "a repeated `/key` returns the first result again (`/duplicate true`) and applies nothing", whatever the action (the implementation checks the key before anything else). Commons: "an identical key with a different payload is a conflict". Open question for the architect: keep v1's rule or adopt `conflict` for a remote authority (GD-43). |
| Match `/submit` `/expect` version, error `/stale` | Presentation family "enforce expected revision"; Atelier `commit(expected:4) → revision 5 \| conflict` | Same pattern. |
| Match `/submit` `/by participant-id` | principal derived from the authenticated session | **Mismatch by design for local play.** The local Match trusts `/by`. A remote authority must derive it from the session and ignore the field. |
| Match log `/seq`, RoomEvent `/seq` | Observation "event ID, resource ID and cursor. Deduplicate and resync on gaps" | Direct. |
| `gd-save` snapshot with `/schema` | psanim resume `{program_digest, schema, tick, last_seq, seed, state}` (`A:briefs/psanim-brief.md`) | Compatible shape. GamingDen snapshots carry no program digest; package versions are in the snapshot instead. |

## 4. Boundaries

Each boundary lists: the local adapter that exists in the GamingDen design (gdhost
service or operator), the stable interface (contract section) application code is written
against, the target Agora component, requirements with classification, identity and
permission mapping, and failure behaviour. Data migration, dependency order, compatibility
tests and rollback are in [AGORA-MIGRATION.md](AGORA-MIGRATION.md) section 4 under the
same boundary numbers.

### B1. Application host, windows, canvases, remote display

- **Local adapter:** `gdhost` itself: one persistent PSCat 0.8.0 interpreter
  ([ADR 0002](../decisions/0002-live-host-embeds-pscat.md)), a winit/softbuffer window,
  per-layer pixel buffers ([ADR 0005](../decisions/0005-layered-rendering.md)), operators
  `gd.damage`, `gd.log`, `gd.quit`.
- **Stable interface:** runtime §1 (stage units, time), §2 (lifecycle procedures), §4
  (events), §8 (layers), §9 (budgets).
- **Target:** Stage for presentation and input; PSCat for execution; Muse for a dedicated
  display. Stage's first interface is `present / update / inspect / close`
  (`A:briefs/stage-brief.md §Proposed interface`).

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-01 | Present one application view on a display; the host may refuse or change geometry | already supported | `A:stage/DESIGN.md §Ownership`; Presentation family in `A:PROTOCOL.md`. GamingDen draws in a fixed 1280 x 800 stage and lets the host scale (runtime §1), so host-chosen geometry is acceptable. |
| AG-02 | The application outlives the view and the installing session (room and match stay installed when the window closes) | extension needed | `A:stage/DESIGN.md §D` "support an independent application lifetime" names it; ownership of the durable record is unsettled (`PR1:F1`, `A:briefs/stage-brief.md`). |
| AG-03 | A host call that runs PostScript and **keeps** the state it changes, plus a separate pure paint call | extension needed | `A:briefs/pscat-brief.md` lists `apply_event(surface, event, budget)` as "later"; `A:ROADMAP.md §C` budgets "needed stateful host hooks". GamingDen already does this on the released pscat 0.8.0 with `run_source` and `redraw_named` (ADR 0002): evidence the Agora pscat line can be smaller than budgeted. |
| AG-04 | Structured (dictionary) events into the program: pointer, key with text, tick, lifecycle, service results | extension needed | `A:ROADMAP.md §C` psanim: "add a data-only event payload path if missing"; pscat epic #1813 item 2.2. |
| AG-05 | Keyboard focus and text input routed to one surface | already supported | `A:stage/DESIGN.md §C` "local focus"; "reject foreign focus and capture". |
| AG-06 | A program on a surface can start an asynchronous, cancellable, capability-checked call to a provider and receive the result as an event | extension needed | No Agora document describes it. `A:agora-sdk/DESIGN.md` covers Rust and Python clients only. This is the `gd.request` bridge; see draft A-2. |
| AG-07 | Several independently repainted layers composited by the host | extension needed | `A:DESIGN.md §System map` keeps a compositor optional "until a second backend justifies" it. GamingDen can fall back to one layer (repaint everything) at a measured cost. |
| AG-08 | Step, time and memory budgets per call; a runaway application is cut off without taking the host down | already supported | `A:stage/DESIGN.md §Evidence required`; `A:briefs/pscat-brief.md §Recovery`. |
| AG-09 | Isolation **between packages of one application** (a game package cannot read a persona's dictionaries) | extension needed | Agora isolates surfaces, not packages inside a surface. See [security.md](../security.md) and draft A-6. |
| AG-10 | A 30 Hz tick on a monotonic clock, and speech audio position on the same clock | extension needed | psanim owns the clock (`A:psanim/DESIGN.md`); no audio clock in Stage. psanim PR #718 (audio-driven clock) is in flight upstream. |
| AG-11 | The same view on a remote or appliance display with interactive latency (drag a checker) | already supported (the presentation contract; latency is unmeasured on both sides) | `A:muse/DESIGN.md §Ownership`; `A:DESIGN.md §System map`: "measure the difference between local and remote policy with a drag and a burst of updates". |
| AG-12 | Semantic inspection of a view by an agent (labels, actions) | already supported | Stage `inspect(view_id) → {app_rev, edition, labels, actions}`. GamingDen must supply the labels: a GamingDen work item, not an Agora gap. |

- **Identity and permissions:** today the window belongs to the local user and there is
  one principal. Under Stage the application has its own grant, checked "before boot,
  attach and local policy changes" (`A:briefs/stage-brief.md §Recovery`); the installing
  session is separate from the application's lifetime (`PR1:response` F1).
- **Failure behaviour:** today an error escaping `gd-dispatch` or `gd-paint` is logged,
  stacks are cleared and the app continues; three paint failures show a host error screen
  (runtime §2). Under Stage, a killed surface must restart from the last snapshot
  (`gd-save` dict handed to `gd-init`), which the contract already supports.

### B2. Room identity, membership, presence, shared events

- **Local adapter:** none in the host. Rooms are PostScript (`sdk/room.ps`) over the
  `storage` service: RoomInstance under namespace `rooms`, RoomEvents appended to log
  `room:<id>` (social §6). The game authority is class `Match` in the same interpreter
  (pkboardgame §3). There is no network transport.
- **Stable interface:** pkboardgame §3 (Match: `/submit` with `/by /action /expect /key`,
  `/observe` by participant, `/snapshot`, `/replay`); social §6 (RoomInstance, Session,
  Activity, RoomEvent, Participant).
- **Target:** Commons for identity, pairing, grants and the event channel. A **room
  authority provider** (new) for everything else. Post for invitations to absent people.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-20 | Authenticated participant identity for humans and agents | already supported | `A:DESIGN.md §Authority and failure` item 1: "differentiate a user, an agent session, a workload and a persistent application". |
| AG-21 | A principal kind for a CharacterInstance (durable, not a session, not a user) | extension needed | The four kinds above do not include a resident character. Nearest: a workload owned by the room's persistent application. Open question. |
| AG-22 | A room as a named resource with members and per-member permissions (`/play /chat /admin`) | new service needed | Commons membership is of peers; "UI state" is kept outside (`A:commons/DESIGN.md §Boundary`). |
| AG-23 | One authority that orders commands, checks expected version and idempotency key, applies validated actions and records chance outcomes | new service needed (a provider on Commons) | The semantics exist in the provider contract (`idempotencyKey`, expected revision, fencing; `A:PROTOCOL.md`), and in GamingDen's Match. No Agora component hosts a multi-writer shared activity (`A:DESIGN.md`: multi-writer deferred). |
| AG-24 | Ordered event delivery with resume after a gap | already supported | Observation family: "deliver event ID, resource ID and cursor. Deduplicate and resync on gaps"; conformance case "lost event cursor". |
| AG-25 | Per-participant observations: a member receives only what its seat may see | extension needed | "Filter before listing" covers catalogs; per-event visibility is the room authority's job. Match `/observe` already computes it. |
| AG-26 | Presence (who is in the room now), separate from game state | new service needed | Not in any Agora document. |
| AG-27 | Live room chat, separate from game state | new service needed | Post is addressed, store-and-forward, "no global chat history". |
| AG-28 | Invitations and asynchronous turns for absent participants | already supported | Post envelopes with message id, thread, expiry and acknowledgement (`A:commons-post/DESIGN.md §Ownership`); "a message never grants content access", so the invitation carries a reference and the grant is separate. |
| AG-29 | Pair a remote participant's device | already supported | `A:DESIGN.md §Authority and failure` items 1 and 2; Commons release D. |

- **Identity and permissions:** participant ids are strings such as `(user-jerome)`
  chosen locally (social §6); Match trusts `/by`. Target: the id is bound to a Commons
  principal, the authority derives the actor from the session, RoomInstance
  `/permissions` becomes grants issued by the room owner (issuer, audience, resource,
  actions, expiry).
- **Failure behaviour:** local: none beyond storage errors. Target: a disconnected
  member keeps the last observation and resumes from its cursor; a duplicate command
  returns the first result (`/duplicate true`, already in pkboardgame §3); a stale
  command gets `/stale`; the authority being unreachable makes the match read-only, never
  forked. No peer may apply an action without the authority.

### B3. Inference and model routing

- **Local adapter:** `inference` service of gdhost: op `chat`. As read in
  `host/src/inference.rs` on 2026-12-22 the adapters are `fake` (deterministic; always
  used in `shot` and `script` modes unless `--live-services`, runtime §10), `openai`
  (any OpenAI-compatible server, for example a local llama.cpp), `anthropic`,
  `claude-cli` and `none`, selected by the environment variable `GAMINGDEN_LLM`. With
  the variable unset, a cloud adapter is chosen when a provider key is in the
  environment: that default is the opposite of Oracle's "no hidden cloud fallback" and
  must become an explicit locality setting before an Oracle adapter can stand in
  (see [../security.md](../security.md) section 5).
- **Stable interface:** runtime §5 `inference chat` (`/system`, `/messages`,
  `/max-tokens`, `/tools` optional → `/text /tool-calls /provider`); director budgets in
  social §4.
- **Target:** Oracle.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-30 | Chat completion with system text, message list and an output cap | already supported | `A:oracle/DESIGN.md §Ownership`; `infer(model, locality, max_output, reservation)` in the brief. |
| AG-31 | Streamed parts | already supported | "stream numbered chunks with bounded buffers" (`A:briefs/oracle-brief.md`). |
| AG-32 | Tool definitions in the request and tool calls in the result | extension needed | Not mentioned in any Oracle document. GamingDen v1 executes tools itself in the director (social §4), so this is needed only if tool calling moves to the provider. |
| AG-33 | Cancel in flight; timeout | already supported | "Cancel midstream and reconcile outstanding reservations". |
| AG-34 | Local-only by default, explicit failure when no local model | already supported | `A:DESIGN.md §Authority and failure` item 6; "no hidden cloud fallback". Maps to `/error /unavailable`, which gameplay already tolerates (runtime §5 last line). |
| AG-35 | A spend ceiling per owner | already supported | Budget reservation. The director's `/inference-per-minute` (social §4) stays as an application-level limit on top. |
| AG-36 | Model selection by persona preference | extension needed | Oracle exposes "model descriptions"; the persona schema (social §1) has no model field. GamingDen-side change. |

- **Identity and permissions:** today the host holds any endpoint configuration; the app
  only names the service. Target: "keep provider keys inside adapters"; the request
  carries the room owner's grant and a reservation.
- **Failure behaviour:** unchanged by design: any failure yields an authored fallback
  line or silence (social §1 `/lines /fallback`); the game never waits.

### B4. Durable state, assets, memory

- **Local adapter:** `storage` service (SQLite: `put`, `get`, `append`, `read`) and
  `memory` service (SQLite with FTS: `remember`, `recall`, `forget`, `list`, `export`);
  `gdhost memory ...` for the user ([ADR 0007](../decisions/0007-persistence.md)).
- **Stable interface:** runtime §5 (`storage`, `memory`), §6 (plain data, JSON encoding);
  social §2 (CharacterInstance), §5 (memory record), §6 (RoomInstance, room log);
  pkboardgame §3 (Match snapshot and log).
- **Target:** Vault for snapshots and blobs. A memory service that does not exist in the
  Agora design.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-40 | Key-value put/get by namespace for snapshots, characters, rooms | already supported | `A:vault/DESIGN.md §Ownership`: "logical namespaces and object references", conditional writes. |
| AG-41 | Scoped access per namespace prefix | already supported | "scoped prefix grants"; "deny traversal and cross-tenant keys". |
| AG-42 | Append-only log with host-assigned sequence numbers and range read | extension needed | Vault's profile is get/put/head/list/delete. Emulation: one object per entry with a conditional put on the next sequence key. |
| AG-43 | A snapshot referenced by a room is not garbage-collected | already supported | "prove a referenced checkpoint survives cleanup". |
| AG-44 | Memory records: structured, owner-namespaced, visibility-checked, full-text recall, forget, export | new service needed | No memory component in Agora. Oracle offers embeddings, which a later semantic recall could use. |
| AG-45 | User inspection, correction, export and deletion of memories outside the application | new service needed | Follows AG-44. Locally: `gdhost memory`. |
| AG-46 | Package assets (PostScript, images) readable by path under a package root | extension needed | Vault resolves an artifact to "a read-only path only for an authorized co-located consumer" (`A:PROTOCOL.md`); the Registry stages bundles. The read-root model (runtime §9) matches; the mounting step is unspecified. |

- **Identity and permissions:** today "the app is one principal; the check is by
  namespace prefix granted to the room" (social §5). Target: memory namespaces
  (`char-...`, `pair:a|b`, `room:...`) become Vault-style prefix grants; a character's
  private namespace is granted to that character's principal only (depends on AG-21).
- **Failure behaviour:** storage unavailable: the app continues in memory and retries
  the save; memory unavailable: the director proceeds without recalled notes. Target adds
  `conflict` on conditional writes (two hosts saving one room): the loser reloads.

### B5. Compute and WASM strategy workers

- **Local adapter:** none. There is no `compute` service in runtime §5. Strategies are
  PostScript objects called in the interpreter under the dispatch budget (pkboardgame §4).
- **Stable interface:** pkboardgame §4 (`/choose`: `observation legal context -- action`,
  with `/budget-ms`). The contract is synchronous today.
- **Target:** Kiln, optionally through Dispatch.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-50 | Run an approved WASM module on declared inputs with fuel, memory and output limits | already supported | `A:kiln/DESIGN.md §Ownership`. |
| AG-51 | A per-move call with a latency budget of tens to hundreds of milliseconds | extension needed | Kiln's contract is a job: `queued → running → succeeded`, "create a fresh instance for every attempt", results committed to Vault (`A:briefs/kiln-brief.md`). No interactive profile. |
| AG-52 | Direct invocation without a scheduler | already supported | "No mandatory proxy for direct resources" (`A:dispatch/DESIGN.md §Boundary`). |
| AG-53 | Third-party strategy modules | extension needed (Kiln's isolation review must come first) | "Keep third-party modules disabled until isolation review" (`A:kiln/DESIGN.md §Boundary`). |

- **GamingDen-side prerequisite:** an asynchronous strategy path (a `compute` service op
  and a strategy wrapper that answers later). Not designed in contract v1. INIT section 2
  allows WASM strategies "after profiling"; no profile yet justifies one.
- **Identity and permissions:** a strategy receives an observation, never the match; that
  rule holds for a remote worker without change.
- **Failure behaviour:** worker missing or late: fall back to the PostScript strategy of
  the persona's `/play` entry. A strategy result is only a proposal; Match validates it.

### B6. Package catalogs and discovery

- **Local adapter:** `catalog` service (`rescan`) and the manifest reader in
  `host/src/manifest.rs`; `gdhost catalog [query...]`; kernel `gd-manifests`,
  `gd-manifest`, `gd-package`.
- **Stable interface:** runtime §3 (`config /catalog`), §7 (manifest schema, package
  roots, validation).
- **Target:** Registry.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-60 | Resolve a versioned package name to an immutable bundle with dependencies and compatibility ranges | already supported | `A:agora-registry/DESIGN.md §Ownership`. |
| AG-61 | Install is separate from execution; discovery never runs code | already supported | "Keep install separate from execution"; `A:DESIGN.md §Authority and failure` item 5. Same rule as runtime §7. |
| AG-62 | Show permission changes before an upgrade; refuse silent expansion | already supported | Registry evidence: "an upgrade requesting broader permissions". Maps to `requires.services`. |
| AG-63 | Package kinds below the application: game, persona, room, theme, policy, installed **into** an application | extension needed | Registry's units are "application and provider". |
| AG-64 | Keyword and tag search over manifests | extension needed | Registry begins with "a local index"; no query is described. |
| AG-65 | Semantic search across a marketplace | new service needed | Not in the Agora design ("no public marketplace required"). Oracle embeddings are a possible building block. |
| AG-66 | Digest, signer and provenance per bundle | already supported (the gap is on GamingDen's side) | Registry bundle: `{name, version, digest, signer, runtime, dependencies, requested_grants, state_schema}` (`A:briefs/agora-registry-brief.md`). `manifest.toml` (runtime §7) has id, version, requires, state schema, but no digest and no signer. |
| AG-67 | Rollback restores matching code and state | already supported | "Rollback restores the matching code and state pair". GamingDen has no snapshot migration yet, and the `gd-migrate` that ADR 0007 decides on only goes forward; see migration B6. |

- **Identity and permissions:** today any directory under a package root is trusted
  (ADR 0006). Target: a signer the owner approved, and `requested_grants` approved at
  install.
- **Failure behaviour:** an invalid manifest is skipped with a log line and the catalog
  still loads; a package whose entry file fails to load returns `false` from `gd-package`
  and the app continues without it.

### B7. Authoring and distribution

- **Local adapter:** a text editor and a directory. `catalog rescan` picks up a new
  package without a host rebuild.
- **Stable interface:** runtime §7 (package layout), the kind-specific sections of
  pkboardgame and social.
- **Target:** Registry and Speakeasy for distribution; Atelier for edits to an installed
  application.

| Id | Requirement | Class | Evidence |
|---|---|---|---|
| AG-70 | Build a signed, digest-pinned bundle from a package directory | extension needed | Registry verifies bundles and reuses Speakeasy's "immutable transfer and signature verification" (`A:briefs/agora-registry-brief.md`); no component is assigned the build step. |
| AG-71 | Add a package (new game, persona) to a running room without restarting it | extension needed | Atelier separates "executable bundle approval" from data edits; `PR1:response` F6 names the missing contract: "an approved code-revision transaction with compatibility checks, state migration, atomic activation and rollback". |
| AG-72 | Edit room data (layout, residents, theme) of an installed room with expected-revision checks | already supported | Atelier `propose / validate / commit(expected) / rollback`. |

- **Identity and permissions:** authoring a package requires no grant; publishing
  requires a signer identity; installing requires the owner's approval.
- **Failure behaviour:** a failed install leaves the previous version active (Registry:
  "stage the candidate beside the active version").

## 5. Capabilities with no Agora owner

| Id | Capability | GamingDen today | Agora | Class |
|---|---|---|---|---|
| AG-80 | Speech synthesis with viseme timing; push-to-talk recognition | `speech` service (`speak`, `stop`, `listen`), runtime §5 | No component. Muse owns "screen and optional audio hardware" and says "start with audio capture disabled" (`A:muse/DESIGN.md`). psavatar's own note keeps "device permissions, sample timestamps and session secrets local" (psavatar `docs/agora-integration.md`). Expect speech to stay a device-local service of the Stage host (draft A-5). | new service needed |
| AG-81 | Sound effects | `audio play` | Muse owns the audio hardware; nothing in the presentation contract plays a sound. | extension needed |
| AG-44, 45 | Memory | `memory` service | None. | new service needed |
| AG-22, 23, 26, 27 | Room authority, presence, live chat | PostScript in one interpreter | None. | new service needed |
| AG-82 | Wall clock | `clock wall` | Host-local on every device. Muse: "if the clock cannot establish grant validity, do not show restricted data". | already supported |

## 6. Requirement summary

| Class | Requirements |
|---|---|
| already supported (in the design; nothing runs) | AG-01, 05, 08, 11, 12, 20, 24, 28, 29, 30, 31, 33, 34, 35, 40, 41, 43, 50, 52, 60, 61, 62, 66, 67, 72, 82 |
| extension needed | AG-02, 03, 04, 06, 07, 09, 10, 21, 25, 32, 36, 42, 46, 51, 53, 63, 64, 70, 71, 81 |
| new service needed | AG-22, 23, 26, 27, 44, 45, 65, 80 |

GamingDen-side changes the mapping exposes (tracked in
[../roadmap/issues.md](../roadmap/issues.md), GD-40 and GD-43 to GD-45): digest and signer in
manifests (AG-66); actor derived from a session instead of `/by` (section 3); a decision
on a reused key with a different payload (section 3); an explicit locality setting for
inference (B3); an
asynchronous strategy path (B5); labels for semantic inspection (AG-12).

## 7. Upstream issues for Agora (filed 2026-12-22)

Filed at PSCatLabs/Agora on 2026-12-22 with the owner's go-ahead: [A-1](https://github.com/PSCatLabs/Agora/issues/2), [A-2](https://github.com/PSCatLabs/Agora/issues/3), [A-3](https://github.com/PSCatLabs/Agora/issues/4), [A-4](https://github.com/PSCatLabs/Agora/issues/5), [A-5](https://github.com/PSCatLabs/Agora/issues/6), [A-6](https://github.com/PSCatLabs/Agora/issues/7), [A-7](https://github.com/PSCatLabs/Agora/issues/8), [A-8](https://github.com/PSCatLabs/Agora/issues/9), [A-9](https://github.com/PSCatLabs/Agora/issues/10). The text below is what each was filed from.

### A-1 Stage: adopt a stateful PostScript application contract; GamingDen's runtime contract as a worked example

Stage C asks for "two isolated live surfaces, lifecycle operations, local focus" and
pscat C budgets "needed stateful host hooks" (ROADMAP.md, C). GamingDen has a working
shape for this on the **released** pscat 0.8.0, with no engine change: a persistent
`Interp`, state-keeping dispatch through `run_source`, pure paint through `redraw_named`,
plain-data dictionary events and a plain-data snapshot handed back at start
(GamingDen `docs/contracts/runtime.md` sections 2, 4, 6; `docs/decisions/0002`).

Ask: decide whether Stage's surface contract is this shape (`init(config)`,
`dispatch(event)`, `paint(layer)`, `save() → dict`, `unload`), and record the differences
if not. Acceptance: a Stage design section that names the lifecycle calls, the event
dictionary schema and the snapshot rule; one GamingDen package list running unchanged
under a Stage prototype is the later test.

### A-2 No document says how a program on a surface calls a provider

The Agora SDK covers Rust and Python clients (agora-sdk/DESIGN.md). Stage's boundary says
"no peer discovery in the renderer". A PostScript application that needs inference,
storage or a message therefore has no described path. GamingDen uses one native operator,
`gd.request` (`dict -- id`), answered later by a `/Service` event, with capability check
against the manifest, a 32-in-flight limit, timeouts and cancellation
(`docs/contracts/runtime.md` section 5).

Ask: define the surface-to-provider bridge in Stage (or state that the application's
non-display half must run outside the surface). Acceptance: a mapping table from the
bridge to the provider contract (deadline, idempotency key, grant reference, errors
including `outcome_unknown`), and a fake provider reachable from a surface in the Stage C
tests.

### A-3 Commons: use a game room as a conformance fixture for the provider families

Review #1 (F3) found that storage, inference and messaging fit none of the six families,
and the response asks for "storage/message/streaming conformance fixtures before freezing
the contract". A shared game room exercises several at once: an authority that orders
commands (`idempotencyKey`, expected version), an event stream with cursor and resync,
per-member filtered views, and presence. GamingDen's `Match` contract
(`docs/contracts/pkboardgame.md` section 3) is a small, deterministic, already-tested
instance with replayable logs.

Ask: add a "shared activity" fixture to the Commons conformance vectors, and decide
whether a room authority is a provider kind (`org.agora.room/1`) or out of scope.
Acceptance: a written decision; if in scope, fixtures for duplicate command, stale
version, reconnect with a lost cursor and a member who must not see another seat's hidden
state.

### A-4 No owner for memory

Vault "stores bytes". Agents and characters that persist across sessions need structured
memory records with owner, subject, visibility, provenance, full-text recall, user
inspection, export and deletion (GamingDen `docs/contracts/social.md` section 5,
`docs/contracts/runtime.md` section 5 `memory`). Nothing in the Agora design owns this.

Ask: decide whether memory is (a) a new provider, (b) an application concern over Vault,
or (c) out of scope. Acceptance: a written decision and, for (a), a record schema and the
permission rule for private, pairwise and shared namespaces.

### A-5 No owner for speech and audio output

Oracle covers chat and embeddings. Muse owns "optional audio hardware" and starts with
capture disabled. A talking character needs synthesis with phoneme or viseme timing,
recognition, a stop that takes effect within a frame, and a clock shared with animation.
psavatar's note recommends keeping devices and sample timestamps local.

Ask: state that speech and audio are device-local services of the Stage host (and what
the presentation contract says about them), or name an owner. Acceptance: one paragraph
in stage/DESIGN.md or muse/DESIGN.md and a line in PROTOCOL.md's family table.

### A-6 Stage: isolation between packages of one application

Stage isolates surfaces; pscat is to "confine each surface to its own interpreter". An
application that loads third-party packages (a game, a persona) into its own surface gets
no isolation between them. GamingDen 0.1 documents this as "trusted local packages only"
(`docs/security.md`). pscat #1790 and #1791 (dictionary and array access flags not
enforced) rule out capability-scoped dictionaries today; pscat epic #1813 items 4.1 and
4.3 cover execution contexts and many surfaces in one host.

Ask: choose the unit for third-party code: one interpreter per package with a message
bridge, or one surface per package composed by the application. Acceptance: the choice
recorded in stage/DESIGN.md with its cost (startup time, memory per interpreter, event
latency across the bridge), measured on the pscat 0.8.0 embedding API.

### A-7 Registry: sub-application package kinds, and search

Registry resolves "application and provider" bundles. GamingDen installs games, personas,
rooms, themes and policies **into** an application, each with a manifest
(`docs/contracts/runtime.md` section 7). Registry describes no query beyond resolving a
name.

Ask: (1) allow a bundle kind that targets a host application and its contract version;
(2) define keyword and tag search over bundle metadata; (3) state whether semantic search
is in scope. Acceptance: bundle schema with `kind` and `host` fields; a search call in
the Registry design; a decision on (3).

### A-8 Oracle: tool definitions and tool calls

Oracle's interface is `infer(model, locality, max_output, reservation) → chunks → usage`.
Chat with tool definitions and structured tool calls is not mentioned. GamingDen's
`inference chat` carries optional `/tools` and returns `/tool-calls`.

Ask: say whether tools pass through Oracle. Acceptance: request and result schema with
tools, or an explicit statement that callers handle tools above Oracle.

### A-9 Vault: an append operation, or a documented emulation

Game logs and room event logs are append-only with a sequence number assigned at commit.
Vault's profile has conditional put but no append. Ask: add `append(log, record) → seq`
or document the conditional-put emulation and its cost. Acceptance: a conformance case
with two concurrent appenders and no lost or duplicated sequence number.
