# Upstream issues: drafts

**Filed on 2026-12-22** with the owner's go-ahead. The text below is the draft each was filed from.
N-1 (a note on psanim PR #716) was not posted: it asked for nothing.
Agora issues are listed in [../architecture/AGORA-REQUIREMENTS.md](../architecture/AGORA-REQUIREMENTS.md) section 7.

| Draft | Filed as |
|---|---|
| P-1 | https://github.com/PSCatLabs/pscat/issues/1845 |
| V-1 | https://github.com/PSCatLabs/psavatar/issues/13 |
| V-2 | https://github.com/PSCatLabs/psavatar/issues/14 |
| V-3 | https://github.com/PSCatLabs/psavatar/issues/15 |
| N-2 | https://github.com/PSCatLabs/psanim/issues/720 |
| P-2..5 | https://github.com/PSCatLabs/pscat/issues/1813#issuecomment-7971847181 |

Existing upstream issues were searched on 2026-12-22 (read-only, `gh issue list` and
`gh search issues`). Where an open issue already covers a need, the draft is a **comment
on that issue**, not a new issue. Evidence refers to
[compatibility.md](compatibility.md).

| Draft | Repo | Kind | Relates to | Blocks GamingDen? |
|---|---|---|---|---|
| [P-1](#p-1) | pscat | new issue | milestone `0.9.0`; #1813 item 0.3; closed #1825, #1826, #1827 | Stable release (GD-23) |
| [P-2](#p-2) | pscat | comment | #1813 item 2.1 | No |
| [P-3](#p-3) | pscat | comment | #1813 item 1.4 | No |
| [P-4](#p-4) | pscat | comment | #1813 item 2.5 | No |
| [P-5](#p-5) | pscat | comment | #1813 items 4.1 to 4.3; #1790; #1791; #1670 | Third-party packages (GD-29) |
| [V-1](#v-1) | psavatar | new issue | #5, #6, #8 | Stable release (GD-23) |
| [V-2](#v-2) | psavatar | new issue | #5, #7 | No |
| [V-3](#v-3) | psavatar | new issue | #1 (M5, M6 of its milestones) | No |
| [N-1](#n-1) | psanim | comment | PR #716 | No |
| [N-2](#n-2) | psanim | new issue | #655 item 2; pscat #1813 item 2.2; #358; pscat #1663 | No |

Not drafted, and why: retained canvases (covered by pscat #1813 item 2.5, and GamingDen
does not need them: ADR 0005); object serialisation (pscat #1813 items 2.3, 2.4;
GamingDen persists plain data instead: ADR 0007); an async service bridge in pscat
(GamingDen's five operators use the released `register_operator`; nothing is missing
upstream).

---

## pscat

### P-1

**Title:** Release the live-surface libraries (`oop`, `canvas`,
`events`, `timeline`): a downstream application is vendoring them from `main`

**Repo:** PSCatLabs/pscat. **Kind:** new issue, milestone `0.9.0` (open, 46 issues at
the time of the search).

**Body:**

GamingDen (a PostScript application on a native host, github.com/ArtColony/GamingDen) builds
its UI, input routing and animation on `lib/oop.ps`, `lib/canvas.ps`, `lib/events.ps`
and `lib/timeline.ps`. These are on `main` (#1825, #1826, #1827, all closed; `oop.ps` earlier) and not in
v0.8.0:

- `git show v0.8.0:lib/oop.ps` fails; the file is present at `cea3fdc0`.
- The latest release is v0.8.0 (2026-12-04); `main` is 59 commits ahead of it.

They are pure PostScript and run unchanged on the released engine. Probe (in an export
of pscat at `cea3fdc0`, with the released 0.8.0 binary):

```sh
pscat --read-root . --headless examples/canvas_frame.ps     # ok
pscat --read-root . --headless examples/events_radio.ps     # ok
pscat --read-root . --headless examples/timeline_board.ps   # ok
```

So GamingDen pins the engine to the released crate (`pscat = "=0.8.0"`) and vendors the
four files (plus `functional.ps`, `aspect.ps` at the same commit) as an explicit
temporary development pin. Its stable release is blocked until a pscat release embeds
them.

Requests:

1. Confirm the four libraries ship embedded in 0.9.0 (epic #1813 item 0.3 implies it).
2. If 0.9.0 is not near, consider whether a 0.8.x release could carry the libraries
   alone, since they need no engine change.
3. State the compatibility promise for their public names once released, so a consumer
   can declare `pscat = ">=0.9.0"`.

**Acceptance criteria:**

- A tagged pscat release in which `(lib/oop.ps) run`, `(lib/canvas.ps) run`,
  `(lib/events.ps) run`, `(lib/timeline.ps) run` resolve to embedded copies with no
  `--read-root`.
- The three example programs above run on that release's binary.
- The changelog names the libraries as released API.

This is a release step and needs the owner's approval per `SDLC.md`; it is filed as a
request, not as work an agent can merge.

### P-2

**Comment on pscat #1813**, item 2.1 "Interactive programs: a call
that keeps what it changes":

A data point from a downstream host. GamingDen's `gdhost` embeds the released
`pscat` 0.8.0 crate and runs a persistent application with the API as released: one
`Interp` kept alive; each input event is delivered with `run_source` (definitions and
state persist between calls); painting uses `redraw_named` (pure, under
`save`/`restore`). Five host operators are registered with `register_operator`. No
engine change was needed.

What this does not cover, and item 2.1 may still want: the same through the C ABI
(#1663 item 1, host operators), the CLI and the browser; and a budgeted
`apply_event`-style call that reports "state revision | rejected | exhausted" (wording
from Agora's pscat brief). If useful, GamingDen's runtime contract (lifecycle
procedures `gd-init`, `gd-dispatch`, `gd-paint`, `gd-save`; plain-data events) can be
contributed as a worked example.

### P-3

**Comment on pscat #1813**, item 1.4 "A small widget set and
layout":

GamingDen needed a button, a scrolling transcript, a one-line text input with focus and
a label on top of `lib/canvas.ps` and `lib/events.ps`, and wrote them as `sdk/ui.ps`
(about 200 lines of PostScript). Findings that may inform 1.4: word wrap and ellipsis fitting are needed by
every text widget (`ui-wrap`, `ui-fit`); a text input needs the `/Key` event to carry
both a key name and the UTF-8 text; widgets need a way to tell the host their pixels are
stale that is not tied to one host. The file is offered as input or as a starting point;
no new issue is requested.

### P-4

**Comment on pscat #1813**, item 2.5 "Measure repainting, then decide
on remembered canvases":

GamingDen avoided the question by caching one level up: the application declares named
layers, the host keeps a pixel buffer per layer and repaints only layers the application
marks damaged (GamingDen ADR 0005). Canvases stay unretained. Measurements of repaint
cost per layer with one to four animated avatars will be posted here when taken (they
are not taken yet). No new issue is requested.

### P-5

**Comment on pscat #1813**, phase 4 (items 4.1, 4.2, 4.3):

A concrete requirement from a downstream application. GamingDen loads third-party
packages (games, personas) into one interpreter. With #1790 and #1791 open (dictionary
and array access flags not enforced) there is no way to give a package a dictionary it
cannot escape, so GamingDen 0.1 is restricted to trusted local packages. What would lift
the restriction, in order of preference:

1. Many interpreters in one host with bounded per-interpreter memory (#1670) and a cheap
   start, so each package gets its own interpreter and the host passes plain data
   between them. Needed numbers: start time and resident memory of an `Interp` with the
   live libraries loaded.
2. Enforced `readonly`/`noaccess` on dictionaries plus a way to run a procedure with a
   restricted dictionary stack.

No new issue is requested; this records a consumer for phase 4.

---

## psavatar

psavatar has no release and no tag (`publish = false`); its open issues are numbered 1
to 12. Related: #5 "Extract individually loadable PostScript characters and shared
drawing modules", #6 "Drive the native cast, renderer and gallery from a versioned avatar
catalog", #8 "Ship a self-documenting illustration library and portable character
starter", #7 "Share named expressions and placement anchors across illustration and
playback".

### V-1

**Title:** First tagged release with versioned character packages

**Repo:** PSCatLabs/psavatar. **Kind:** new issue. Relates to #5, #6, #8.

**Body:**

GamingDen uses psavatar characters as PostScript packages (`cast/<id>/load.ps`,
`model.ps`, `avatar.json`, with `lib/core.ps`, `lib/expressions.ps`, `lib/features/`,
`lib/styles/`). They were exported with `scripts/package.py` at commit
`47eead1e51da605d31747353ae7ed12789fc166b`, because there is no tag or release to pin.
Three packages loaded into one released pscat 0.8.0 interpreter and two drawn side by
side with different directions in 47 ms (GamingDen probe C).

A consumer cannot state which psavatar it is compatible with. Requests:

1. A first tag (for example `v0.1.0`) and a changelog.
2. A version field in each exported package and in the shared library, written by
   `scripts/package.py`, so a loader can refuse an incompatible pair.
3. A statement of what is stable in the package format: the fixed `lib/...` and
   `cast/...` paths, the direction dictionary keys, the nine expression names, the
   mouth and viseme table.
4. The export as a release asset, so consumers do not need a checkout.

**Acceptance criteria:**

- A tag and a GitHub release with exported packages attached.
- `avatar.json` (or `load.ps`) carries the package version and the library version it
  needs; loading a mismatched pair fails with a clear error.
- `bash scripts/check-packages.sh` covers the version check.

Publishing a release needs the owner's approval; this is a request.

### V-2

**Title:** An embeddable pose evaluator in PostScript, so a host can
run several actors without the Rust library (offer: GamingDen's `sdk/actor.ps`)

**Repo:** PSCatLabs/psavatar. **Kind:** new issue. Relates to #5, #7.

**Body:**

psavatar's pose evaluation (idle layer from seeded noise, expression targets eased in,
gesture holds, visemes through the mouth table) lives in Rust (`src/lib.rs`), and the
native host renders through one psanim `Movie` per stage. A PostScript application that
embeds characters cannot use it without linking the crate and adopting its timeline.

GamingDen reimplemented the evaluator in PostScript as class `Actor`
(`sdk/actor.ps`, tests in `tests/actor/`): `/tick`, `/cue` (expression, gesture, mood, state), `/perform`,
`/look-at`, `/speak` (from a duration, visemes and envelope), `/stop`, `/pose` (the
direction dictionary `Avatar draw` takes). Differences from the Rust evaluator are
listed in GamingDen's ADR 0004.

Offer: contribute `sdk/actor.ps` upstream as an optional library (for example
`lib/actor.ps`), with a test that compares its poses with the Rust evaluator on a
recorded clip at fixed timestamps.

**Acceptance criteria:**

- A decision: accept, decline, or accept after changes.
- If accepted: the library in psavatar with a parity test against `src/lib.rs` for at
  least idle, one expression, one gesture and one spoken line; tolerances stated.

### V-3

**Title:** Multiple independent actors in one host

**Repo:** PSCatLabs/psavatar. **Kind:** new issue. Relates to #1 (milestones M5, M6).

**Body:**

Read at `47eead1`: `src/host.rs` keeps one thread-local render stage; the actor catalog
is compiled in; chat history is four pairs; there is one window and one active
generation (`docs/architecture.md`, "Boundaries to revisit": "Multiwindow hosts should
move cancellation into a session object"). A room with an opponent and a spectator
needs two or more actors with independent animation state, voice, conversation context
and cancellation, and one audio output shared between them.

GamingDen works around this in its own host (actors in PostScript, one voice at a time,
push-to-talk). This issue records the requirement for psavatar's own host and library:

1. Actor state in an object, not thread-local, so N actors can exist.
2. Cancellation per actor (a session object), not per process.
3. A shared audio mixer or at least a floor rule (one speaker, queued or interrupted).

**Acceptance criteria:**

- Two actors in one process with different expressions and independent stop.
- One speaks while the other reacts; stopping one does not affect the other.
- The catalog can be loaded from packages at run time.

---

## psanim

### N-1

**Comment on psanim PR #716** "release: 0.3.0, brought forward to
main":

GamingDen pins `psanim 0.3.0` (crates.io) as its film and replay host. `main` still
reports 0.2.0 in `Cargo.toml` until this PR merges, so a consumer that reads versions
from a checkout sees the wrong number. No action requested beyond merging; recorded so
the dependency is visible.

### N-2

**Title:** Structured events and host operators for a stateful movie,
so an interactive PostScript application can run as a psanim widget

**Repo:** PSCatLabs/psanim. **Kind:** new issue. Relates to #655 item 2 ("a `hit.NAME`
event to the movie"), pscat #1813 item 2.2 ("psanim: events with contents"), #358
("a settled stateful widget should sleep, and run-mode checkpoints should be bounded"),
pscat #1663 (C ABI host operators).

**Body:**

A stateful `Movie` in 0.3.0 takes `set_signal`, `set_text`, `push_event` (a time) and
answers `hits_at`. It cannot be given a dictionary, and a host cannot register an
operator on it (read in `engine.rs` and `docs/rust.md` at v0.3.0).

GamingDen is an interactive application written against PSCat's canvas, events and
timeline libraries. Because of the two limits above it runs live on its own host (the
released `pscat` crate directly) and uses psanim only to render films of the same
PostScript. With two additions the same application could run as a psanim widget in the
browser or on the macOS host:

1. **Events with contents.** A host call that delivers one plain-data dictionary to the
   movie at a tick (`<< /Name /Down /X 412 /Y 300 >>`, a key with text, a host-defined
   result), ordered deterministically by tick and sequence so recorded input replays.
   This is pscat #1813 item 2.2 and generalises #655 item 2.
2. **Host operators on a movie**, or a narrower outbound queue: a way for the movie to
   hand the host a plain-data request and get the answer later as an event of kind 1.
   GamingDen needs exactly one such operator (`gd.request`); an outbound queue the host
   drains after each step would be enough and keeps the movie pure.

Checkpoints must stay explicit application data (GamingDen saves a schema-versioned
plain-data dictionary and would not use heap checkpoints).

**Acceptance criteria:**

- A stateful movie receives a dictionary event and changes state from its contents; the
  same event list replays to the same frames.
- A movie can emit a plain-data request that the Rust, C and browser hosts can read
  after a step.
- A small example: a button that asks the host for a value and shows the answer.
- Film export stays deterministic.

Coordinate with the pscat sessions working on #1813 phase 2 before starting.
