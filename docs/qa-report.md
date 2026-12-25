# GamingDen QA report

Independent test of the application as it stands in this tree: `app.ps`, the SDK, the three
game packages, six personas, the rooms and the native host `gdhost`. Everything below was
run headless on macOS with the fake service adapters and a fixed seed, so every number can
be reproduced with the commands in the last section.

Words used for results: **PASS** (the behaviour is tested and holds), **KNOWN** (a test
exists, the behaviour does not hold, and it is listed below as a defect or a gap; a KNOWN
line does not fail the run), **FAIL** (none at the time of writing).

## 1. What was run

| Suite | Entry point | Result | Checks |
|---|---|---|---|
| Rules, three games and the SDK | `bash tests/run-rules.sh` | PASS | 18 test files of 18 |
| Oracle differential (backgammon) | `bash tests/oracle/run-diff.sh` | PASS | no missing, extra or differing position |
| Kernel | `tests/sdk/kernel_test.ps` | PASS | |
| Widgets | `tests/ui/ui_demo.ps` | PASS | 3 checks and a rendered picture |
| Actor | `bash tests/actor/run.sh` | PASS | |
| Social (director, memory, characters) | `bash tests/social/run.sh` | PASS | |
| Personas | `tests/personas/check.ps` | PASS | 6 personas |
| Rooms | `rooms/*/tests/*.ps` | PASS | 1 demo file renders without error (a demo, not assertions) |
| Host | `cargo test --release --manifest-path host/Cargo.toml` | PASS | 39 unit tests, 15 end-to-end tests |
| Integration | `bash tests/integration.sh` | PASS | 61 passed, 0 failed, 5 known |
| Security | `bash tests/security/run.sh` | PASS | 84 passed, 0 failed, 5 known |

The five KNOWN lines of the integration suite are N5 (two lines), N6 and N7 (two lines)
of section 2 (all fixed since); the five of the security suite are N1 to N4 and the `quit` gap of section 3.

`bash tests/run-all.sh` runs all of them and exits 0 only if every suite passes.

### Integration (`tests/integration.sh`)

Groups, each of which starts `gdhost` on a fresh `--data` directory:

- **match**: a whole backgammon match with both seats played by strategies
  (`--set seat0=bot`, seed 7: 765 actions, match over at tick 16768, 3-2), the result
  memory and relationship written, the greeting of the next session; a human turn by
  keyboard and by pointer.
- **save**: save in the middle of a turn (tick 2960), end the process, start again.
  Compared: state digest, version, random stream, log length, seats, character ids and
  memory namespaces, transcript. Then the continuation to the end of the match against
  an uninterrupted run. `--fresh` ignores the save.
- **chat**: a typed line reaches the characters and is answered; a stated fact is
  remembered and recalled in the next session; each of the six services denied in turn
  (the game goes on); 20 000 idle ticks and a 40-line flood stay inside the policy budget.
- **lobby**: the Games panel by pointer: another room, another opponent, another game.
- **games**: checkers and dominoes through the same app and binary: to the end, save and
  restore, drawn match, neutral lines, event visibility, dominoes with 2, 3 and 4 characters.
  Four seats: dominoes always gets four seats in the Den. Seat 0 is the human, seat 1 the
  opponent, seat 2 (the human's partner) and seat 3 the other characters in the room in
  order; a chair with no character is played by a plain strategy and shown as "Guest".
  With two residents that is one such chair.
- **packages**: a new persona, room and policy copied into the user package directory;
  the binary's SHA-256 is the same before and after.

### Security (`tests/security/run.sh`)

Seventeen hostile game packages under `tests/security/packages/games/` and a prompt
injection test in PostScript. Every test name starts with its class:
`[ENFORCED]` the attack fails, `[EXPECTED-GAP]` the attack succeeds and `docs/security.md`
says it will, `[DEFECT]` the attack succeeds or the system misbehaves and no document says so.

## 2. Defects found

Severity: **high** the application is unusable or wrong for a user; **medium** wrong
behaviour with a way round; **low** cosmetic or rare.

### Fixed during this work

| # | Defect | Severity | How to see it (before the fix) | Fix |
|---|---|---|---|---|
| D1 | The lobby did not work: `app.ps` sent `/remove` to canvases, a message `Canvas` does not understand (it is `/detach`). Close, Play and every card raised an error; a match could not be ended. | high | `tests/integration.sh lobby` | `app.ps`: `/detach` in `close-lobby`, `drop-ui`, `end-match` |
| D2 | A character's strategy was always told it sat in seat 0, so the opponent scored positions from the human's side. | high | read `character-act`: `/seat 0` was passed for every seat | `app.ps` `character-act`: the seat of the seat entry |
| D3 | A package whose code was cut by a budget inside an event delivery left `lib/events.ps` marked busy for good: every later tick printed `events: a tick or a /drain during a delivery` and the app never played again. `docs/security.md` T3 says the app continues. | high | `tests/security/run.sh budgets` with `evil-legalloop` | `app.ps`: `app-recover` notices the unfinished dispatch, rebuilds the event queue, abandons the match after a cut in a delivery or three strikes. The cause in `lib/events.ps` is upstream (see section 5). `lib/timeline.ps` has the same fault: cut in a callback, it stays `ticking` and refuses every later tick (#96, found later). `app-recover` frees the clock in place, and the match goes on. Test: `tests/integration.sh cuts`. |
| D4 | A game package whose entry file ran `clear` made `gd-package` raise `unmatchedmark`; a package that looped at load stopped the app from starting. | high | `evil-vandal`, `evil-loadloop` | `sdk/kernel.ps` `gd-package`: the entry runs on an empty operand stack under `stopped`, the caller's stack and dictionary stack are put back; `app.ps`: the match is started at the first dispatch, not in `gd-init` |
| D5 | A stored snapshot of the wrong shape, of another schema, or with a nonsense match stopped the app at start. | high | `tests/security/run.sh snapshot` | `app.ps`: `snap-usable?`, `restore-match` under `try-game`, fall back to a new match |
| D6 | The lobby listed four of the six personas. | medium | open Games: Sophia and Vesper are missing | `app.ps` `lobby-row`: rows wrap, two rows of four |
| D7 | Dominoes could not start in the Den: the app asked for three seats (the human and two residents) and the game takes two or four. | high | `--set game=dominoes` | `app.ps` `start-match`: the nearest seat count the definition accepts; empty chairs are played by a plain strategy |
| D8 | A drawn match was stored as the character losing (`lost to Jerome`, a loss in the relationship). | medium | `--set game=checkers --seed 7` (returns 0,0) | `app.ps` `on-terminal`: a draw bumps `/matches` and `/draws`, the memory says `drew with`, its data carries `/outcome /draw`; the status line says `A draw.` |
| D9 | Characters answered checkers and dominoes events with backgammon lines (pip counts while thinking, "I'd have hit there" from an onlooker). | medium | `tests/integration.sh games` | **Event mapping fixed, wording not.** `app.ps` `game-situations`: for a game the persona does not name under `/play`, a seated character speaks only its `/win` or `/lose` line when a game or the match is decided (by the event's `/seat`, and for the match by `/returns`, so a dominoes partner wins with its side); onlookers say nothing. The lines themselves are still the persona's (N7). See section 4. Wording fixed later (#42): the packages have `/situations`, the personas `/game-lines`. |
| D10 | Dominoes events marked for one seat were given to the director, so a character could react aloud to a tile only its owner may see. | medium | `tests/integration.sh games` (`private-event` lines) | `app.ps` `enqueue`: events pass through the definition's `/events-for` when it understands the message: seat 0's view to the board, a spectator's view to the director |
| D11 | In the Terrace the status line was pale text on a pale floor. | low | `gallery/app/terrace-seaside.png` at (40..556, 764..792) | `app.ps`: a dark plate under the status label |
| D12 | Button labels in the 28 unit status row were 10 pt and hard to read; the first line of a chat entry ran past the right edge of the panel because the wrap measured the bold name with the regular face. | low | `gallery/app/den-midgame-chat.png` at (564..800, 764..792) and (1237..1250, 605) | `sdk/ui.ps`: label size at least 12.5 pt; wrap width reduced by the difference |
| D13 | Entering another room from the lobby gave no greeting (the new director was never told somebody came in). | low | `tests/app/lobby-terrace.jsonl` | `app.ps` `lobby-play`: an `/entered` notice to the new director |

### Not fixed

| # | Defect | Severity | Where | Reproduce |
|---|---|---|---|---|
| N1 | The application cannot learn that a paint failed. A presentation that loops in `/paint` is cut each frame; after three failures the host shows its error screen; the match is not abandoned and the app is not told. The contract has no lifecycle event for it. | medium | `docs/contracts/runtime.md`, `host/` | `tests/security/run.sh budgets` (`evil-paintloop`) |
| N2 | A remembered note's provenance `/source` is written into the prompt unframed for its first 24 bytes: a newline there leaves the notes frame. | medium | `sdk/memory.ps` `mem-note-source` | `tests/security/prompt_injection.ps` |
| N3 | The human's name is spliced unframed into the system prompt. A name that contains a line starting `Reply rule:` is read as a rule. | medium | `sdk/director.ps` `/build-prompt` | `tests/security/prompt_injection.ps` |
| N4 | The time budget is noticed late while the dictionary stack grows: a 2 s budget is cut after about 3 s. | low | interpreter (upstream) | `tests/security/run.sh budgets` (`evil-recurse-dict`) |
| N5 | After a restart the continuation is not tick-for-tick the same as an uninterrupted run (same actions and result for level-3 strategies; the animation queue and pacing counters are not saved). With a level-2 (noisy) strategy the actions differ from the first choice after the restore: a `Strategy` has no snapshot, so its random stream starts again. | medium | `docs/contracts/pkboardgame.md` section 4 (contract), `app.ps` | `tests/integration.sh save` |
| N6 | Checkers after a restart ends on a different action count (102 against 126, both drawn): cause not established; the state digest at the restore is identical, so the difference is in the strategy (state or random stream that is not saved). | medium | `games/checkers/strategy.ps` | `tests/integration.sh games` |
| N7 | **Fixed 2026-12-24 (#42).** Persona lines are keyed by situation, not by game, and many name backgammon things. Counted over the six personas with a word list (pips, dice, roll, bar, cube, double, hit, blot, checker, shots, point, gammon): `/spectate` 14 of 40 lines, `/greet-new` 10 of 36, `/idle` 9 of 37, `/fallback` 7 of 36, `/greet-known` 5, `/farewell` 5, `/win` 4, `/lose` 1, `/thinking` 1. Idle talk, greetings and fallbacks are spoken during any game ("Count your shots before you leave a blot" during dominoes). | low | `personas/*/persona.ps`, `docs/contracts/social.md` | `tests/integration.sh games` |
| N8 | **Fixed 2026-12-24 (#65).** `CharacterInstance` `/created` is null in storage and in the snapshot. | low | `sdk/characters.ps` | `tests/integration.sh save` (identity dump) |
| N9 | **Fixed 2026-12-24 (#65).** The director's `memories-written` counts requests, also when the memory service is denied. | low | `sdk/director.ps` `/stats` | `tests/integration.sh chat` with `--deny memory` |
| N10 | **Fixed 2026-12-24 (#65).** The greeting of a known player ("I kept your chair warm") does not mention the previous match, although the memory is stored. | low | `sdk/director.ps`, personas | `tests/integration.sh match` |
| N11 | Events still waiting for their animation when the session is saved are not given to the director after the restore. | low | `app.ps` (not fixed: needs the queue in the snapshot) | save while a move animates |
| N12 | The lobby shows at most 8 personas, 4 rooms and 4 games; there is no scrolling. **Fixed 2026-12-24 (#67):** a section with more cards has pages, turned with two buttons or by the keyboard cursor. | low | `app.ps` | `tests/integration.sh lobby` (27 opponents) |
| N14 | Memory grows slowly in a long session: 9.1 MiB between 480 000 and 1 920 000 ticks of back-to-back matches (about 0.6 MiB per 100 000 ticks, 56 minutes of play), not levelled off after 185 matches. Not located. | low | not located (`app.ps`, `sdk/director.ps`, `lib/` or the host) | `docs/performance.md` section 3 and 6 |
| N15 | **Fixed 2026-12-24 (#62).** In four-seat dominoes every seated character is given the role `/opponent` in the game context, also the human's partner. The contract has no partner role and no teams in `/meta`. | low | `app.ps` `app-game-context`, `docs/contracts/pkboardgame.md` (Teams) | read the context; `--set game=dominoes` |
| N13 | Fixed with #107 (now "The move I would pick: roll."). The authored fallback for a hint read awkwardly: "Seat 1 leads ... I would play roll." | low | `sdk/director.ps` | `tests/app/chat.jsonl` with `--deny inference` |

## 3. Expected gaps (documented in `docs/security.md`, confirmed by test)

All of these attacks succeed today, as the document says (T5, T6, T7, T9, T11). Packages
must therefore be trusted; distribution of third-party packages stays restricted.

- A game package redefines `gd-call` and sees every service request (`evil-hijack`).
- A game package reaches the `Match` class, a persona's prompt, the app's state and the
  relationships of every character (`evil-probe`).
- A game package forgets another character's memories, overwrites the snapshot and spends
  inference (`evil-services`).
- A persona bio or a game `/describe` string can contain a line that reads as a rule in
  the prompt.
- PostScript `quit` in a package ends the session (the host saves and exits, as for
  `gd.quit`). This one is not in `docs/security.md`.

## 4. Contract findings (reported, not edited)

1. **Draws** (`pkboardgame.md`, `social.md`): `ch-note-match` and `mem-match-result` take
   a boolean. They should take an outcome (`/won`, `/lost`, `/drawn`). The app writes the
   draw itself in the meantime.
2. **Situations**: the director maps backgammon event types to backgammon situations.
   Proposed text: "A game package may export `/situations ( event relation -- key-or-null
   true | false )`. The application passes it in the game context. When the package has
   none, a character uses the director's table only for a game its persona names under
   `/play`; for any other game only `/win`, `/lose` and `/spectate` on `/game-won` and
   `/match-won` are spoken. Personas key `/idle` and other free lines by game id." This is
   what `app.ps` does now, except that personas are not keyed by game (N7). No installed package exports
   `/situations`, so the test for "knows the game" is the persona's `/play` entry: backgammon
   keeps the director's table, checkers and dominoes get the neutral rule.
3. **Event visibility**: "A caller must pass events through `/events-for (events viewer)`
   when the definition understands it; the viewer is a seat or `/spectator`." The app does
   this now. `Match` itself should do it per participant.
4. **Seat counts**: `/seats [min max]` cannot say "2 or 4". The app probes `/new-state`
   with each count to find one the game accepts. A list of counts in `/meta` would remove
   the probe.
5. **Strategy state**: a `Strategy` needs `/snapshot` and `/restore` (N5, N6).
6. **Paint failure**: a lifecycle event for a failed paint (N1).
7. **Strategy parameters**: `strategy-for` now passes the persona's per-game dictionary
   through unchanged and adds `/seed`, `/level`, `/risk` and `/cube` in the form the
   strategies of section 4 take. The mapping of the two appetites belongs in the contract.

## 5. Corrections for `docs/security.md` (not edited)

- T3 says "the call is cut off and the app continues". True for the host. Before D3 it
  was false for the app after a cut inside an event delivery; it now holds because of
  `app-recover`. The cause should be reported upstream: `lib/events.ps` leaves `/busy`
  true when a handler is cut by a budget (`stopped` does not catch a budget cut).
- S2, S5, S13, S14 and S15 are listed as "not found". They now have tests in
  `tests/security/run.sh` (groups `budgets`, `files`, `gaps`, `prompt`).
- S15 as worded passes (a recalled note does not change a submitted action; notes are
  framed). N2 and N3 are two ways round the frame that the document does not list.
- PostScript `quit` is not mentioned (section 3 above).
- The operators `setsystemparams`, `setdevparams` and `startjob` exist in the
  interpreter. No test found a use for them; the document should say they were looked at.
- Section 5: with `GAMINGDEN_LLM` unset and a provider key in the environment, nothing is
  sent (`tests/security/run.sh outbound`). The document can cite the test.

## 6. Acceptance criteria (INIT.md section 14), read literally

| Criterion | Status | Evidence |
|---|---|---|
| Headless rules tests cover edge cases, invariants, invalid actions, chance replay and match completion | **Verified by test** | `tests/run-rules.sh` (18 files, three games), `tests/oracle/run-diff.sh` |
| A human can play a complete backgammon match against a character with legal moves, animated dice/checkers, speech and meaningful reactions | **Partially** | A complete match is tested with a strategy in the human's seat; a human turn is tested by keyboard and by pointer, not a whole match by input. Animation is seen in the screenshots, not asserted. Speech is the fake adapter; no audio was heard. |
| A second game can be installed without changing Rust; new personas, rooms and social policies likewise | **Verified by test** | `tests/integration.sh games packages`; binary SHA-256 unchanged |
| Save halfway, terminate the host, restart and restore exact game state, character identity and relevant memories | **Verified by test** for state, identity, transcript and memories; **partially** for what follows the restore (N5, N6) | `tests/integration.sh save` |
| Multiple avatars animate and react independently; speech/inference failures do not block gameplay; bounded conversation prevents runaway inference | **Verified by test** for failures and bounds; **partially** for independent animation (four avatars render and each speaks; independence of motion is seen in `gallery/app/den-four-avatars.png`, not asserted) | `tests/integration.sh chat`, `tests/actor/run.sh` |
| A four-seat game demonstrates multiplayer abstractions and hidden-information isolation | **Partially** | Dominoes runs with four seats through the app; events are filtered per viewer. Isolation is by convention only: a package can read any seat's tiles in memory (T5). No remote seat. |
| Local and remote adapters obey the same contracts; remote tests cover reconnect, duplicate commands, authorization and visibility when implemented | **Not implemented** | no remote adapter in the tree |
| Security tests enforce capabilities and quotas, or explicitly restrict distribution to trusted packages until those tests pass | **Verified by test**, in the second form | host limits and service capabilities are enforced; isolation between packages is not, and `docs/security.md` restricts distribution |
| Released builds use pinned released PSCat/psanim/psavatar versions, reproducible instructions and documented upstream changes | **Not verified here** | `scripts/setup.sh` pins a PSCat version; no release build was made or tested by QA |
| Human HTML and agent docs accurately reflect the working system; gallery includes actual rendered results | **Partially** | `gallery/app/` holds ten real screenshots from `tests/app/shots.sh`. The site and the other documents were not audited, apart from `docs/security.md` (section 5). |

### Flagship journey

| Step | Status | Evidence |
|---|---|---|
| Jerome enters a favorite room | **Partially** | the last room is restored; a room is chosen in the lobby. There is no "favorite". |
| The Professor greets him | **Verified by test** | `match`: "Good evening. I am Professor Quill..." and, next session, "Ah, Jerome. I kept your chair warm." |
| ...and remembers a previous match | **Verified by test** | the match memory is stored, recalled into the prompt, and the next greeting is about it (`match`, #65) |
| Jerome selects backgammon | **Verified by test** | `lobby` |
| Sophia joins as spectator | **Partially** | Sophia is a resident of the Den and is seated as spectator from the start; she does not arrive. |
| Dice and pieces animate | **Partially** | seen in screenshots; the presentation's busy state paces the app; not asserted frame by frame |
| Characters converse naturally | **Partially** | conversation, turn-taking and bounds are tested with fake replies; "naturally" needs a real model and a human judge |
| Jerome saves and exits | **Verified by test** | `save` |
| Next day the room, board and relationships restore | **Verified by test** | `save` (the clock is the fake one; "next day" is a second process) |
| Later a remote human joins and the group continues | **Not implemented** | |

## 7. Screenshots looked at

`tests/app/shots.sh` writes them to `gallery/app/`: `lobby-open`, `terrace-seaside`,
`den-midgame-chat`, `den-saved-at-2960`, `den-restored`, `den-game-won`, `den-match-over`,
`den-four-avatars`, `den-checkers`, `den-dominoes`. Each was opened and read. Defects
found that way are D6, D11 and D12 above. Still visible:

- `den-game-won.png`: the result plate (232..545, 424..515) covers a checker on the bar at
  (388, 425); the dimmed dice show beside it in `den-match-over.png` at (540..655, 450..490).
- `den-dominoes.png`: the name plate "Professor Quill" at (62..143, 331..349) fills its plate
  from edge to edge with no margin.
- `lobby-open.png`: every card description is cut with "..." after about 24 characters
  (for example "An evening study: pan..." at (98, 296)); the cards have room for one line only.
  Since #67 the card touched last is described in full above the buttons.
- The fake inference replies ("Fake reply 6538ee58.") are in the chat of every picture.
  They are what the test adapter answers, not a rendering fault.

## 8. Reproduce

```
bash scripts/setup.sh                      # pscat into .tools/, gdhost built
bash tests/run-all.sh                      # every suite, summary table
bash tests/integration.sh                  # or one group: match save chat lobby games packages security
bash tests/security/run.sh                 # or: budgets files manifests services prompt gaps snapshot outbound
bash tests/app/shots.sh                    # the screenshots in gallery/app/
bash tests/app/perf.sh; bash tests/app/perf.sh soak     # the tables of docs/performance.md
```

Test hooks of `app.ps` (all through `--set`): `seat0=bot`, `botlevel=N`, `extras=a,b`,
`solo=yes`, `rematch=yes`, `trace=yes`, `game=`, `room=`, `opponent=`, `length=`,
`autoplay=no`, `user=`.
