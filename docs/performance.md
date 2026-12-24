# Performance

Measured on 2026-12-22 with `tests/app/perf.sh` (it prints the tables below). Nothing
here is an estimate unless it says so.

## 1. Machine and method

| | |
|---|---|
| Processor | Apple M4 (10 cores) |
| Memory | 16 GiB |
| System | macOS 27.2.1 (26B131) |
| Host | `host/target/release/gdhost`, release build |
| Stage | 1280 x 800 units; scale 1 is 1280 x 800 px, scale 2 is 2560 x 1600 px |
| Tick rate | 30 per second (`TICK_HZ` in `host/src/lib.rs`): one frame has 33.3 ms |

`gdhost bench` runs headless: it dispatches one tick, repaints the layers the application
damaged, composites, and repeats, as fast as it can. Services are the fake adapters and
the seed is 7. "wall ms/tick" is the whole loop per tick, so 1000 divided by it is the
frame rate the machine could reach; the windowed host is capped at 30. Each row is one run
of 900 ticks (30 s of application time), except "a character speaking", which is the 270
ticks while the opponent speaks a long authored line after 400 ticks of play.

The host reports an average and a maximum per layer. It does not report percentiles, so
none are given. A maximum is one sample: the larger ones below (61 ms, 135 ms for a layer
that averages 4 and 8 ms) did not repeat between runs and are most likely the operating
system, not the application.

Avatars: 1 is the opponent alone (`--set solo=yes`), 2 is the Den as installed (the
Professor and Sophia), 3 and 4 add Pip and Vesper (`--set extras=pip,vesper`).
"Bot match" has a strategy in the human's seat (`--set seat0=bot`), so pieces and dice
animate all the time: it is the busiest the board gets.

## 2. Results

### Scale 1 (1280 x 800 px), 900 ticks

| Scenario | wall ms/tick | dispatch avg / max | paint actors avg / max (n) | paint board avg / max (n) | paint ui avg (n) | composite avg | frames | room paint (once) | RSS MiB | errors |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 avatar(s), idle (no match) | 0.793 | 0.049 / 0.162 | 2.24 / 2.53 (258) |  /  () | 1.39 (1) | 0.35 | 259 | 109.67 | 60.1 | 0 |
| 1 avatar(s), bot match | 3.779 | 0.153 / 8.433 | 2.28 / 2.99 (632) | 3.04 / 4.32 (386) | 1.77 (3) | 0.93 | 691 | 105.43 | 61.5 | 0 |
| 1 avatar(s), a character speaking (board still) | 3.103 | 0.089 / 1.226 | 2.28 / 2.59 (254) |  /  () | 2.16 (1) | 0.91 | 254 | 103.42 | 60.4 | 0 |
| 2 avatar(s), idle (no match) | 2.072 | 0.098 / 20.537 | 3.73 / 61.06 (410) |  /  () | 1.62 (2) | 0.59 | 411 | 99.50 | 49.1 | 0 |
| 2 avatar(s), bot match | 5.239 | 0.210 / 17.289 | 3.15 / 4.14 (784) | 3.09 / 4.02 (386) | 1.80 (5) | 1.04 | 813 | 99.90 | 62.7 | 0 |
| 2 avatar(s), a character speaking (board still) | 4.078 | 0.109 / 1.250 | 3.16 / 3.71 (255) |  /  () | 2.31 (1) | 1.03 | 255 | 99.74 | 61.3 | 0 |
| 3 avatar(s), idle (no match) | 2.546 | 0.081 / 0.298 | 3.68 / 4.83 (533) |  /  () | 1.57 (3) | 0.46 | 534 | 104.88 | 60.3 | 0 |
| 3 avatar(s), bot match | 6.264 | 0.269 / 25.457 | 3.90 / 13.98 (833) | 3.18 / 4.50 (386) | 1.90 (6) | 1.07 | 845 | 99.72 | 59.2 | 0 |
| 3 avatar(s), a character speaking (board still) | 4.806 | 0.130 / 1.320 | 3.85 / 4.27 (257) |  /  () | 2.44 (1) | 1.05 | 257 | 99.86 | 61.8 | 0 |
| 4 avatar(s), idle (no match) | 3.286 | 0.098 / 0.254 | 4.28 / 5.50 (602) |  /  () | 1.69 (3) | 0.48 | 603 | 99.91 | 60.5 | 0 |
| 4 avatar(s), bot match | 6.767 | 0.313 / 32.904 | 4.37 / 8.79 (841) | 3.15 / 5.23 (386) | 1.69 (5) | 1.06 | 853 | 100.91 | 62.9 | 0 |
| 4 avatar(s), a character speaking (board still) | 5.424 | 0.144 / 1.355 | 4.40 / 5.02 (260) |  /  () | 2.30 (1) | 1.06 | 260 | 99.99 | 60.9 | 0 |

### Scale 2 (2560 x 1600 px), 900 ticks

| Scenario | wall ms/tick | dispatch avg / max | paint actors avg / max (n) | paint board avg / max (n) | paint ui avg (n) | composite avg | frames | room paint (once) | RSS MiB | errors |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 avatar(s), idle (no match) | 2.206 | 0.054 / 0.180 | 6.00 / 7.22 (258) |  /  () | 3.21 (1) | 1.49 | 259 | 291.00 | 179.5 | 0 |
| 1 avatar(s), bot match | 10.447 | 0.176 / 8.524 | 6.12 / 11.56 (632) | 7.05 / 8.74 (386) | 3.59 (3) | 3.81 | 691 | 276.07 | 181.3 | 0 |
| 1 avatar(s), a character speaking (board still) | 9.750 | 0.123 / 1.262 | 6.36 / 10.73 (254) |  /  () | 4.34 (1) | 3.85 | 254 | 274.97 | 155.8 | 0 |
| 2 avatar(s), idle (no match) | 4.653 | 0.075 / 0.208 | 8.08 / 10.30 (410) |  /  () | 3.37 (2) | 1.94 | 411 | 272.91 | 133.5 | 0 |
| 2 avatar(s), bot match | 14.670 | 0.239 / 17.242 | 8.37 / 44.63 (784) | 7.53 / 135.78 (386) | 3.83 (5) | 4.30 | 813 | 288.15 | 168.4 | 0 |
| 2 avatar(s), a character speaking (board still) | 12.174 | 0.141 / 1.252 | 8.41 / 9.47 (255) |  /  () | 4.38 (1) | 4.30 | 255 | 281.93 | 180.7 | 0 |
| 3 avatar(s), idle (no match) | 7.008 | 0.096 / 0.222 | 9.69 / 19.62 (533) |  /  () | 3.51 (3) | 1.95 | 534 | 276.58 | 140.2 | 0 |
| 3 avatar(s), bot match | 16.558 | 0.293 / 24.666 | 9.88 / 16.24 (833) | 7.12 / 8.00 (386) | 3.86 (6) | 4.29 | 845 | 274.41 | 173.8 | 0 |
| 3 avatar(s), a character speaking (board still) | 13.810 | 0.158 / 1.289 | 9.98 / 12.28 (257) |  /  () | 4.61 (1) | 4.33 | 257 | 273.21 | 181.5 | 0 |
| 4 avatar(s), idle (no match) | 8.825 | 0.113 / 0.266 | 11.04 / 13.98 (602) |  /  () | 3.54 (3) | 1.96 | 603 | 276.92 | 174.8 | 0 |
| 4 avatar(s), bot match | 18.498 | 0.395 / 40.384 | 11.51 / 58.00 (841) | 7.33 / 21.17 (386) | 3.81 (5) | 4.40 | 853 | 276.26 | 168.5 | 0 |
| 4 avatar(s), a character speaking (board still) | 15.356 | 0.174 / 1.317 | 11.39 / 12.74 (260) |  /  () | 4.40 (1) | 4.35 | 260 | 274.57 | 161.4 | 0 |

### Worst case: every layer repainted every tick (--full), bot match, 900 ticks

| Scenario | wall ms/tick | dispatch avg / max | paint actors avg / max (n) | paint board avg / max (n) | paint ui avg (n) | composite avg | frames | room paint (once) | RSS MiB | errors |
|---|---|---|---|---|---|---|---|---|---|---|
| 2 avatars, scale 1, --full | 116.670 | 0.245 / 16.699 | 3.31 / 4.50 (900) | 3.20 / 5.03 (900) | 1.78 (900) | 1.10 | 900 | 106.34 | 62.5 | 0 |
| 4 avatars, scale 1, --full | 117.629 | 0.348 / 34.252 | 4.54 / 12.76 (900) | 3.21 / 12.71 (900) | 1.70 (900) | 1.10 | 900 | 99.62 | 63.3 | 0 |
| 2 avatars, scale 2, --full | 322.875 | 0.258 / 16.777 | 8.42 / 25.60 (900) | 7.19 / 16.42 (900) | 3.81 (900) | 4.32 | 900 | 282.39 | 193.4 | 0 |
| 4 avatars, scale 2, --full | 325.803 | 0.363 / 32.899 | 11.52 / 26.52 (900) | 7.26 / 32.00 (900) | 3.75 (900) | 4.35 | 900 | 275.67 | 194.3 | 0 |

The room layer is painted once, in the first frame ("room paint (once)"), and then kept.
`--full` throws every layer away every tick, so its rows are the cost of a frame in
which everything, the room included, is drawn again.

### Memory over a long run (back-to-back bot matches, rematch=yes, two avatars)

| Run | ticks | matches finished | max RSS MiB | wall s |
|---|---|---|---|---|
| script, no painting | 2000 | 0 | 23.7 | 0.43 |
| script, no painting | 30000 | 2 | 25.8 | 4.59 |
| script, no painting | 60000 | 6 | 27.1 | 9.06 |
| bench, painting every tick at 1x | 2000 | 0 | 60.2 | 11 |
| bench, painting every tick at 1x | 15000 | 0 | 55.6 | 77 |
| bench, painting every tick at 1x | 30000 | 2 | 56.8 | 150 |

## 3. Reading the numbers

**Frame rate.** With the Den as installed (two avatars) a bot match costs 5.2 ms per tick
at scale 1 and 14.7 ms at scale 2: the machine could draw 190 and 68 frames a second, and
the host draws 30. With four avatars it is 6.8 ms and 18.5 ms (148 and 54 a second). Every
steady scenario fits the 33.3 ms frame at both scales, on average.

**Dispatch** (all PostScript logic of a tick: rules, strategies, director, timeline) is
0.05 to 0.4 ms on average. Its maximum grows with the cast: 8.4, 17.3, 25.5 and 32.9 ms
for 1 to 4 avatars in a bot match, the same at both scales. That is about 8 ms per
character in one tick. The application builds a game context for every character when a
game event is given to the director (a description and an evaluation from the character's own
observation, and the coach's advice from the human's), which fits a cost per character; the peak was not profiled further.

**Paint.** The actors layer is repainted in almost every frame (841 of 853 with four
avatars) and costs 2.3 ms for one avatar and 4.4 ms for four at scale 1; 6.1 and 11.5 ms
at scale 2. The board costs 3.1 ms (7.3 ms at scale 2) in the frames where something on
it moves (386 of 900 ticks). The interface layer is repainted a handful of times.
Compositing is 1 ms at scale 1 and 4.3 ms at scale 2.

**The room** costs 100 to 110 ms once at scale 1 and 275 to 290 ms at scale 2. It is paid
when the application starts and when the room changes: three frames lost at scale 1,
eight or nine at scale 2.

**Memory.** Resident size is 50 to 63 MiB at scale 1 and 134 to 194 MiB at scale 2 (the
layer bitmaps), and does not depend on the number of avatars. Over 30 000 painted ticks
of back-to-back matches it is flat (60.2, 55.6, 56.8 MiB at 2 000, 15 000 and 30 000
ticks).

Without painting, the table above shows 23.7, 25.8 and 27.1 MiB at 2 000, 30 000 and
60 000 ticks. Most of that rise is the test, not the application: `gdhost script` keeps
the whole event script in memory, about 22 bytes a line. Longer runs with the script
size held apart (`{"Name":"Tick","ticks":4}` lines advance the application four ticks a
line; same seed, `seat0=bot`, `rematch=yes`):

| Script lines | Application ticks | Matches finished | Max RSS MiB |
|---|---|---|---|
| 30 000 | 120 000 | 11 | 25.3 |
| 120 000 | 120 000 | 11 | 28.9 |
| 120 000 | 480 000 | 45 | 28.7 |
| 480 000 | 480 000 | 45 | 36.8 |
| 480 000 | 1 920 000 | 185 | 45.9 |

With the script size equal, 360 000 more ticks cost nothing (28.9 and 28.7 MiB), but
1 440 000 more ticks cost 9.1 MiB (36.8 to 45.9 MiB). So memory does grow in a long
session, by about 0.6 MiB per 100 000 ticks in the last stretch (100 000 ticks are 56
minutes at 30 ticks a second), and it had not stopped after 1 920 000 ticks (almost 18
hours of play, 185 matches). **This is a defect** (a slow leak, low severity: at this
rate the 512 MiB limit is weeks of continuous play away). It was not located. The same
480 000 ticks with no match, with inference and memory denied, and with one avatar gave
33.4, 36.7 and 35.5 MiB against 36.8, so at that length nothing stands out from the
script's own size; the growth shows only in the longest run.

## 4. Proposed budgets

For the reference machine above, at 30 ticks a second.

| Budget | Limit | Scale 1 | Scale 2 |
|---|---|---|---|
| Whole frame, average, four avatars, busiest board | 16 ms (half a frame) | 6.8 ms: met | 18.5 ms: **missed** (met up to two avatars: 14.7 ms) |
| Whole frame, average, any steady scenario | 33.3 ms | met | met |
| Dispatch, average | 1 ms | 0.31 ms: met | 0.40 ms: met |
| Dispatch, maximum | 16 ms | **missed** from two avatars up (17.3, 25.5, 32.9 ms) | the same (17.2, 24.7, 40.4 ms) |
| Actors layer, average | 2 ms per avatar, 8 ms in all | met | **missed** with three and four avatars (9.9, 11.5 ms) |
| Board layer, average when damaged | 8 ms | 3.2 ms: met | 7.5 ms: met |
| Composite | 5 ms | met | 4.4 ms: met |
| A frame in which everything is repainted | 33.3 ms | **missed**: 117 ms | **missed**: 323 to 326 ms |
| Room paint, once | 150 ms | 100 to 110 ms: met | **missed**: 275 to 290 ms |
| Resident memory | 128 MiB at scale 1, 256 MiB at scale 2 | 63 MiB: met | 194 MiB: met |
| Memory growth | none once the first match is over | **missed**: 9.1 MiB between 480 000 and 1 920 000 ticks, still rising | not measured at scale 2 |

So: nothing misses the frame in steady play. What misses are the slow memory growth, a full repaint (start, room
change), the one-tick dispatch peak when a game event reaches a large cast, and the
half-frame target at scale 2 with three or four avatars.

## 5. The three optimisations that would pay most

1. **Build the game context once per match version, not once per character per event.**
   The description, the evaluation and the coach's advice are the same for every onlooker
   and change only when the match version does. Caching them by (version, seat) should
   cut the dispatch peak from about 8 ms per character to about 8 ms in all. This is in
   `app.ps` (`app-game-context`); `coach-advice` is already cached this way.
2. **Do not repaint every avatar when one moves.** One layer per avatar, or damage
   rectangles inside the actors layer, would make the cost follow the avatars that are
   moving (usually one speaker) and not the size of the cast. At scale 2 with four
   avatars that is 11.5 ms of an 18.5 ms frame. It needs a host change (layers per
   avatar, or clip rectangles for a damaged layer) or a psavatar change (a cached body
   with only the face redrawn).
3. **Make the room cheap to show.** Paint it at scale 1 and enlarge it (it is a soft
   background), or paint it in bands over several frames behind the lobby. Either takes
   the 280 ms stall at scale 2 below one frame.

## 6. Reproduce

```
bash tests/app/perf.sh           # sections 2: about 15 minutes, most of it the two --full rows at scale 2
bash tests/app/perf.sh soak      # the memory table: about 4 minutes
PERF_TICKS=300 bash tests/app/perf.sh     # a shorter run
# the long memory runs (N lines of ticks:4), one per row of the second memory table:
python3 -c "import sys; sys.stdout.write('{\"Name\":\"Tick\",\"ticks\":4}\n'*480000)" > /tmp/soak.jsonl
/usr/bin/time -l host/target/release/gdhost script /tmp/soak.jsonl --root . --seed 7 --set seat0=bot --set rematch=yes | grep -c '^app: match-over'
```
