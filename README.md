# GamingDen

A game room on your Mac where the other players are characters. Play backgammon against
an owl professor, talk while you play, and find the room as you left it next time.
All of it, rules, boards, faces and conversation, is written in PostScript.

**Read the docs: <https://artcolony.github.io/GamingDen/>** · [Watch the 70-second film](https://artcolony.github.io/GamingDen/#film)

[![The Den: a backgammon match against Professor Quill, with Sophia watching](site/assets/shots/den-opening.png)](https://artcolony.github.io/GamingDen/)

## Why PostScript?

It is a complete programming language that also draws. One language can hold a game's
rules, its board, a character's face and the room around them, so a new game or
character is a folder you drop in, with nothing to compile. GamingDen tests how far that
idea goes in a real, interactive application.

## What works

This is a **development preview** (0.1.0).

| Works today | Early | Not built |
|---|---|---|
| Backgammon with the full rules, against any of six characters | Checkers and dominoes | Playing with remote friends |
| Two rooms | Language-model replies | Protection from untrusted packages |
| Typed chat with scripted replies | Spoken voices | A packaged download |
| Save, quit and resume | | Agora integration |

The evidence is in [docs/STATUS.md](docs/STATUS.md). Whole matches have been run
automatically; no person has yet played one start to finish at the window.

**Only add packages you have read.** They all share one interpreter, so installing one
runs its author's code with the application's privileges ([docs/security.md](docs/security.md)).

## Quick start

macOS, with a Rust toolchain (https://rustup.rs). From the repository root:

```sh
bash scripts/setup.sh     # installs the pinned pscat 0.8.0 into .tools/ and builds the host
bash scripts/run.sh       # opens GamingDen
```

The window opens in the Den with a match against Professor Quill ready to play. No model,
voice or account is needed, and by default nothing you type leaves your Mac.
[Controls, characters and model settings](https://artcolony.github.io/GamingDen/play.html).

On a Chromebook (Linux development environment), `bash scripts/chromebook.sh` builds the
host when needed and opens the game, also from a USB drive. For voices, `sudo apt install flite`.
If the `claude` command is installed, this script has the characters answer through Claude Haiku,
which sends the conversation, the game and their saved notes about you to Anthropic; `GAMINGDEN_LLM=none` keeps the ready-made lines.

To run every test: `bash tests/run-all.sh` ([docs/testing.md](docs/testing.md)).

## Names you will meet

| Name | What it is |
|---|---|
| **pscat** | The PostScript interpreter GamingDen runs on |
| **Host** (`gdhost`) | The small Rust program that provides the window, storage and services |
| **psanim** | Turns PostScript programs into films; it made the ones on the site |
| **psavatar** | Supplies the kit for drawing characters' faces |
| **Persona, actor** | A persona describes a character; an actor is its moving face on screen |
| **Director** | The code that decides who speaks and when |
| **Agora** | Planned, not built: a shared environment where people and AI agents use live PostScript programs, in the spirit of NeWS (Sun's PostScript window system) and Apple's HyperCard. GamingDen is its first trial application |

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
| `site/`, `films/` | Sources of the [site](https://artcolony.github.io/GamingDen/) and its films |

## Documentation

| For | Start at |
|---|---|
| People: what it is, how to play, how it works | <https://artcolony.github.io/GamingDen/> |
| The mission | [INIT.md](INIT.md) |
| Product requirements and the flagship journey | [docs/PRD.md](docs/PRD.md) |
| Architecture | [docs/architecture/OVERVIEW.md](docs/architecture/OVERVIEW.md) |
| Interfaces | [docs/contracts/](docs/contracts/) |
| Roadmap and work items | [docs/roadmap/ROADMAP.md](docs/roadmap/ROADMAP.md), [docs/roadmap/issues.md](docs/roadmap/issues.md) |
| Agora | [docs/architecture/AGORA-REQUIREMENTS.md](docs/architecture/AGORA-REQUIREMENTS.md), [docs/architecture/AGORA-MIGRATION.md](docs/architecture/AGORA-MIGRATION.md) |
| Working in this repository (agents) | [AGENTS.md](AGENTS.md) |

## License

The code is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. The images and the look and feel (characters, rooms, board themes, pictures,
films and the site's styling) are dedicated to the public domain under
[CC0-1.0](LICENSE-CC0). CC0 grants no rights in the GamingDen name or logo.
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists what is under which terms,
including the files copied from pscat and psavatar.
