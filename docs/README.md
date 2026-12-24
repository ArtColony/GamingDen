# Agent-facing documentation: index

One line per document. Read only what your task needs. The mission is
[../INIT.md](../INIT.md); the working rules are [../AGENTS.md](../AGENTS.md).

Three words are used strictly throughout: **implemented** (code exists and
[STATUS.md](STATUS.md) records its evidence), **designed** (a contract or document
specifies it), **future** (on the roadmap).

## Start here

| Document | What it is |
|---|---|
| [STATUS.md](STATUS.md) | The only place that says what works: acceptance criteria, flagship journey steps, test suites, adapters. Owned by the integration lead. |
| [PRD.md](PRD.md) | Users, journeys (the flagship journey step by step), requirements GD-R-001 onward with milestone and status. |
| [architecture/OVERVIEW.md](architecture/OVERVIEW.md) | Components, process model, data flow for one human move and one character reply, domain model mapped to contract names, layers, persistence, multiplayer design. |
| [testing.md](testing.md) | Every test suite with its exact command, headless host modes, what a change must run. |
| [merge-checklist.md](merge-checklist.md) | What to check before and after a merge. |
| [performance.md](performance.md) | Frame time, latency and memory for one to four avatars on named hardware. |
| [qa-report.md](qa-report.md) | Findings of the independent test of 2026-12-22, with reproductions. |

## Contracts (normative)

| Document | What it is |
|---|---|
| [contracts/runtime.md](contracts/runtime.md) | Application, host and services: lifecycle procedures, events, the five native operators, service ops, plain data, manifests, layers, budgets, `gdhost` modes. |
| [contracts/pkboardgame.md](contracts/pkboardgame.md) | GameDefinition messages, `Match` (the authority), strategies, presentations, backgammon state schema and actions. |
| [contracts/social.md](contracts/social.md) | Persona packages, character instances, the `Actor` class, the director and its budgets, memory records, rooms, sessions, room events. |
| [schemas/psavatar-API.md](schemas/psavatar-API.md) | psavatar's illustration API as exported with the character packages (upstream text). |
| [schemas/avatar.schema.json](schemas/avatar.schema.json) | JSON schema of `cast/<id>/avatar.json` (upstream). |

## Decisions

| Document | What it is |
|---|---|
| [decisions/README.md](decisions/README.md) | ADR index; decisions without an ADR; **the log of every departure from PostScript-first** (each native operator and service with its reason); assumptions and tradeoffs. |
| [decisions/0001-postscript-first-split.md](decisions/0001-postscript-first-split.md) | What is PostScript and what is Rust. |
| [decisions/0002-live-host-embeds-pscat.md](decisions/0002-live-host-embeds-pscat.md) | Why the live host embeds `pscat` 0.8.0 and not a psanim `Movie`. |
| [decisions/0003-temporary-development-pins.md](decisions/0003-temporary-development-pins.md) | Vendored PSCat libraries and psavatar packages; why 0.1 is a development preview. |
| [decisions/0004-actor-in-postscript.md](decisions/0004-actor-in-postscript.md) | The actor pose evaluator reimplemented in PostScript; differences from psavatar. |
| [decisions/0005-layered-rendering.md](decisions/0005-layered-rendering.md) | App-declared layers, per-layer buffers in the host, damage. |
| [decisions/0006-trust-model.md](decisions/0006-trust-model.md) | Trusted local packages in one interpreter; what the host enforces. |
| [decisions/0007-persistence.md](decisions/0007-persistence.md) | Plain-data snapshots, append-only game log, memory as a service. |

## Security and privacy

| Document | What it is |
|---|---|
| [security.md](security.md) | Threat model for downloaded PostScript, enforced and not enforced, outbound data, the security test list, the path to per-package isolation. |
| [memory-privacy.md](memory-privacy.md) | Memory and privacy design (written by the social workstream; added to this index on 2026-12-22 without review by the docs workstream). |

## Upstream and audit

| Document | What it is |
|---|---|
| [audit/compatibility.md](audit/compatibility.md) | Releases, pins and the capability matrix for pscat, psanim, psavatar and Agora, with probes. |
| [audit/upstream-issues.md](audit/upstream-issues.md) | Issues and comments filed for pscat, psavatar and psanim on 2026-12-22, with links. |
| [audit/drift-2026-12-24.md](audit/drift-2026-12-24.md) | The code compared with the ADRs, the contracts, the decision log and the overview: each drift with its resolution, and what was not checked. |
| [../lib/VENDORED.md](../lib/VENDORED.md) | What is vendored, from which commit, and when it can be removed. |

## Agora

| Document | What it is |
|---|---|
| [architecture/AGORA-REQUIREMENTS.md](architecture/AGORA-REQUIREMENTS.md) | INIT's hypothesised mapping reconciled with the Agora design; per-boundary requirements AG-01 onward classified `already supported`, `extension needed`, `new service needed`; the Agora issues filed 2026-12-22. |
| [architecture/AGORA-MIGRATION.md](architecture/AGORA-MIGRATION.md) | Stages (standalone, hybrid, Agora-hosted), data migration, dependency order, compatibility tests, rollback, adapter substitution, relation to the wider vision. Plan only. |

## Planning

| Document | What it is |
|---|---|
| [roadmap/ROADMAP.md](roadmap/ROADMAP.md) | Milestones M0 to M7, critical path, dependency graph, effort estimates with stated uncertainty. |
| [roadmap/issues.md](roadmap/issues.md) | The text the first forty GitHub issues were filed from, with an index of their status. The ledger itself is the GitHub issue list. |

## Elsewhere in the tree

| Document | What it is |
|---|---|
| [../tests/oracle/README.md](../tests/oracle/README.md) | The independent backgammon rules oracle and its corpus. |
| [../games/backgammon/tests/DIFF-FORMAT.md](../games/backgammon/tests/DIFF-FORMAT.md) | The line format the PostScript rules dump and the oracle both produce. |

## Not written yet

Package authoring guide (SDK); service API reference beyond the contract; release
instructions (#31).
