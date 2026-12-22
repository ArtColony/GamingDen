# GamingDen

A game room where people and embodied AI characters play board games, talk while they
play, and come back to the same room later. Backgammon is the first game. GamingDen is a
PostScript application: rules, boards, rooms, characters and the social director are
PostScript packages that run on a small native host. It is also the first application
used to work out the programming model for Agora, the planned agent-oriented successor
to NeWS and HyperCard in the PSCatLabs ecosystem.

## Status

**Development preview (0.1.0). Not a stable release.**

- What is implemented and verified: [docs/STATUS.md](docs/STATUS.md). That table is the
  only place this repository claims something works.
- Packages are **trusted local code only**. All packages share one interpreter;
  installing a package runs its author's code with the application's privileges. Do not
  install packages you have not read. See [docs/security.md](docs/security.md).
- Two upstream dependencies are temporary development pins (PSCat's live libraries and
  psavatar's character packages, vendored at recorded commits). See
  [docs/decisions/0003-temporary-development-pins.md](docs/decisions/0003-temporary-development-pins.md).
- There is no Agora integration. The plan is in
  [docs/architecture/AGORA-MIGRATION.md](docs/architecture/AGORA-MIGRATION.md).

## Quick start

macOS, with a Rust toolchain (https://rustup.rs). From the repository root:

```sh
bash scripts/setup.sh     # installs the pinned pscat 0.8.0 CLI into .tools/ and builds the host
bash scripts/run.sh       # opens GamingDen
```

Whether the application shell is in place yet is stated in
[docs/STATUS.md](docs/STATUS.md). The test suites run without it:

```sh
bash tests/oracle/run-diff.sh     # backgammon rules against an independent oracle
bash tests/actor/run.sh           # character animation runtime
(cd host && cargo test)           # the host
```

All suites: [docs/testing.md](docs/testing.md).

Speech and language-model replies are optional; the game is designed to stay playable
without them. Which model provider the host uses, and how to keep everything on the
machine, is in [docs/security.md](docs/security.md), section 5.

## How it is built

```
PostScript: app shell · games · personas · rooms · director policy · actors · UI
            ───────────────── runtime contract v1 ─────────────────
Rust host:  interpreter (pscat 0.8.0) · window · layers · budgets · SQLite · services
```

- The host registers five native operators and seven services (storage, memory,
  inference, speech, audio, catalog, clock), plus a test-only `debug` service that is
  off unless asked for. Everything else is PostScript.
- A new game, persona, room or social policy is a directory with a manifest; the host is
  not rebuilt.
- The same PostScript runs under plain `pscat` for tests and under psanim for films.

Read [docs/architecture/OVERVIEW.md](docs/architecture/OVERVIEW.md) for the design and
[docs/decisions/](docs/decisions/README.md) for why.

## Layout

| Path | Contents |
|---|---|
| `sdk/` | GamingDen's PostScript libraries (kernel, UI, game library, actor, director, memory, rooms) |
| `games/`, `personas/`, `rooms/`, `policies/` | Packages |
| `cast/` | Avatar packages in psavatar's format |
| `lib/` | Vendored upstream PostScript (do not edit; `lib/VENDORED.md`) |
| `host/` | The Rust host, binary `gdhost` |
| `tests/`, `scripts/`, `gallery/` | Tests, setup and gallery scripts, actual renders |
| `docs/` | Agent-facing documentation: [docs/README.md](docs/README.md) |
| `site/` | Human-facing HTML site |

## Documentation

| For | Start at |
|---|---|
| The mission | [INIT.md](INIT.md) |
| Product requirements and the flagship journey | [docs/PRD.md](docs/PRD.md) |
| Architecture | [docs/architecture/OVERVIEW.md](docs/architecture/OVERVIEW.md) |
| Interfaces | [docs/contracts/](docs/contracts/) |
| Roadmap and work items | [docs/roadmap/ROADMAP.md](docs/roadmap/ROADMAP.md), [docs/roadmap/issues.md](docs/roadmap/issues.md) |
| Agora | [docs/architecture/AGORA-REQUIREMENTS.md](docs/architecture/AGORA-REQUIREMENTS.md), [docs/architecture/AGORA-MIGRATION.md](docs/architecture/AGORA-MIGRATION.md) |
| Working in this repository (agents) | [AGENTS.md](AGENTS.md) |

## License

Package manifests declare `MIT OR Apache-2.0`. Vendored files keep their upstream
licenses (`lib/VENDORED.md`). A top-level license file is not yet present.
