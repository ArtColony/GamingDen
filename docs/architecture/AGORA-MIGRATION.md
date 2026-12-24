# Agora migration plan

Written 2026-12-22. Required by INIT.md section 10. Read
[AGORA-REQUIREMENTS.md](AGORA-REQUIREMENTS.md) first: it holds the sources, the
reconciliation with INIT's hypotheses, the requirement ids (AG-nn) and the boundary
numbers (B1 to B7) used here.

**Status: plan only.** GamingDen runs standalone. Agora has no running service. No
adapter to an Agora service exists and none is claimed. Stage 0 below is the only stage
with code.

## Contents

1. [Rules](#1-rules)
2. [What must survive every stage](#2-what-must-survive-every-stage)
3. [Stages](#3-stages)
4. [Per boundary: data migration, dependency order, compatibility tests, rollback](#4-per-boundary)
5. [Adapter substitution](#5-adapter-substitution)
6. [Dependency order across both projects](#6-dependency-order-across-both-projects)
7. [Relation to the wider vision](#7-relation-to-the-wider-vision)

## 1. Rules

1. Application code (PostScript in `app.ps`, `sdk/`, `games/`, `personas/`, `rooms/`,
   `policies/`) is written against the contracts in [../contracts/](../contracts/) only.
   It never names SQLite, a file path outside a package root, a model endpoint or a
   network address.
2. Every outbound effect goes through `gd.request` (runtime §5). Replacing a service
   means replacing a host adapter behind that operator, not editing PostScript.
3. A boundary moves to Agora only when the Agora component exists, passes its own
   evidence list, and the compatibility test for that boundary (section 4) passes against
   both the local and the Agora adapter.
4. Each move is reversible by configuration until the next stage is declared. Rollback is
   described per boundary.
5. GamingDen does not build Agora services in order to migrate to them. Where Agora has
   no owner (memory, room authority, speech), GamingDen keeps its local implementation
   and offers the contract upstream (drafts A-3, A-4, A-5).

## 2. What must survive every stage

| Thing | Identity today | Rule for migration |
|---|---|---|
| Package identity | `[package] id`, `kind`, `version` in `manifest.toml` (runtime §7) | The triple is kept verbatim as the Registry bundle name and version. A digest and signer are **added** (AG-66); they never replace the id. Snapshots refer to packages by id and version, never by path or digest. |
| Character memories | Records keyed by host-assigned id, namespaced by `/owner` (`char-...`, `pair:a\|b`, `room:...`), social §5 | Export with `memory export` per owner, import under the same `/owner` and `/id` values. Namespaces become prefix grants. No record text is rewritten. `/provenance` gains nothing and loses nothing. |
| Character identity | CharacterInstance `/id`, `/memory-ns`, `/persona`, `/persona-version`, storage ns `characters` (social §2) | Copied as plain data. A Commons principal is **bound to** the existing id (AG-21); the id does not change. |
| Saved games | Match snapshot (`/schema /id /game /game-version /config /seed /rng /state /version /log /seats /keys`, pkboardgame §3) inside RoomInstance `/active-match` | Copied as plain data. Acceptance is `Match /replay`: rebuilding from `/config`, `/seats` and `/log` on the new host must equal the stored `/state`. |
| Rooms | RoomInstance in storage ns `rooms`; log `room:<id>` (social §6) | Copied as plain data, log entries in sequence order. |

All of the above is plain data as defined in runtime §6 and stored as JSON
([ADR 0007](../decisions/0007-persistence.md)), so every migration is an export and an
import of JSON documents plus a verification pass. No interpreter state is migrated.

## 3. Stages

### Stage 0: standalone (the only stage that exists)

Everything local in one process: `gdhost` with the local adapters of the table in
section 5. No Agora dependency. Exit condition: GamingDen milestones M2 to M5
([../roadmap/ROADMAP.md](../roadmap/ROADMAP.md)).

### Stage 1: hybrid local and remote

`gdhost` keeps the interpreter and the window. Individual services are switched, one at a
time, from the local adapter to an adapter that speaks the Commons provider contract.
The order follows what Agora builds first and what is least risky to move:

| Step | Boundary | Switch | Needs from Agora (`ROADMAP.md` letter) |
|---|---|---|---|
| 1a | B3 | `inference` → Oracle adapter | Oracle with fake and local adapters (F) |
| 1b | B4 | `storage` (snapshots, logs) → Vault adapter; `memory` stays local | Vault local adapter (E); AG-42 |
| 1c | B6 | `catalog` → Registry adapter for discovery and install; packages still land in the user package directory | Registry local index (G); AG-63 |
| 1d | B2 | Room authority split out of the interpreter into a process that other hosts can reach; Commons for pairing and grants | Commons paired peers (D); GamingDen M6 |
| 1e | B5 | Optional `compute` → Kiln adapter, only if a strategy profile justifies it | Kiln (E); AG-51 |

Step 1d is the first one where two humans on two machines share a room. It depends on
GamingDen's own multiplayer milestone (M6), not only on Agora. It can be built against a
plain local socket first and moved to a Commons transport later; the Match contract does
not change (see [OVERVIEW.md](OVERVIEW.md), "Multiplayer").

Exit condition: each switched service passes its compatibility test against both
adapters, and the flagship journey runs with any subset switched.

### Stage 2: Agora-hosted

The application is installed as an Agora application: bundles from Registry, presented by
Stage on a desktop or a Muse, state in Vault, the room authority registered as a provider
in Commons. `gdhost` either becomes a Stage host backend or is retired in favour of
Stage's own (decision deferred until Stage exists).

Needs: AG-02, AG-03, AG-04, AG-06 (the application contract and the service bridge inside
Stage), AG-09 before any third-party package is installed from a registry, and Stage's
later slices (`ROADMAP.md` G, brief name M5).

Exit condition: the flagship journey passes with no `gdhost` process, and the Stage 0
build can still open the same exported data (rollback).

## 4. Per boundary

### B1 Host and display

- **Data migration:** none. The snapshot handed to `gd-init` (runtime §2, §3) is the
  only state; it moves under B4.
- **Dependency order:** Stage C (isolated live surfaces, lifecycle) → AG-03 and AG-04
  agreed (draft A-1) → AG-06 (draft A-2) → Stage D (application lifetime) → Stage G for a
  second backend. GamingDen prerequisite: the application already runs under a second
  host (psanim film host, ADR 0002), which shows the PostScript does not depend on
  `gdhost` internals.
- **Compatibility tests:** the `gdhost script` event scripts (runtime §10) replayed
  through the Stage host must log the same lines and produce the same `gd-save` dict;
  `gdhost shot` composites compared with a Stage capture at a fixed tick (pixel
  tolerance to be set after the first run); budget cut-off test; kill and restart from
  snapshot.
- **Rollback:** run `gdhost` again with the same data directory. Requires B4 data to be
  reachable locally (export).

### B2 Rooms, membership, presence, events

- **Data and schema migration:** RoomInstance `/members` and `/permissions` gain a
  binding from participant id to principal (new optional field, schema 2, migrated by
  `gd-migrate`, which ADR 0007 decides on and nobody has written yet). RoomEvent logs are replayed into the authority in `/seq` order; `/seq`
  values are preserved. Match snapshots unchanged.
- **Identity and permission mapping:** participant id → Commons principal; `/permissions`
  entries → grants (issuer: room owner; actions: `play`, `chat`, `admin`; expiry);
  `/by` in a command is ignored by a remote authority and replaced by the session's
  principal.
- **Dependency order:** GamingDen M6 (authority process, intents over a local socket) →
  Commons D (paired peers, grants) → decision on draft A-3 → Post F for invitations.
- **Compatibility tests:** the same command script against the in-process Match and the
  remote authority must give identical logs and final `/state`: duplicate `/key`, stale
  `/expect`, command from a non-seated id, reconnect after a dropped event (resume from
  cursor, then full snapshot), spectator and seat observations compared field by field
  for hidden-information games.
- **Rollback:** take the authority's snapshot and log, write them back as RoomInstance
  `/active-match` and log `room:<id>`, run locally. Remote members drop to none; nothing
  else is lost.

### B3 Inference

- **Data migration:** none (stateless).
- **Dependency order:** Oracle F. Independent of every other boundary.
- **Compatibility tests:** a recorded request set against `fake`, the local endpoint and
  the Oracle adapter: result shape (`/text`, `/tool-calls`, `/provider`), stream part
  ordering, cancel, timeout, `/unavailable` when no local model with zero network egress.
- **Rollback:** configuration switch back to the local adapter.

### B4 Storage and memory

- **Data migration:** `storage` namespaces map to Vault namespaces one to one; each key
  becomes one object holding the JSON value; each log record becomes an object keyed by
  zero-padded sequence (AG-42) until Vault has an append. Memory stays in local SQLite
  until a memory owner exists (draft A-4); its export format (`memory export`, an array
  of social §5 records) is the migration format.
- **Schema:** unchanged. `/schema` integers travel inside the values.
- **Dependency order:** Vault E → AG-42 decided → (later) memory owner.
- **Compatibility tests:** see section 5, "second storage or memory adapter".
- **Rollback:** export from Vault to JSON and import into SQLite. `gdhost` has
  `memory export` in the contract (runtime §10) but **no import command and no storage
  export yet** (work item GD-42). The import must be idempotent (keyed by namespace and
  key, logs by sequence).

### B5 Compute

- **Data migration:** none.
- **Dependency order:** a measured need (strategy exceeds the dispatch budget) →
  GamingDen `compute` service and asynchronous strategy wrapper → Kiln E → AG-51.
- **Compatibility tests:** the same observation and legal list to the PostScript
  strategy and the WASM strategy; the result is in `legal`; a late or missing worker
  falls back within `/budget-ms`.
- **Rollback:** remove the `compute` grant; the PostScript strategy is always present.

### B6 Catalog and Registry

- **Data and schema migration:** `manifest.toml` → Registry bundle descriptor:
  `id` → `name`; `version` → `version`; `requires.contract` and `requires.pscat` →
  `runtime`; `requires.packages` → `dependencies`; `requires.services` →
  `requested_grants`; `state.schema` → `state_schema`. New in the bundle: `digest`,
  `signer`. `kind` needs AG-63.
- **Dependency order:** GamingDen adds digest computation and an optional signature to
  packages (GD-40) → Registry G → AG-63, AG-64.
- **Compatibility tests:** the same package set listed by the local scanner and through
  the Registry adapter yields the same `config /catalog` array; a substituted file fails
  the digest check; an upgrade that adds a service to `requires.services` is held for
  approval; an offline install from a cached bundle works.
- **Rollback:** Registry keeps the previous version staged; locally, the previous package
  directory. State rollback needs a snapshot taken **before** the upgrade, because
  `gd-migrate` (not written yet) only migrates forward: the host must keep the pre-upgrade snapshot
  (work item GD-41).

### B7 Authoring and distribution

- **Data migration:** none.
- **Dependency order:** B6 first. Atelier (G) only for editing installed rooms.
- **Compatibility tests:** a package built into a bundle and installed elsewhere loads
  with the same manifest dict and passes its own package tests.
- **Rollback:** as B6.

## 5. Adapter substitution

INIT section 10 asks for a demonstration that a service can be replaced "with a fake or
second service implementation before Agora is ready".

### The seam

```
PostScript            sdk/kernel.ps            native operator        host adapter (Rust)
gd-call  ───────────▶ builds request dict ───▶ gd.request ──────────▶ services::<name>
   ▲                                                                       │ worker thread
   └── proc(event) ◀── gd-kernel-dispatch ◀── /Service event ◀─────────────┘
```

The application sees only `gd-call` and `/Service` events (runtime §5; `sdk/kernel.ps`).
Which implementation answers is decided in the host.

### Implementations that exist in the design today

| Service | Adapters | Selected by |
|---|---|---|
| `inference` | `fake` (deterministic text derived from the request), `openai` (OpenAI-compatible, for example local llama.cpp), `anthropic`, `claude-cli`, `none` | `GAMINGDEN_LLM`; `shot` and `script` modes always use `fake` unless `--live-services` (runtime §10) |
| `speech` | silent timing (durations on the host clock, no audio device), `flite`, `say`; fallback order `flite`, `say`, silent (social §1) | headless modes are silent unless `--live-services`; persona `voice.engine`; `GAMINGDEN_TTS` |
| every service | PostScript stand-in in `sdk/base.ps`: answers `/error /unavailable` on the next tick when no host operator is registered | running under plain `pscat` or psanim |

The third row is already a second implementation of the whole service boundary: the same
`app.ps` runs under plain `pscat` (tests) and under `gdhost`. `tests/sdk/kernel_test.ps`
exercises it, and `tests/social/harness.ps` is a third: a scripted host written in
PostScript that defines `gd.request` itself and answers each service from a test
responder. The adapter names above were read in `host/src/inference.rs` and
`host/src/speech.rs` on 2026-12-22; whether each is verified is recorded in
[../STATUS.md](../STATUS.md).

`storage` and `memory` have two adapters behind the `Adapter` trait of
`host/src/store.rs`: SQLite, which `gdhost` always uses, and a JSON file with a linear-scan
recall, which exists only in the host's tests. Both are durable. The second one is there to
prove that the service ops do not depend on SQLite; nothing selects it at run time.

### What a second storage or memory adapter test must assert

The shared test is `host/tests/unit/adapters.rs` (`cd host && cargo test adapter`):
one body, run once per adapter through the service ops. A new adapter is added to it by
one more `#[test]` that names how to open it. It asserts:

1. `put` then `get` returns a value that is deeply equal, including the distinction
   between a name and a string (`{"$n":"x"}` encoding, runtime §6), integers versus
   reals, `null`, empty arrays and empty dicts.
2. `get` of a missing key returns `null`, not an error.
3. `append` returns strictly increasing sequence numbers per log, starting from 1;
   `read /from /limit` returns records in order and honours both bounds; two logs do not
   share a counter.
4. Values survive a host restart (durable adapters) or are documented as volatile.
5. A value over 4 MiB encoded or deeper than 16 levels is refused with `/invalid` and
   nothing is stored.
6. `memory remember` returns an id; `recall` with `/owner` returns only that owner's
   records; a request for an owner outside the granted prefixes is `/denied`;
   `/visibility /private` records never appear for another owner.
7. `recall /query` finds a record by a word of its `/text`; ranking may differ between
   adapters, set membership for an exact-word query may not.
8. `forget` by `/id` and by `/owner` returns the count removed and the records are gone
   from `list`, `recall` and `export`.
9. `export` then import into the other adapter, then `export` again, gives the same
   records (ids, owners, text, provenance, timestamps).
10. The end-to-end check: save a match half way under adapter A, export, import under
    adapter B, restore, and `Match /replay` equals the stored state.

Items 9 and 10 are the migration test of section 2 in miniature.

What the test does not show:

- **Item 5:** this is the adapter's answer. `gd.request` counts the whole request first, so
  from PostScript a value that is too deep or too big raises `limitcheck` and never gets
  there; the request and payload dicts use two of the 16 levels.
- **Item 6:** the host checks `/owner` against `memory_owners` in `services::Ctx`, but
  `gdhost` grants every owner, because the application is one principal in v1 (social §5).
- **Item 7:** SQLite also stems, so "double" finds a record that holds only "doubling"; the
  JSON file does not. The test uses words whose other forms are not in the records.
- **Item 9:** import is an adapter function compiled for tests only. The command is work
  item GD-42.

## 6. Dependency order across both projects

```mermaid
graph TD
  M5[GamingDen M5: portable packages, digests] --> S1c[1c catalog via Registry]
  M6[GamingDen M6: authority process, remote intents] --> S1d[1d room authority over Commons]
  OracleF[Agora F: Oracle] --> S1a[1a inference via Oracle]
  VaultE[Agora E: Vault] --> S1b[1b storage via Vault]
  RegistryG[Agora G: Registry] --> S1c
  CommonsD[Agora D: Commons peers and grants] --> S1d
  KilnE[Agora E: Kiln] --> S1e[1e compute via Kiln, optional]
  StageC[Agora C: Stage live surfaces] --> A1[A-1, A-2 agreed: app contract and service bridge]
  A1 --> StageD[Agora D: Stage app lifetime]
  S1a --> S2[Stage 2: Agora-hosted]
  S1b --> S2
  S1c --> S2
  S1d --> S2
  StageD --> S2
  Iso[AG-09 package isolation] --> S2
```

Agora letters are from `ROADMAP.md` at `6f199f9`. Agora's review (PR #1) proposes
replacing C and D with a smaller M1 and a separate NeWS track; if adopted, "Stage C" and
"Stage D" above become the NeWS track's session and state items (pscat epic #1813 items
2.1, 2.2, 3.x). GamingDen's critical path (M0 to M5) has **no** Agora dependency.

## 7. Relation to the wider vision

GamingDen is one concrete application used to find out what an Agora application needs.
The reusable parts, and what each would be in the wider system:

| Wider idea (INIT section 10) | What GamingDen contributes | What it does not do |
|---|---|---|
| Agora App Store | A working manifest for an application and for packages installed into it (runtime §7); the rule that discovery reads manifests and never runs code; the list of what a bundle descriptor still lacks (AG-63, AG-66) | No store, no payments, no public index |
| Living and generative art discovery | Themes and rooms are packages with tags; the same catalog query serves art packages. Semantic search is an interface sketch only (AG-65) | No embedding index |
| Persona marketplace | The split between PersonaDefinition (shareable package) and CharacterInstance (private, durable, never shipped) (social §1, §2); the rule that memories stay with the instance and the owner | No sharing of instances or memories |
| Muse appliances and magic mirrors | An application that already separates paint from state and tolerates missing inference and speech: the properties Muse's boot rule needs ("bring up the last approved view before the network timer starts", `A:briefs/muse-brief.md`) | No Muse build, no kiosk test |
| Remote displays | A fixed-size stage scaled by the host and input in stage units (runtime §1): the view can be presented elsewhere without layout code | Remote input latency is unmeasured |
| Social, educational, performance applications | The director (bounded, policy-driven turn taking), the actor runtime and the memory record are game-independent libraries in `sdk/` | Not validated outside a game room |

Extraction rule (INIT section 10, last paragraph): a capability moves out of GamingDen
into a shared library or an Agora service only after a second concrete user exists. The
candidates, in the order they are likely to be needed elsewhere: the runtime contract
(any persistent PostScript application), the service bridge, the actor runtime (offered
to psavatar, see [../audit/upstream-issues.md](../audit/upstream-issues.md)), the memory
record and service. Building Commons, Stage or a registry is **not** on GamingDen's
roadmap.
