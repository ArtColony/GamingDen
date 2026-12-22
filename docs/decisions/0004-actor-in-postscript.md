# ADR 0004: The actor's pose evaluator is reimplemented in PostScript

Status: accepted, 2026-12-22. Implements docs/contracts/social.md section 3.
Code: `sdk/actor.ps`. Tests: `tests/actor/`. Renders: `gallery/actors/`.

## Context

A character in a room needs a live face: idle motion, reactions, gaze and a mouth that
follows speech, for several characters at once. psavatar already has an evaluator for
this, `Clip::evaluate` in `src/lib.rs`, written in Rust.

Three properties of psavatar at the pinned commit
(`47eead1e51da605d31747353ae7ed12789fc166b`, the same pin as `lib/VENDORED.md`) make its
Rust evaluator unusable as GamingDen's runtime:

1. **The actor catalog is compiled in.** `build.rs` generates `CAST` and the `Actor` type
   from the packages present at build time, and the per-actor motion profile is read from
   `actor.entry().descriptor.motion`. A persona whose avatar was added after the build has
   no `Actor` value, so it cannot be evaluated without a native rebuild. GamingDen's
   packages are installed at run time (docs/contracts/runtime.md section 7).
2. **Its host keeps one thread-local surface.** `src/host.rs` holds a single
   `thread_local! static SURFACE: RefCell<Option<Surface>>`, one portrait. A room has up to four actors on one stage, composited with a board.
3. **It evaluates a clip, not a live stream.** `evaluate` folds over every event from
   time zero on each call. A resident that stays in a room for an hour would grow that
   list without bound.

The drawing side has none of these problems: psavatar's illustration API
(`Avatar draw`, docs/schemas/psavatar-API.md) is already plain PostScript and takes a
direction dict. Only the part that produces the direction dict is native.

## Decision

Port the pose evaluator to PostScript as class `Actor` in `sdk/actor.ps`. It produces
the direction dict; psavatar's own `Avatar draw` paints it. No native operator is added.
A new persona or avatar package needs no rebuild of anything.

Measured on PSCat 0.8.0 (Apple silicon, `tests/actor/bench.ps`): pose evaluation for four
actors costs 0.05 ms per tick at rest and 0.09 ms with all four speaking, gesturing,
holding an expression and tracking a gaze target (budget: 2 ms). One actor's canvas paint
at 300 x 300 with `--png` costs 0.6 ms (Orbit) to 1.6 ms (Professor Quill).

## What was ported, from `src/lib.rs` at 47eead1

| Upstream | In `sdk/actor.ps` | Fidelity |
|---|---|---|
| `smooth` (psanim's `smooth` ease, clamped) | `actor--smooth` | exact |
| `unit`, `signed` | `actor--unit`, `actor--signed` | exact |
| idle blink: `phase = time % period - period * (0.28 + 0.53 * noise(seed, epoch + 5))`, `smooth(1 - abs(phase) / 0.115)` | `actor--step` (1) | formula exact; the noise function differs (below) |
| idle gaze drift: targets `noise(seed, k)` per 1.85 s / speed, eased over 0.2 s; `gx = x * 0.39`, `gy = 0.12 sin(0.82 t)` | `actor--step` (1) | formula exact; noise differs |
| idle breath `sin(1.79 t) * amplitude`, resting smile, resting lid | `actor--step` | exact |
| idle head: `tilt = 0.12 x amplitude`, `turn = 0.19 x` | `actor--step` (1) | gains exact; easing differs (below) |
| state: listening and thinking weights and their effects (gaze quietened, `brow + 0.42 listen`, `lid + 0.23 listen`, `tilt + 0.36 listen - 0.27 think`, `lift + 0.33 listen`, `gx + 0.59 think`, `gy + 0.66 think`, `asym + 0.5 think`) | `/state` cue and the final mix | exact gains |
| mood: bright, quiet, neutral; `smile + 0.18`, `lift + 0.19`, `breath * (1 + 0.33 mood)` | `/mood` cue | exact gains |
| expression targets `[smile brow asym lid jaw]` from `lib/expressions.ps` (read by `build.rs`), scaled by intensity, `tilt + 0.23 asym` | `/expression` cue; the table is read from `Avatar /targets` at run time | targets exact; timing differs (below) |
| gestures nod, shake, glance, roll, sigh, smile, pause: the `hold` and `beat` envelopes (0.3 preparation, release from 0.63, the 0.36 anticipation dip), scaled by amplitude and intensity, time scaled by speed | `actor-gestures` | exact, except nod (below) |
| intents reassure, tease, marvel, challenge, explain, sympathize (envelope 0.25 / 0.64 / 0.36, no speed scaling) | `actor-gestures`, kind `/intent` | exact |
| `mouth` table AA, O, EE, FV, mid, else closed; MBP closes at once; other transitions mix over 32 ms; an ending releases over 45 ms | `actor-mouth`, `actor--speech-vis` | table and constants exact; sampling differs (below) |
| final clamps to the control ranges | the final mix | exact |
| motion profile `amplitude speed smile period lid` | persona `/motion` | same meaning; the source differs (below) |

Not ported: `Clip` decoding and validation, the JSONL performance stream, `directed`
(evaluation without idle and personality), `silent`, `render`, `voice`, `host`.

## Behavioural differences from upstream

Every one of these is deliberate. None changes the meaning of a channel.

1. **Time is whole ticks at 30 per second**, not microseconds. Upstream has two clocks
   (the clip position and the idle clock); an Actor has one tick counter for both, plus a
   speech position counted from the tick of `/speak`.
2. **The noise function is a 32-bit integer hash**, not splitmix64. PostScript integers
   do not wrap on multiplication, so splitmix64 would need multi-limb arithmetic on every
   call. The hash is stateless and seeded the same way (`seed`, index), so the structure
   of the idle layer is the same, but for a given seed the blink phases and gaze targets
   are different numbers from upstream's. A clip replayed by psavatar and the same cues
   sent to an Actor do not match frame for frame.
3. **Bounded live evaluation instead of a fold over history.** State, mood and a sticky
   expression each keep one transition: the value when the cue arrived, the target, the
   start and the length. Upstream keeps easing the earlier cue underneath a later one.
   The two agree whenever the earlier cue had finished easing.
4. **Expression cues have a duration.** Upstream's expression is sticky and its
   duration is the ease-in time. The contract's cue is `kind name amount ticks`, and a
   reaction should end by itself, so with `ticks > 0` the face eases to the target over
   the first 25 %, holds, and releases to the sticky base over the last 30 %. With
   `ticks <= 0` the cue is sticky as upstream, eased over 10 ticks (upstream's default
   350 ms).
5. **State `/speaking` is new** (the contract lists it; upstream has listening, thinking,
   idle). It halves the idle gaze drift and raises the brows by 0.08.
6. **Listening quietens the idle gaze only.** Upstream multiplies the whole of `gx`,
   gesture offsets included, by `1 - listen`; here a glance gesture while listening keeps
   its size.
7. **The idle head follows the eyes more slowly.** Upstream moves tilt and turn with the
   same 0.2 s ease as the pupils. At 30 Hz in a room that reads as a twitch every 1.85 s,
   so the head takes 0.7 s to the same target and the eyes lead.
8. **Gestures added:** `/tilt /lean /shrug /blink /look-board /look-player /look-at` (the
   contract's list). `/nod` also dips the gaze by 0.3 of the beat. `amount` may be
   negative. At most 8 gestures and intents run at once (a ninth replaces the oldest);
   upstream has no limit. A gesture cue with `ticks <= 0` lasts 24 ticks (upstream's
   default duration is 350 ms for every kind). `/intent` is an extra cue kind beside the
   contract's four.
9. **A gaze target layer is new.** `/look-at x y` converts a stage point to `gx gy`
   relative to the actor's box (full deflection 0.85 at 0.75 box heights or more), eases
   in over 6 ticks, turns the head by 0.3 of it, and glances away to the idle drift for
   about half a second in roughly 40 % of 2.6 s intervals (seeded). Listening suppresses
   the glances. Upstream's `lookAt` is a static page helper.
10. **Visemes carry no duration.** The speech service gives `[t-ms name]`, so each
    viseme lasts until the next one (the last until `/duration`; at most 600 ms). The
    visemes are therefore contiguous and upstream's reset after a 45 ms gap occurs only
    after a viseme that was cut off at 600 ms (the next one then blends from closed, as
    upstream does after a gap). Intensity is 1.
11. **The mouth is filtered per tick.** A 33 ms tick is longer than upstream's 32 ms
    blend, so raw sampling jumps between targets. Jaw and roundness follow the upstream
    value through a one-pole filter (0.7 per tick). MBP still closes at once, and an MBP
    shorter than a tick that falls between two samples closes the mouth for that frame.
12. **Fallbacks without visemes are new:** the loudness envelope (`sqrt(e) * 0.92`,
    filtered) and, with neither, a seeded procedural syllable flap (175 ms syllables,
    15 % pauses) for `/duration` ms.
13. **Speech cross-fades with the expression's jaw** over 3 ticks in and 4 out; upstream
    replaces it at once. Roundness from a wide expression jaw is a ramp from 0.55 to 0.85
    instead of a step at 0.7, so it does not pop as an expression eases.
14. **Speech moves the face a little:** the brows rise by 0.22 and the shoulders drop by
    0.1 of a slow average of the jaw. Upstream leaves this to authored cues.
15. **`/stop` eases.** Upstream's cancel is terminal: the clip restarts at seeded idle
    and the pose jumps. Here the idle clock runs on, mood and the gaze target are kept,
    and the difference between the pose shown and the pose without cues fades over
    9 ticks (3 for jaw, roundness and blink). The same fade covers a timed expression
    that interrupts another.
16. **The motion profile comes from the persona's `/motion`**, not from `avatar.json`.
    PostScript has no JSON reader, and a persona may want its own. Without `/motion` the
    profile is upstream's neutral one (1, 1, 0, 4, 0).
17. **Damage is new and does not alter poses.** The actor compares the quantised pose
    with the one last painted and tells the host only then (at rest at most every third
    tick, blinks excepted). Measured: 6 to 7 repaints a second at rest, 26 while speaking.
18. **Limits of a live actor.** A performance holds at most 32 pending cues (more are
    dropped). `/tick` with more than 60 ticks evaluates the last 60 and skips the rest:
    cues due in the skipped part fire on the first evaluated tick and the mouth filter
    starts from where it was. Upstream resamples any time exactly.
19. **One view per actor**, fixed at `/new` (`/view`), as upstream has one per clip.

## Consequences

- Two evaluators exist. A change to psavatar's gains or envelopes must be ported by
  hand; the table above is the checklist, and `tests/actor/cues.ps` pins the gains that
  matter (expression targets, state and mood offsets, the mouth table).
- A performance authored for psavatar's JSONL stream is not played by an Actor. The
  persona's `/performances` use the contract's cue arrays instead.
- An avatar package's `avatar.json` motion block is ignored at run time; the persona
  must repeat it in `/motion`. `scripts/gallery-actors.sh` copies it with python.

## To propose upstream (psavatar)

1. **Ship this evaluator as a PostScript module** (`lib/acting.ps`) next to
   `lib/expressions.ps`, with the Rust `Clip::evaluate` either generated from the same
   data or tested against it frame by frame. That would retire this ADR.
2. **Put the tuning data where both languages read it**, as `lib/expressions.ps` already
   does for expression targets: the mouth table, the gesture and intent gains, the state
   and mood offsets.
3. **A PostScript-readable motion profile in the package** (`motion.ps`, or a `/motion`
   key registered by `model.ps`), so the persona need not repeat `avatar.json`.
4. **A noise function that is cheap in both languages**, or the hash here adopted
   upstream, so a seed means the same motion in both.
5. **A run-time actor registry** in the Rust crate (no compiled-in `CAST`) and a host
   that can hold more than one surface.
6. **Durations in the viseme stream contract**, or agreement that a viseme lasts until
   the next.
