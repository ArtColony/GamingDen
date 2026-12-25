# Runtime contract v1: application, host and services

Status: normative for GamingDen 0.1. Owner: integration lead. Change it by PR that updates
host, `sdk/kernel.ps` and this file together. `python3 tests/contracts.py` compares the
operators, services and ops, commands and options, and manifest fields named here (and in
the other two contracts) with the code, both ways.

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
| `gd-save` | `-- dict` | Return the snapshot: plain data only (section 6). When it is called is below. |
| `gd-unload` | `--` | Before the interpreter is dropped. |

The host does not start an app without the first three; `gd-save` and `gd-unload` are
optional. `gdhost run` calls `gd-save` every 30 s (autosave), after `gd.quit` and when the
window is closed; `gdhost script` after `gd.quit` or with `--save-at-end`; `shot` and `bench`
never. So `gd-save` must not end anything: the app may go on after it.

Restore is not a separate call: the snapshot is handed to `gd-init` as `config /snapshot`.

An error escaping `gd-dispatch` or `gd-paint` is logged by the host with the PSCat error
details; the host clears the operand stack, closes the dictionaries that a dispatch left open,
and continues. Three consecutive paint failures of one layer show a host error screen. The
app stays loaded, the host tries that layer again once a second, and the screen goes away
when no layer is failing.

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

The window sends only the left mouse button, and at most one `/Move` a frame (one more before
a `/Down` or `/Up`).

## 5. Native operators (complete list)

The host registers exactly these. Each exists because PostScript cannot reach outside
the interpreter by itself.

| Operator | Stack | Why native |
|---|---|---|
| `gd.request` | `dict -- id` | Starts an asynchronous service call on a host thread. Raises `invalidaccess` when the service is not granted, `limitcheck` when 32 requests are already in flight (backpressure) or the request is over the depth or size of section 6, `typecheck` when it is not a request dict of plain data. |
| `gd.cancel` | `id --` | Cancels a request; a `/Service` event with `/error /cancelled` follows. Unknown ids are ignored. |
| `gd.damage` | `layer --` | Tells the host a layer's pixels are stale. The host repaints only damaged layers. |
| `gd.log` | `string --` | Diagnostic line on the host's stderr and log. |
| `gd.quit` | `--` | Ask the host to save and exit. |

A request dict: `<< /service /inference /op /chat /payload << ... >> /timeout 20000 >>`.
`/timeout` is ms, default 30000, clamped to 1 to 600000; expiry yields `/error /timeout`. For
`speak` it bounds the time until playback starts. Payloads and results are
plain data (section 6). Errors: `/timeout /cancelled /unavailable /denied /invalid /failed`.

When the app runs under a host without these operators (plain `pscat` for tests, psanim
for films) `sdk/base.ps` supplies PostScript stand-ins: a request is queued and
`sdk/kernel.ps` answers it with `/error /unavailable` on the next tick; cancel, damage, log
and quit do nothing.

**Refused requests.** `gd.request` raises when it refuses a request and no event follows.
`gd-call` (`sdk/kernel.ps`) never raises: for whatever reason the request was refused, it
returns a negative id, which no other request gets, and the callback gets exactly one
event, `/ok false /error /denied /final true`, when `gd-kernel-dispatch` next handles a
`/Tick`. A request made while a tick's answers are being delivered waits for the tick after
it, so a callback that always asks again is called once per tick. The same holds for requests to the stand-ins, with
positive ids and `/unavailable`. There is no limit on how many wait. `gd-cancel-call` on a
refused request does nothing: its `/denied` answer still comes.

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
| | `list` `export` | `/owner`, `/kind` optional | array, newest first |
| `inference` | `chat` | `/system` string, `/messages` [<< /role /content >>], `/max-tokens`, `/tools` optional | `<< /text (...) /tool-calls [ ] /provider (...) >>` |
| `speech` | `speak` | `/text /voice /rate /actor` | first part `<< /started now /duration ms /visemes [[t-ms name] ...] /envelope [..] >>`, final `<< /done true >>` |
| | `stop` | `/actor` optional | `true` |
| | `listen` | `/max-ms` | `<< /text (...) >>` (push-to-talk; `/unavailable` without a recogniser) |
| | `stop-listen` | | `true`; ends the capture, and the `listen` request then answers with its text |
| `audio` | `play` | `/sound` name, `/gain` | `true` |
| `catalog` | `rescan` | | new `/catalog` array |
| `clock` | `wall` | | `<< /iso (2026-12-22T14:00:00) /epoch int >>` |
| `debug` (test only) | `sleep` | `/ms` | the number of ms, after that time |
| | `echo` | anything | the payload |

Keys, defaults and limits:

- A missing required key answers `/invalid`, as does an op that the service does not have.
  Every key of the `storage` rows is required, except `/value` (`null`), `/from` and `/limit`.
- `read`: `/from` is a sequence number, default 1; `/limit` default 100, at most 1000; oldest
  first.
- `remember`: `/owner` and a `/text` that is not blank are required. A record with the `/id` of
  an existing memory of the same owner replaces it.
- `recall`: `/owner` is required, `/limit` default 6, at most 100. Each record gets `/id` and
  `/score`. An empty `/query` ranks by importance and recency.
- `forget`: `/id`, or `/owner`. With both, the memory must belong to that owner; with
  `/owner` alone all of that owner's memories go. `list` and `export` need `/owner`;
  with `/kind` only memories of that kind. Unlike `recall` they leave nothing out.
- `chat`: at least one message; `/role` is `user` or `assistant`; `/max-tokens` default 300,
  clamped to 1 to 8192. A tool is `<< /name /description /input-schema >>`, a tool call
  `<< /id /name /input >>`.
- `speak`: `/text` at most 4000 bytes; `/voice` a name or the persona's
  `<< /engine /name /rate >>`, and `/engine` may also stand beside it; `/rate` default 1,
  clamped to 0.25 to 4. The first part also has `/engine`, the one used. A new utterance of
  the same `/actor` ends the one before it. An utterance that was ended finishes with
  `<< /done true /stopped true >>`.
- `play`: plays `assets/sounds/<sound>.wav` of the application root. `/gain` default 1,
  clamped to 0 to 2. A sound without a file is silent and also answers `true`; there are no
  sound files in 0.1.

`debug` exists to test timeout, cancel and backpressure. It is refused, and is not in
`config /services`, unless the host is started with `--grant debug`.

Gameplay never waits for `inference` or `speech`: both may answer `/unavailable`.

## 6. Plain data (the only thing that crosses the boundary or is persisted)

Integers, reals, booleans, `null`, strings, literal names, arrays and dictionaries with
name or string keys, nested to depth 16, at most 4 MiB encoded. No procedures, files,
objects of `lib/oop.ps` or marks. The host stores snapshots as JSON:
names are `{"$n":"x"}`, strings are JSON strings, dicts are objects; a string that is not
valid UTF-8 is `{"$b":"<hex>"}`. A dictionary whose only key is `$n` with a string, or `$b`
with hexadecimal digits, therefore reads back as a name or a string: do not use these keys.
Persisted data is never executed. Snapshots carry `/schema` (int). There is no migration of
old snapshots yet: `app.ps` starts fresh when `/schema` is not its own.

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
license = "MIT OR Apache-2.0"  # for people; the host does not check it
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

Kind-specific tables are in the other contracts: `[game]` in pkboardgame section 2,
`[persona]` and `[room]` in social sections 1 and 6. The host does not check them. The host
validates ids, paths (inside the package, no symlink out), versions and required fields,
and hands each manifest to the app as a dict with name keys and an added `/root`
(`(games/backgammon/)`). Package roots: `games/`, `personas/`, `rooms/`, `themes/`,
`policies/` under the application root, then the user package directory
(the same five under `~/Library/Application Support/GamingDen/packages/`), mounted read-only.
When two packages of one kind have the same id, the first in this order is used and the other
is rejected. Of `[requires]` the host checks `contract` and `pscat`. `packages` and `services`
are declarations: their syntax is checked, but nothing looks for the packages or holds a
package to its services. No code loads a `theme` package yet.

Entry files are loaded with `run` inside a wrapper that gives the package a dictionary of
its own (`gd-load-package` in `sdk/base.ps`); `gd-package` in `sdk/kernel.ps` finds the
manifest, loads the package once and keeps that dictionary.

## 8. Layers

`gd-layers` (an array of names, back to front, defined by the app) lists the layers; the
host keeps one pixel buffer per layer and composites them. `gd-paint` paints the layer
named by `gd-layer` on a transparent page. Layers of `app.ps`: `/room` (static room and
furniture), `/board-bg` (the board's static art), `/board` (pieces, dice; the whole board when
the presentation does not split it, section 11), `/actors` (avatars), `/ui` (controls, text,
overlays). All layers start damaged.

## 9. Budgets and trust (prototype)

The host sets interpreter limits per call: 200 M steps and 2 s for a dispatch, 400 M steps
and 2 s for a paint, 512 MiB interpreter memory. `gd-save` and `gd-unload` have the budget of
a dispatch. Loading `app.ps` and `gd-init` have 4 G steps and 60 s each. File reads are
confined to the application root and the user package directory. There is no file write, network or
process operator. Packages share one interpreter, so a package can read another's
dictionaries: **GamingDen 0.1 runs trusted local packages only.** See
docs/security.md.

## 10. Headless and test modes of `gdhost`

```sh
gdhost run                              # the window
gdhost shot --out a.png                 # no window: feed events, save the composite
gdhost script events.jsonl              # no window, print log lines; exit 0/1
gdhost bench --ticks N                  # no window: paint after every tick, report the times
gdhost catalog [query...]               # list or search manifests
gdhost memory list|export|forget|edit   # inspect, correct, export and delete memories
gdhost help                             # the synopsis
```

| Option | Commands | Meaning |
|---|---|---|
| `--root DIR` | all but `memory` | Application root, default `.` |
| `--data DIR` | all | Data directory. Without it `run`, `catalog` and `memory` use the user's, and `shot`, `script` and `bench` persist nothing |
| `--set k=v` | `run shot script bench` | An entry of `config /args`; repeatable |
| `--fresh` | `run shot script bench` | Ignore a stored snapshot |
| `--seed N` | `run shot script bench` | `config /seed`. Default: random in `run`, 123456789 in the others |
| `--scale S` | `run shot script bench` | Pixels per stage unit. Default: the display's in `run`, 1 in `shot` and `script`, 2 in `bench` |
| `--deny SERVICE` | `run shot script bench` | Withhold a service; repeatable |
| `--grant debug` | `run shot script bench` | Add the test-only service |
| `--live-services` | `shot script bench` | Real providers instead of the deterministic fakes |
| `--script FILE` | `shot script bench` | The events to feed |
| `--ticks N` | `shot bench` | Ticks to run after the script. Default 1 in `shot`, 300 in `bench` |
| `--out FILE` | `shot`, `memory export` | Where to write |
| `--probe X,Y` | `shot` | Print the composite's colour at a stage point; repeatable |
| `--save-at-end` | `script` | Store the snapshot when the script ends |
| `--paint` | `script` | Repaint damaged layers after each tick, print paint statistics |
| `--full` | `bench` | Repaint every layer every tick |
| `--print-fps` | `run` | Log frame statistics |
| `--quit-after N` | `run` | For tests, and not in `--help`: leave after N ms |
| `--invalid` | `catalog` | List the rejected packages with the reason |
| `--owner O` | `memory list`, `export`, `forget` | Only this owner's memories |
| `--kind K` | `memory list`, `export`, `edit` | Filter by kind; for `edit`, the new kind |
| `--id N` | `memory forget`, `edit` | The memory (also accepted without `--id`) |
| `--text T` `--importance X` `--subject S` | `memory edit` | The new values |
| `--help` `-h` | in place of a command | The same as `help` |
| `--version` `-V` | in place of a command | Host, contract and pscat versions |

`host/README.md` describes the output of each command.

`events.jsonl`: one JSON event per line in the shape of section 4 (`{"Name":"Down","X":10,"Y":20}`),
plus `{"Name":"Tick","ticks":30}`; time advances only by ticks, so scripts are deterministic.
In `shot` and `script` modes speech and inference use the deterministic fake adapters
unless `--live-services` is given.

## 11. Corrections recorded after integration (2026-12-22)

Found when the contract was checked against the code. The code is the behaviour.

- Layers in use: `/room /board-bg /board /actors /ui`. A presentation that answers
  `/paint-static`, `/paint-dynamic` and `/root-canvas` has its static art painted once on
  `/board-bg`; otherwise the whole board paints on `/board`.
- A manifest reaches PostScript as a dictionary with the `[package]` fields at the top
  level and each other table under its own name; values are strings, not names.
- Inference is off unless chosen: `GAMINGDEN_LLM` defaults to `none`.
