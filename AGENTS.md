# GamingDen: rules for agents

How to work in this repository. What to build is in [INIT.md](INIT.md) (the mission) and
[docs/PRD.md](docs/PRD.md); what works today is in [docs/STATUS.md](docs/STATUS.md) and
nowhere else. The index of all agent-facing documents is
[docs/README.md](docs/README.md).

## What this is

A PostScript application (rooms, board games, characters, conversation) running on a
small Rust host. Status: **development preview**, trusted local packages only.

## Setup, run, test

All commands from the repository root.

```sh
bash scripts/setup.sh      # installs pscat 0.8.0 into .tools/, builds host/ (gdhost)
bash scripts/run.sh        # builds if needed, opens the window (gdhost run --root .)
```

**The gate is `bash tests/run-all.sh && python3 site/tools/build.py`**: every suite with a
summary table (`--quick` skips the host's cargo tests and the oracle), then the site and its
links. Both exit non-zero on a failure. The work ledger is the
issue list at github.com/ArtColony/GamingDen; take an open issue, and say in it what you
ran. Suites and their commands are in [docs/testing.md](docs/testing.md); what is
verified is in [docs/STATUS.md](docs/STATUS.md).

PostScript pitfall: under `bind`, a local name spelled like an operator (`lt`, `ge`,
`sub`, `max`) silently becomes the operator. Do not use operator names for variables,
fields or methods.

**Run the tests for what you touched before you report** (the table "What a change must
run" in docs/testing.md). Report the commands you ran and their results; do not report a
suite you did not run as passing.

## PostScript first

1. Application logic is PostScript: rules, legal actions, scoring, strategies,
   rendering, UI, animation choreography, room and director policy, character behaviour,
   actor pose evaluation.
2. The Rust host (`host/`) supplies only mechanisms: the interpreter, the window, layer
   compositing, budgets, storage, and the services behind `gd.request`.
3. There are exactly five native operators: `gd.request gd.cancel gd.damage gd.log
   gd.quit`. **Do not add a sixth, a service or a service op without an ADR** and an
   entry in the departure log
   ([docs/decisions/README.md](docs/decisions/README.md#decision-log-departures-from-postscript-first)).
4. A new game, persona, room, theme or policy is a directory with `manifest.toml` and
   PostScript. If adding one makes you edit `host/`, stop and raise it: that is a
   contract finding.
5. Code under `sdk/` and in packages must also run under plain `pscat` (tests) and
   psanim (films). Use `gd-call` from `sdk/kernel.ps` for services; never assume the
   native operators exist (`sdk/base.ps` supplies stand-ins).

## Contracts are normative

[docs/contracts/runtime.md](docs/contracts/runtime.md),
[pkboardgame.md](docs/contracts/pkboardgame.md) and
[social.md](docs/contracts/social.md) define the interfaces between workstreams.

- Code follows the contract. If the contract is wrong, change the contract, the host and
  `sdk/` **together in one change**, and say so in your report.
- Do not widen a contract to suit one package.
- Only plain data crosses the host boundary or is persisted (runtime section 6): no
  procedures, no objects. Persisted data is never executed.

## Files you must not edit

| Path | Why | What to do instead |
|---|---|---|
| `lib/` | Vendored upstream PostScript: PSCat's `oop canvas events timeline functional aspect` and psavatar's drawing library, at commits recorded in `lib/VENDORED.md` | Change it upstream through that repository's process; draft the issue in `docs/audit/upstream-issues.md` |
| `cast/<id>/` exported by psavatar (see `lib/VENDORED.md` for which) | psavatar character packages at a pinned commit | Same. A character authored in this repository under `cast/` is GamingDen's own and may be edited by its owner workstream |
| Sibling checkouts (`../pscat`, `../psanim`, `../psavatar`, `../agora`) | Other repositories with their own SDLC | Read only. Never commit, push or edit there from a GamingDen task |

Licences: code is MIT OR Apache-2.0, art and visual design CC0-1.0, by path in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Add no third-party image, font, sound or
code without its source and licence there.

Also: do not file upstream issues, create the GitHub repository or cut a release. Those
are owner actions (see [docs/decisions/README.md](docs/decisions/README.md)).

## Layout

```
INIT.md  AGENTS.md  CLAUDE.md  README.md  SDLC.md
LICENSE-*  THIRD_PARTY_NOTICES.md
app.ps  manifest.toml      application entry and manifest (see docs/STATUS.md)
sdk/        GamingDen's own PostScript libraries: base, kernel, ui, pkboardgame,
            actor, director, memory, characters (and room, per the social contract)
games/<id>/     game packages (manifest.toml, game.ps, rules, strategy, board, tests/)
personas/<id>/  persona packages (manifest.toml, persona.ps)
rooms/<id>/     room packages (manifest.toml, room.ps)
policies/<id>/  director policy packages
cast/<id>/      avatar packages in psavatar's format (load.ps, model.ps, avatar.json)
lib/            vendored upstream PostScript only (do not edit)
host/           Rust host, binary gdhost
tests/          run-rules.sh, oracle/ (Python rules oracle), actor/, social/, personas/,
                sdk/, ui/, host/; package tests live in games/<id>/tests/ and sdk/tests/
scripts/        setup.sh, run.sh, gallery-*.sh
gallery/        actual renders
docs/           agent-facing documentation (index: docs/README.md)
site/           human-facing HTML site
.tools/         installed pscat CLI (not committed)
```

This departs from INIT section 15: `lib/` is vendored code only and GamingDen's own
libraries are in `sdk/`, because psavatar's package format fixes the `lib/...` and
`cast/...` paths ([ADR 0003](docs/decisions/0003-temporary-development-pins.md)).

## Writing PostScript on `lib/oop.ps`

The object library has rules that cause most first-time errors. The full text is the
header of `lib/oop.ps`.

- **Fields are declared** in the dict given to `classbegin`. Inside a method a field is a
  bare name, and `/field value def` sets it.
- **`def` of an undeclared name inside a method is an error** (it would land in the
  instance). For working variables open your own dictionary
  (`4 dict begin ... end`), and inside it set a field with `store`, not `def`. `Match`
  in `sdk/pkboardgame.ps` is the model: `/submit` opens `6 dict begin` for its `s-*`
  names, and `/advance-chance` sets a field with `exch /rng exch store`.
- **A library procedure that uses `def` for its own working names** (most of `lib/` and
  `sdk/` helpers do) must be called from a method inside `{ ... } oop-scratch`; set
  fields there with `store`. Examples: `sdk/actor.ps` (around `Avatar draw`),
  `sdk/ui.ps`.
- **A field or variable that holds a procedure executes when named.** To pass or store
  the procedure itself, write `/name load`, not `name` (see `gd-call` in
  `sdk/kernel.ps`: `/proc load put`).
- A field or method name may not be a PostScript operator name and may not start with
  `oop-`.
- `/m self send` becomes a plain call; `/m super send` starts above the class the method
  is written in. `exit` inside a method cannot leave a loop in the sender.
- Procedures run by library words must leave the operand and dictionary stacks as they
  found them. The kernel wraps callbacks in `stopped` and logs a failure; a silent
  missing reaction usually means a callback raised.

Skills for PSCat PostScript, if your environment has them: `pscat:pscat`,
`pscat:object-postscript`, `pscat:functional-postscript`.

## Working alongside other agents

- Each workstream owns files; the ledger ([docs/roadmap/issues.md](docs/roadmap/issues.md))
  names the owner role per item. Do not edit files outside your assignment; report the
  need instead.
- Do not run state-changing git commands unless your task says so. Never commit
  `.tools/` or `host/target/`. Status goes in `docs/STATUS.md`, not in ad hoc notes.
- State what you verified and what you did not. "Implemented", "designed" and "future"
  are different words in this repository; so are "present in the tree" and "passes".
- Keep documents focused and link between them instead of copying text.

## Process

[SDLC.md](SDLC.md): issue, branch, pull request, independent review, merge. `main` is
protected: a pull request and a green `ci-ok` are required.

**Agents may merge pull requests into `main` once they are reviewed**: independent review
clean, recorded on the pull request and covering the head commit; `ci-ok` green; checklist
done. No need to ask the
owner each time; never use the admin bypass. The conditions are in SDLC.md, "Who merges".

The ledger is the GitHub issue list; `docs/roadmap/issues.md` is the text it was filed from.
