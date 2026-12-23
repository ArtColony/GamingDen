# Runtime contract v1: application, host and services

Status: normative for GamingDen 0.1. Owner: integration lead. Change it by PR that updates
host, `sdk/kernel.ps` and this file together.

GamingDen is a PostScript application (`app.ps` plus packages) run by a native host
(`host/`, binary `gdhost`). The host owns one persistent PSCat interpreter, the window,
devices, storage and outbound services. Everything else is PostScript.

## 1. Coordinates and time

- The stage is **1280 x 800 units**, PostScript orientation (origin bottom left, y up).
  The host scales it to the window; pointer events arrive in stage units.
- Time is host monotonic milliseconds (`/now`). The app never reads a wall clock. The
  host sends `/Tick` at 30 Hz; the kernel advances timelines by whole ticks (30 = 1 s).

## 2. Lifecycle procedures (defined by `app.ps` in `userdict`)

| Procedure | Stack | When |
|---|---|---|
| `gd-init` | `config --` | Once after `app.ps` has run. `config` is in section 3. |
| `gd-dispatch` | `event --` | One host event. Must return within the dispatch budget. |
| `gd-paint` | `--` | Paint layer `gd-layer` (a name the host defines before the call). Runs under `redraw` semantics: fresh page, `save`/`restore` around it, so it **must not** change state. |
| `gd-save` | `-- dict` | Return the snapshot: plain data only (section 6). |
| `gd-unload` | `--` | Before the interpreter is dropped. |

Restore is not a separate call: the snapshot is handed to `gd-init` as `config /snapshot`.

An error escaping `gd-dispatch` or `gd-paint` is logged by the host with the PSCat error
details; the host clears operand and dictionary stacks and continues. Three consecutive
paint failures show a host error screen (the app stays loaded).

## 3. `config` (host to app at init)

```postscript
<< /host (gdhost 0.1.0)  /contract 1
   /stage [1280 800]  /now 0
   /seed 123456789                % entropy for this session (int, < 2^31)
   /services [/storage /memory /inference /speech /audio /catalog /clock]
   /catalog [ manifest-dict ... ] % every package found, parsed from manifest.toml (section 7)
   /snapshot null                 % or the dict gd-save returned last, exactly
   /args << >>                    % --set key=value from the command line (strings)
>>
```

## 4. Events (host to app via `gd-dispatch`)

Every event is a dict with `/Name`. Unknown names are ignored.

| `/Name` | Other keys |
|---|---|
| `/Tick` | `/now` ms, `/ticks` whole 30 Hz ticks since the last `/Tick` (>= 1) |
| `/Down` `/Up` `/Move` | `/X` `/Y` stage units, `/Button` 0 |
| `/Key` | `/Key` name (`/Return /Escape /Backspace /Tab /Left /Right /Up /Down /Space` or `/Char`), `/Char` string (UTF-8, present for text) , `/Mods` array of `/shift /ctrl /alt /cmd` |
| `/Service` | `/id` int, `/ok` bool, `/payload` any or `/error` name plus `/message` string, `/final` bool (false for stream parts) |
| `/Lifecycle` | `/What` `/suspend /resume /quit-requested` |

## 5. Native operators (complete list)

The host registers exactly these. Each exists because PostScript cannot reach outside
the interpreter by itself.

| Operator | Stack | Why native |
|---|---|---|
| `gd.request` | `dict -- id` | Starts an asynchronous service call on a host thread. Raises `invalidaccess` when the service is not granted, `limitcheck` when more than 32 requests are in flight (backpressure). |
| `gd.cancel` | `id --` | Cancels a request; a `/Service` event with `/error /cancelled` follows. Unknown ids are ignored. |
| `gd.damage` | `layer --` | Tells the host a layer's pixels are stale. The host repaints only damaged layers. |
| `gd.log` | `string --` | Diagnostic line on the host's stderr and log. |
| `gd.quit` | `--` | Ask the host to save and exit. |

A request dict: `<< /service /inference /op /chat /payload << ... >> /timeout 20000 >>`.
`/timeout` is ms, default 30000; expiry yields `/error /timeout`. Payloads and results are
plain data (section 6). Errors: `/timeout /cancelled /unavailable /denied /invalid /failed`.

When the app runs under a host without these operators (plain `pscat` for tests, psanim
for films) `sdk/kernel.ps` supplies PostScript stand-ins: requests answer
`/error /unavailable` on the next tick, damage and log do nothing.

### Services

| Service | Op | Payload | Result payload |
|---|---|---|---|
| `storage` | `put` | `/ns /key /value` | `true` |
| | `get` | `/ns /key` | value or `null` |
| | `append` | `/log` name, `/record` dict | sequence number |
| | `read` | `/log /from /limit` | array of records |
| `memory` | `remember` | record (docs/contracts/social.md) | id |
| | `recall` | `/owner /query /kinds /subject /limit` | array of records |
| | `forget` | `/id` or `/owner` | count |
| | `list` `export` | `/owner` | array |
| `inference` | `chat` | `/system` string, `/messages` [<< /role /content >>], `/max-tokens`, `/tools` optional | `<< /text (...) /tool-calls [ ] /provider (...) >>` |
| `speech` | `speak` | `/text /voice /rate /actor` | first part `<< /started now /duration ms /visemes [[t-ms name] ...] /envelope [..] >>`, final `<< /done true >>` |
| | `stop` | `/actor` optional | `true` |
| | `listen` | `/max-ms` | `<< /text (...) >>` (push-to-talk; `/unavailable` without a recogniser) |
| `audio` | `play` | `/sound` name, `/gain` | `true` |
| `catalog` | `rescan` | | new `/catalog` array |
| `clock` | `wall` | | `<< /iso (2026-12-22T14:00:00) /epoch int >>` |

Gameplay never waits for `inference` or `speech`: both may answer `/unavailable`.

## 6. Plain data (the only thing that crosses the boundary or is persisted)

Integers, reals, booleans, `null`, strings, literal names, arrays and dictionaries with
name or string keys, nested to depth 16, at most 4 MiB encoded. No procedures, files,
objects of `lib/oop.ps` or marks. The host stores snapshots as JSON:
names are `{"$n":"x"}`, strings are JSON strings, dicts are objects. Persisted data is
never executed. Snapshots carry `/schema` (int) and the app migrates old ones in
PostScript (`sdk/kernel.ps`, `gd-migrate`).

## 7. Packages and manifests

A package is a directory with `manifest.toml`. Discovery reads manifests only; nothing in
a package runs until the app loads its entry file.

```toml
[package]
id = "backgammon"            # lowercase, [a-z0-9_-]{1,40}
kind = "game"                # app | game | persona | room | theme | policy
version = "0.1.0"
name = "Backgammon"
summary = "The classic race game with the doubling cube."
tags = ["board", "dice", "two-player"]
license = "MIT OR Apache-2.0"
entry = "game.ps"            # relative, no "..", must exist

[requires]
contract = 1                 # runtime contract version
pscat = ">=0.8.0"
extensions = ["lib/oop.ps", "lib/canvas.ps"]   # non-standard libraries it runs
packages = { }               # id = "semver range"
services = []                # services its code may request

[state]
schema = 1
```

Kind-specific tables (`[game]`, `[persona]`, `[room]`) are in the other contracts. The host
validates ids, paths (inside the package, no symlink out), versions and required fields,
and hands each manifest to the app as a dict with name keys and an added `/root`
(`(games/backgammon/)`). Package roots: `games/`, `personas/`, `rooms/`, `themes/`,
`policies/` under the application root, then the user package directory
(`~/Library/Application Support/GamingDen/packages/<kind>s/`), mounted read-only.

Entry files are loaded with `run` inside a kernel wrapper that gives the package a
dictionary of its own and records what it registers (`sdk/base.ps`: `gd-load-package`).

## 8. Layers

`gd-layers` (an array of names, back to front, defined by the app) lists the layers; the
host keeps one pixel buffer per layer and composites them. `gd-paint` paints the layer
named by `gd-layer` on a transparent page. Initial layers: `/room` (static room and
furniture), `/board` (board, pieces, dice), `/actors` (avatars), `/ui` (controls, text,
overlays). All layers start damaged.

## 9. Budgets and trust (prototype)

The host sets interpreter limits per call: 200 M steps and 2 s for a dispatch, 400 M steps
and 2 s for a paint, 512 MiB interpreter memory; file reads are confined to the
application root and the user package directory; there is no file write, network or
process operator. Packages share one interpreter, so a package can read another's
dictionaries: **GamingDen 0.1 runs trusted local packages only.** See
docs/security.md.

## 10. Headless and test modes of `gdhost`

```sh
gdhost run [--root DIR] [--data DIR] [--set k=v]...       # the window
gdhost shot --out a.png [--script events.jsonl] [--ticks N]  # no window: feed events, save the composite
gdhost script events.jsonl [--save-at-end]                # no window, print log lines; exit 0/1
gdhost catalog [query...]                                 # list or search manifests
gdhost memory list|export|forget ...                      # inspect and edit memories
```

`events.jsonl`: one JSON event per line in the shape of section 4 (`{"Name":"Down","X":10,"Y":20}`),
plus `{"Name":"Tick","ticks":30}`; time advances only by ticks, so scripts are deterministic.
In `shot` and `script` modes speech and inference use the deterministic fake adapters
unless `--live-services` is given.

## 11. Corrections recorded after integration (2026-12-22)

Found when the contract was checked against the code. The code is the behaviour; a
drift check is ledger issue GD-2.

- Layers in use: `/room /board-bg /board /actors /ui`. A presentation that answers
  `/paint-static`, `/paint-dynamic` and `/root-canvas` has its static art painted once on
  `/board-bg`; otherwise the whole board paints on `/board`.
- The host also provides a test-only `debug` service and `speech stop-listen`.
- `gdhost` has more than section 10 lists: `bench`, `memory edit`, and the options
  `--deny`, `--grant`, `--fresh`, `--seed`, `--scale`, `--probe`, `--paint`. See
  `host/README.md`, which is the reference for the command line.
- A manifest reaches PostScript as a dictionary with the `[package]` fields at the top
  level and each other table under its own name; values are strings, not names.
- Inference is off unless chosen: `GAMINGDEN_LLM` defaults to `none`.
