# gdhost: the native host for GamingDen

GamingDen is a PostScript application. `gdhost` is the small native runtime
underneath it: one persistent [PSCat](https://crates.io/crates/pscat) 0.8.0
interpreter, a window, storage and a handful of outbound services. The
contract it implements is `docs/contracts/runtime.md`; this file documents
the host itself.

```sh
scripts/setup.sh        # pinned pscat CLI into .tools/, release build of the host
scripts/run.sh          # build if needed, then: host/target/release/gdhost run --root .
cd host && cargo test   # unit tests and end-to-end tests against tests/host/miniapp
```

## Command line

```sh
gdhost run [--root DIR] [--data DIR] [--set k=v]... [--fresh] [--print-fps] [--scale S]
gdhost shot --out a.png [--script events.jsonl] [--ticks N] [--scale S] [--probe X,Y]...
gdhost script events.jsonl [--save-at-end] [--paint]
gdhost bench --ticks N [--script events.jsonl] [--scale S] [--full]
gdhost catalog [--invalid] [terms...]
gdhost memory list   [--owner O] [--kind K]
gdhost memory export [--owner O] [--out FILE]
gdhost memory forget (--id N | --owner O)
gdhost memory edit ID [--text T] [--importance X] [--subject S] [--kind K]
```

| Mode | What it does |
|---|---|
| `run` | The window. 30 Hz ticks, pointer and key events, autosave every 30 s and on quit. `--print-fps` (or `GAMINGDEN_STATS=1`) logs every 5 s: average dispatch ms, paint ms per layer, frames composited and presented, resident memory. |
| `script` | No window. Feeds `events.jsonl`, prints every `gd.log` line on stdout (host diagnostics go to stderr), exits 1 if any error escaped the app. `--paint` also repaints damaged layers after each tick and prints paint statistics; `--save-at-end` stores the snapshot. |
| `shot` | No window. Feeds the script, runs `--ticks N` more ticks (default 1), paints every layer and writes the composite PNG (1280x800 times `--scale`). `--probe X,Y` prints the composite colour at a stage point, for tests. |
| `bench` | No window. Paints after every tick and reports the same numbers as `--print-fps`. `--full` repaints every layer every tick (the worst case). Default scale 2 (a Retina window). |
| `catalog` | Lists valid packages as `id kind version name summary` (tab separated); terms must all match id, name, summary or tags, case-insensitively. `--invalid` lists rejected packages with the reason. |
| `memory` | Inspect, correct, export (JSON) and delete character memories in the data directory. |

Options for every app mode: `--root DIR` (the application root, default `.`),
`--data DIR`, `--set k=v` (lands in `config /args`), `--fresh` (ignore a
stored snapshot), `--seed N`, `--deny SERVICE` (withhold a capability),
`--grant debug` (a test-only service with `sleep` and `echo`),
`--live-services` (headless modes: real providers instead of the fakes).

`events.jsonl` has one JSON event per line in the shape of the contract's
section 4: `{"Name":"Down","X":10,"Y":20}`, `{"Name":"Key","Key":"Char","Char":"a","Mods":["shift"]}`,
`{"Name":"Tick","ticks":30}`. `Name`, `Key`, `What` and the items of `Mods`
are given as plain strings and become names; anything else uses the plain
data mapping below. Blank lines and lines starting with `#` are skipped.

**Headless runs are deterministic.** Host time advances only with `Tick`
lines (`now = ticks * 1000 / 30`). Before each tick, and at the end, the
host waits for every worker and delivers the results. Inference is the fake
adapter, speech is silent timing on the host clock, `clock wall` answers
`2026-12-22T14:00:00`, and nothing is persisted unless `--data DIR` is given
(a private in-memory database is used instead).

## Native operators

The host registers exactly five operators. Everything else is PostScript.

| Operator | Stack | Why PostScript cannot supply it |
|---|---|---|
| `gd.request` | `dict -- id` | Starts an asynchronous service call on a host thread. An interpreter has one thread and no way out of its sandbox: no sockets, no processes, no database, no audio device. Raises `invalidaccess` when the service is not granted, `limitcheck` when 32 requests are already in flight, `typecheck` when the operand is not a request dict of plain data. |
| `gd.cancel` | `id --` | Cancels a request that lives on another thread, killing its child process if it has one. A `/Service` event with `/error /cancelled` follows. Unknown ids are ignored. |
| `gd.damage` | `layer --` | The pixel buffers of the layers belong to the host. Only the host knows which buffers are stale and only it can skip repainting the others. |
| `gd.log` | `string --` | A diagnostic line on the host's stderr and in `gdhost.log`. PSCat's `print` writes to stdout only and the file operators cannot write (no write root is granted). |
| `gd.quit` | `--` | Asks the host to save the snapshot, run `gd-unload` and close the window: the process and the window are the host's. |

A request is `<< /service /storage /op /get /payload << ... >> /timeout 20000 >>`.
The answer arrives as one or more `/Service` events before the next `/Tick`.
A known service with an unknown op, or a malformed payload, answers
`/error /invalid`.

### How the host calls the app

- Load: the working directory is the application root; the host runs
  `(app.ps) run`, then pushes the config dict and runs `gd-init`.
- `gd-dispatch`: the event dict is the only operand on the stack. Whatever
  the call leaves on the operand stack is cleared (reported once).
- `gd-paint`: runs through PSCat's `redraw_named`: `/gd-layer` is defined in
  the current dictionary, the page is erased to transparent, the graphics
  state is reset, and the call runs between `save` and `restore`, so VM
  changes made while painting are undone.
- `gd-save`: must leave one dict of plain data. `gd-unload`: optional.
- After an error the operand stack is cleared and any dictionaries the
  failed call left open are closed; the log line carries the PostScript
  error name, the command, the file and line, and the backtrace.
- Three consecutive paint failures of one layer put up a host error screen
  with the error text; the host retries that layer once a second and returns
  to the app's picture as soon as no layer is failing. Failures are counted
  per layer, and a repeated identical failure is logged three times, not
  every frame.
- What the app writes with `print`, `=`, `==` or `pstack` appears on the
  host's stderr (and in `gdhost.log`) with a `[ps]` prefix. stdout carries
  only `gd.log` lines in `script` mode.

### Window, scale and resizing

The window opens at 1280x800 logical units, or smaller, in the same shape, on a
display without room for that (`first_fit` in `src/window.rs`).
The stage is rendered at the window's scale when it opens
(2 on a Retina display, 1 on a standard one, less where the window had to shrink; `--scale S` fixes it). PSCat
0.8.0 fixes a page's scale when the interpreter is constructed
(`Interp::with_page_scaled`) and has no call to change it afterwards, and
the interpreter cannot be replaced without losing the app's state. So a
resize does not re-render at a new scale: the composite is letterboxed to
keep 1280:800 and resampled (bilinear) to the window. A window at its
opening size is a straight copy. Pointer positions are converted to stage
units through the same letterbox.

### Budgets

Per call: 200 M steps and 2 s for a dispatch (also `gd-save`, `gd-unload`),
400 M steps and 2 s for a paint, 512 MiB of interpreter memory growth.
Loading `app.ps` and `gd-init` get 4 G steps and 60 s. File reads are
confined to the application root and `DATA/packages`.

## Services

| Service | Notes |
|---|---|
| `storage` | `put get append read` over SQLite. Runs in request order on one worker, so a `put` followed by a `get` sees the value. `read` defaults: `/from 1 /limit 100` (at most 1000). |
| `memory` | `remember recall forget list export`. The id is an integer the host assigns. `recall` ranks by full-text match (FTS5 bm25, porter stemming) combined with importance and recency, always filtered by `/owner`, optionally by `/kinds` and `/subject`; an empty `/query` returns the most important and recent. Each recalled record carries `/score`. A query with no match returns an empty array. |
| `inference` | `chat`. See the adapters below. `/max-tokens` defaults to 300. |
| `speech` | `speak`, `stop`, `listen`, `stop-listen`. See below. |
| `audio` | `play`: `assets/sounds/NAME.wav` under the application root through the first player found (`afplay`, `paplay`, `pw-play`, `aplay`), if the file exists; otherwise `true` and silence. |
| `catalog` | `rescan`: the new `/catalog` array. |
| `clock` | `wall`: `<< /iso (2026-12-22T14:00:00) /epoch int >>`, local time. |

### Inference adapters

`GAMINGDEN_LLM` chooses: `none` (the default), `auto`, `anthropic`, `openai`,
`claude-cli` or `fake`. Unset, the host uses `openai` if `GAMINGDEN_LLM_URL` is set
and otherwise `none` (requests answer `/error /unavailable`), so nothing leaves the
machine unless a provider is chosen. `auto` picks `anthropic` if a key is set, else
`openai` if a URL is set, else `claude-cli` if a `claude` binary is on `PATH`.

| Adapter | How |
|---|---|
| `anthropic` | `POST https://api.anthropic.com/v1/messages` with `x-api-key` and `anthropic-version: 2023-06-01`; body `{model, max_tokens, system, messages}` plus `tools` when given. For Haiku models the body also carries `thinking: {"type":"disabled"}`: Haiku 5.5 thinks by default, which would spend the small `max_tokens` of a table-talk reply and add latency. Other models keep their default thinking and get `max_tokens` of at least 2048 (see `GAMINGDEN_LLM_THINKING`). Text is read from content blocks of type `text`, tool calls from `tool_use` blocks; a `refusal` stop reason answers `/error /failed`. One retry on 429 and 5xx. |
| `openai` | `POST {GAMINGDEN_LLM_URL}/v1/chat/completions`, for any OpenAI-compatible server such as llama.cpp. |
| `claude-cli` | `claude -p --model haiku --output-format text --tools ""` with the system prompt and the conversation on stdin. No tools, no session files. |
| `fake` | `Fake reply xxxxxxxx.` where the digits are the FNV-1a hash of the last user message. Used by the headless modes. |

Requests carry a deadline (`/timeout`). In headless runs it is wall-clock
time, not tick time.

HTTP goes through a `curl` child process so a request can be cancelled and
its timeout enforced by killing it. Keys are handed to curl on stdin, never
on a command line, and are never logged.

### Speech

`speak` takes `/text /voice /rate /actor`. `/voice` is a voice name or the
persona's `<< /engine /name /rate >>` dict. Engines fall back in the order
flite, `say`, none, starting from the requested engine:

- **flite**: `flite -voice NAME -psdur -f /dev/stdin -o out.wav`. The phoneme
  timings become visemes (`AA O EE FV MBP mid rest`, psavatar's table) and
  the WAV gives a 30 Hz loudness envelope in 0..1.
- **say**: macOS `say` to a WAV file. Envelope only, no visemes.
- **none**: no audio. The duration is 60 ms per character and the envelope
  is empty, so the mouth can still move procedurally.

The first part, `<< /started now-ms /duration ms /visemes [[t-ms name] ...] /envelope [...] /engine name >>`
with `/final false`, is sent when playback starts (the same players as `audio`; the clip is first raised to near full scale, at most three times); the final part
`<< /done true >>` when it ends. One utterance per actor: a new `speak` for
the same actor, or `stop`, ends the current one, whose request then finishes
with `<< /done true /stopped true >>`. Different actors may overlap. For a
`speak` the request timeout bounds the time until playback starts; after
that the bound is the clip's duration plus 5 s.

`listen` records with `ffmpeg -f avfoundation -i ":0"` until `stop-listen`
or `/max-ms` (default 8000) and transcribes with `whisper-cli`. Without
ffmpeg, whisper-cli and a model it answers `/error /unavailable`.

## Plain data and JSON

Only plain data crosses the boundary or is stored: integers, reals,
booleans, `null`, strings, literal names, arrays and dictionaries, nested at
most 16 deep and at most 4 MiB encoded. In JSON a name is `{"$n":"x"}`, a
string is a JSON string, a dictionary is an object. A string that is not
valid UTF-8 is stored as `{"$b":"<hex>"}` so no byte is lost. Dictionary
keys come back as names. Stored data is never executed: what is read back is
strings, literal names and literal arrays.

## Packages

The host scans `games/ personas/ rooms/ themes/ policies/` under the
application root, then the same directories under `DATA/packages/`. A
package is skipped, with a log line, when its id does not match
`[a-z0-9_-]{1,40}`, its kind is unknown or does not match its directory, its
version is not `MAJOR.MINOR.PATCH`, `entry` is absolute, contains `..`, is
missing or resolves through a symlink to outside the package, the package
directory itself is a symlink out of its root, `requires.contract` is not 1,
`requires.pscat` does not admit 0.8.0, or an id is already taken.

Each manifest reaches the app as a dict: every TOML table under its own name
(`/package /requires /state /game ...`), the `[package]` fields repeated at
the top level (`/id /kind /version /name /summary /tags /license /entry`),
and `/root` (`(games/backgammon/)`, or an absolute path ending in `/` for a
user package). TOML strings stay strings.

## Environment variables

| Variable | Meaning |
|---|---|
| `GAMINGDEN_DATA` | Data directory (overridden by `--data`). |
| `GAMINGDEN_STATS` | `1`: the same as `--print-fps`. |
| `GAMINGDEN_LLM` | `none` (default: nothing leaves the machine), `auto` (detect: Anthropic key, local URL, then the `claude` CLI), `anthropic`, `openai`, `claude-cli`, `fake`. With it unset, a `GAMINGDEN_LLM_URL` alone selects `openai`. |
| `GAMINGDEN_LLM_MODEL` | Model id. Default `claude-haiku-5-5` (anthropic), `haiku` (claude-cli), `default` (openai). |
| `GAMINGDEN_LLM_URL`, `GAMINGDEN_LLM_KEY` | Base URL and optional bearer key of the OpenAI-compatible server. |
| `GAMINGDEN_LLM_THINKING` | `off` sends `thinking: {"type":"disabled"}`, `default` sends nothing. Unset: off for Haiku models, default for the rest. |
| `ANTHROPIC_API_KEY` | Key for the anthropic adapter (`ANTHROPIC_AUTH_TOKEN` is accepted as a bearer token; `ANTHROPIC_BASE_URL` overrides the endpoint). |
| `GAMINGDEN_TTS` | Engine the speech fallback starts from: `flite`, `say`, `none`. |
| `GAMINGDEN_FLITE` | Path to the flite binary. Otherwise `flite` on `PATH`, then psavatar's build. |
| `GAMINGDEN_WHISPER`, `GAMINGDEN_WHISPER_MODEL` | whisper-cli binary and model for `listen`. |

## Data directory

`~/Library/Application Support/GamingDen/` unless `--data DIR` or
`GAMINGDEN_DATA` says otherwise. The database uses SQLite's write-ahead log, or a
rollback journal where the log cannot work (a ChromeOS removable drive).

```
gamingden.db        SQLite: kv (ns, key, json, at), logs (log, seq, json, at),
                    memories + memories_fts (FTS5 over text and subject)
gdhost.log          host and gd.log lines (rotated to gdhost.log.1 at 5 MiB)
packages/           user packages, read-only to the app:
  games/ personas/ rooms/ themes/ policies/
```

The app's snapshot is the `kv` row `ns = app`, `key = snapshot`.

## Source layout

| File | Role |
|---|---|
| `src/runtime.rs` | The interpreter: load, operators, dispatch, paint, composite, snapshot, budgets. |
| `src/window.rs` | winit event loop, softbuffer presentation, letterboxing, input mapping. |
| `src/headless.rs`, `src/cli.rs` | `script`, `shot`, `bench`, `catalog`, `memory`. |
| `src/services.rs` | Request ids, workers, timeouts, cancellation, backpressure, capabilities. |
| `src/store.rs` | SQLite storage and memory. |
| `src/inference.rs`, `src/speech.rs`, `src/wav.rs`, `src/proc.rs` | Adapters, speech engines, child processes. |
| `src/manifest.rs`, `src/plain.rs` | Package validation; plain data and JSON. |
| `tests/e2e.rs` | The real binary against `tests/host/miniapp`. |
