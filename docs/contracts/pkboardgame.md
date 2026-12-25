# pkboardgame contract v1: games, matches, strategies, presentations

Status: normative for GamingDen 0.1. Library: `sdk/pkboardgame.ps` (pure PostScript on
`lib/oop.ps`, runs under plain `pscat --headless`). Conceptual reference: OpenSpiel.

Nothing here assumes two players, perfect information, alternating turns or a
rectangular board.

## 1. Terms

- **GameDefinition**: an object answering the messages of section 2. Stateless.
- **State**: a plain-data dict (runtime contract section 6) owned by the match. It always
  has `/schema` int and `/game` name.
- **Action**: a plain-data dict with `/type` name. Two actions are the same when they are
  structurally equal (`bg-equal`, deep comparison).
- **Seat**: an int `0..n-1`. `/chance` is the chance actor. Identity (who sits there) is
  the match's business, not the game's.
- **GameEvent**: a plain-data dict with `/type`, emitted by `/apply`. Semantic, for
  presentation, commentary and logs. Never authoritative.

## 2. GameDefinition messages

| Message | Stack | Meaning |
|---|---|---|
| `/meta` | `-- dict` | `/id /name /version /seats [min max] /variants [names] /capabilities [/chance /hidden /teams /simultaneous ...] /state-schema int`. `/hidden` has an effect: the characters then talk from the `/spectator` observation only, and nobody recommends a move (social contract section 4). Optional: `/sides [strings]`, what each seat plays with, in words that hold in every theme (`(the light checkers)`); the characters are told. |
| `/new-state` | `config -- state` | `config`: `/variant /seats n` plus game options. No randomness: initial chance is a chance node. |
| `/current` | `state -- actor` | A seat, `/chance`, `/simultaneous` or `/terminal`. |
| `/actors` | `state -- [seats]` | Seats that may act now (one seat, several when simultaneous, empty at chance or terminal). |
| `/legal` | `state seat -- [actions]` | Every action the seat may submit now. Empty when it is not that seat's turn. |
| `/chance-outcomes` | `state -- [[outcome weight] ...]` | Only at a chance node. Integer weights. `outcome` is plain data. |
| `/apply` | `state action -- events` | Mutates `state`. Caller guarantees legality (the match checks). A chance action is `<< /type /chance /outcome o >>`. |
| `/clone` | `state -- state'` | Deep copy. |
| `/observe` | `state viewer -- observation` | `viewer` is a seat or `/spectator`. A copy with everything that viewer may not see removed. `/public` true when it equals the spectator view. |
| `/terminal?` | `state -- bool` | |
| `/returns` | `state -- [number per seat]` | Final (or running) score. |
| `/describe-action` | `state action -- string` | Short human text: `(24/18 with the 6)`. |
| `/describe` | `observation -- string` | A few lines of text for a log or a language model. Never includes hidden data (it takes an observation). |
| `/evaluate` | `observation seat -- dict` | Optional. Cheap heuristic facts for coaching: game-specific keys, always `/summary` string. |

A definition is the value the entry file leaves in `/GameDefinition` of its package dict;
the application gets that dict from `gd-package`. There is no registration call.

**Sides.** A game with `/teams` among its capabilities keeps `/teams` in its state and in every
observation: an array with one array of seats per side, `[ [ 0 2 ] [ 1 3 ] ]`. It is public, it
does not change during a match, and it is in the state and not in `/meta` because it depends on
the number of seats. `/returns` still has one number per seat, the same for every seat of a side.
An event that belongs to a side and to no one seat has `/team`, the index of the side.

**Situations.** The package dict may also hold `/situations`
(`event relation -- key-or-null true | false`): which situation of the personas (social contract
section 1) an event is, for a character to whom it is `/own`, `/partner`, `/opp` or `/spectator`.
Null means nobody comments; false leaves the event to the application. It gets the events the
whole table sees and must not tell more than they do. Checkers and dominoes have one.

`manifest.toml` of a game adds the table below. It reaches the application with the rest
of the manifest, but the host does not check it and nothing reads it today: the
application and `Match` use `/meta`.

```toml
[game]
seats = [2, 2]                # [min, max]
variants = ["standard"]
capabilities = ["chance"]     # as in /meta
strategies = ["random"]       # ids of the strategies the package registers
```

## 3. Match (authority): class `Match`

```postscript
<< /definition def /config cfg /seed 42 /id (m-0001) >> /new Match send   % -- match
```

| Message | Stack | Meaning |
|---|---|---|
| `/seat` | `seat participant-id --` | Bind an identity (string) to a seat. |
| `/submit` | `command -- result` | `command`: `<< /by participant-id /action a /expect version /key idem-string >>`. `/expect` and `/key` optional. |
| `/advance-chance` | `-- result` | At a chance node draw an outcome from the match PRNG and apply it. |
| `/force-chance` | `outcome -- result` | Replay and tests: apply a given outcome (must be one of `/chance-outcomes`). |
| `/observe` | `participant-id -- observation` | By identity; unknown ids get the spectator view. |
| `/legal-for` | `participant-id -- [actions]` | |
| `/state` `/version` `/log` | | Read access for the authority side only. |
| `/snapshot` | `-- dict` | Plain data: `/schema /id /game /game-version /config /seed /rng /state /version /log /seats /keys`. |
| `/restore` | class message: `definition dict -- match` | |
| `/replay` | class message: `definition dict -- match` | Play the game again from `/config`, `/seats` and `/log` only, forcing recorded chance outcomes; the result's state must equal the snapshot's `/state`, else the error is `/bg-replay-mismatch`. Then `/rng` and `/keys` are taken from the snapshot, so that the match can go on. |
| `/listen` | `proc --` | `proc`: `entry --`, called after each applied action. |
| `/participant` | `seat -- id-or-null` | Who sits there. |
| `/game` | `-- definition` | |

`result` is `<< /ok true /version n /events [...] /entry e >>` or
`<< /ok false /error name /version n >>` with errors `/not-seated /not-your-turn /illegal
/stale /terminal /not-chance`. A repeated `/key` returns the first result again
(`/duplicate true`) and applies nothing. Only the key of an accepted command is kept: a
refused command can be sent again with its key.

`/submit` checks in this order and reports the first that fails: the `/key` (a known one
returns at once), `/not-seated`, `/stale`, `/terminal`, `/not-your-turn`, `/illegal`.

A log entry: `<< /seq n /actor seat-or-/chance /by id-or-null /action a /events [...] >>`.
Versions count applied actions from 0.

PRNG: a 31-bit linear congruential generator kept in the snapshot (`/rng`), implemented in
PostScript (`bg-rng-next`), so replays do not depend on the interpreter's `rand`.

## 4. Strategy

An object answering `/choose`: `observation legal context -- action`, where `context` is
`<< /definition def /seat s /rng-seed n /budget-ms n >>`. `/budget-ms` is a hint
that a strategy may use to limit its search; only the host's dispatch budget is enforced.
`bg-play-step` gives 50, `app.ps` gives 300. `/choose` returns one of `legal`. It may
use `/clone` and `/apply` on **its own state built from the observation**
(`/from-observation` on the definition when the game supports it); it never sees the
match. A strategy package registers `<< /id /name /games [ids] /levels [...] /make { config -- strategy } >>`.

A strategy that keeps anything between two calls of `/choose` (a random stream, the rest
of a planned turn) also answers these two, or a match does not go on after a restore as it
would have without the interruption:

| Message | Stack | Meaning |
|---|---|---|
| `/snapshot` | `-- dict` | Everything it keeps, as plain data (runtime contract section 6) nested at most 8 deep, because it is saved inside other data; anything else is not saved. Not its configuration: `/make` gives that again. |
| `/resume` | `dict -- bool` | Take a dict that `/snapshot` answered. It is stored data: check its shape. `false` means it was not usable and nothing changed. |

Both are optional; a strategy without them starts afresh after a restore. The random stream
is saved, not derived from the match version, because a planned turn has to be saved in any
case. The match does not know its strategies, so whoever seats them saves their state beside
the match snapshot, with each strategy's registered `/id`, and gives it back only to a
strategy of that id (`bg-strategy-save`, `bg-strategy-resume` in `sdk/pkboardgame.ps`;
`/table` in the snapshot of `app.ps`). The `/rng-seed` of the context must also be the same
after a restore: the application saves it.

## 5. Presentation

An object created by the game package's `/presentation` factory:

| Message | Stack | Meaning |
|---|---|---|
| `/attach` | `context --` | `context`: `/parent` canvas (the board layer's area), `/timeline`, `/events`, `/theme` a name, a dict or null, `/submit` proc (`action --`), `/seat` the local human seat or null, `/damage` proc. |
| `/sync` | `observation legal --` | Set the picture to this observation, no animation. |
| `/on-event` | `game-event observation legal --` | Animate one event toward the new observation. |
| `/busy?` | `-- bool` | True while an animation that should hold the next event is running. |
| `/detach` | `--` | Cancel its timeline group, drop its canvases. |
| `/key` | `event -- taken?` | Optional. A key event given to it directly, as if it had the focus: the text box of the room passes Tab, Space and the arrows on after a message was sent. |
| `/set-names` | `[names] --` | Optional. The seats' names from now on, as `/names` of the attach context: the stored character of a visiting opponent may have another name than its package, and is read after the match has started. |
| `/turn-hint` | `-- string-or-null` | Optional. What the local player is told to do now, in a few words; null when it is not their turn. The characters are told it and may say it to the whole room, so in a game that hides something it must be the same whatever the player holds (dominoes always says to press Pass "if no tile fits"). |

It draws only from observations, so a spectator view cannot leak. Themes are dicts of
colours, procedures and sizes, kept by the game package under a name. `app.ps` passes the
room's `/board-theme` name; a name the game does not have gives the board's default. Packages
of kind `theme` are not loaded by anything yet. A presentation may split its painting into a
static and a dynamic part (runtime contract section 11).

## 6. Backgammon state schema v1 (`games/backgammon`)

```postscript
<< /schema 1 /game /backgammon /variant /standard
   /board [ 24 ints ]     % index 0..23. >0: seat 0 checkers, <0: seat 1 checkers.
                          % Seat 0 moves from high index to low (home 0..5, bears off below 0).
                          % Seat 1 moves from low to high (home 18..23, bears off above 23).
                          % Start: [ -2 0 0 0 0 5  0 3 0 0 0 -5  5 0 0 0 -3 0  -5 0 0 0 0 2 ]
   /bar [0 0]  /off [0 0]
   /phase /opening        % /opening /roll /rolling /move /double-offered /game-over /match-over
   /turn 0                % seat to act (meaningless in /opening)
   /dice [ ]              % the two dice as rolled, [ ] before a roll
   /left [ ]              % dice values not yet played this turn (4 values after doubles)
   /steps [ ]             % steps played this turn, for undo: << /from /to /die /hit >>
   /cube << /value 1 /owner null >>      % owner: null (centred) or seat
   /score [0 0]  /match-length 5         % 0 = money game (no Crawford, cube unlimited)
   /crawford false        % true during the Crawford game
   /crawford-done false
   /game-number 1
   /winner null /result null             % after a game: seat, << /kind /single|/gammon|/backgammon /points n >>
>>
```

Actions:

| Action | Legal when |
|---|---|
| `<< /type /chance /outcome [d1 d2] >>` | `/opening` (d1 != d2, d1 is seat 0's die; the higher die's seat moves first with both dice) and `/rolling`. |
| `<< /type /roll >>` | `/roll` phase, by `/turn`. Leads to `/rolling` (chance). |
| `<< /type /double >>` | `/roll` phase, by `/turn`, cube centred or owned by that seat, not the Crawford game, and a win at the present cube value would not already win the match (the last two do not apply to a money game). Leads to `/double-offered`, opponent to act. |
| `<< /type /take >>` `<< /type /drop >>` | `/double-offered`, by the opponent. |
| `<< /type /move /from f /to t /die d >>` | `/move` phase. `f`: index or `/bar`; `t`: index or `/off`. Only steps that begin some **maximal** turn: both dice must be played when possible; if only one can be, the higher when either could; doubles up to four. |
| `<< /type /undo >>` | `/move` phase with `/steps` not empty. |
| `<< /type /end-turn >>` | `/move` phase when no legal `/move` remains (including a roll with no legal move). |
| `<< /type /next-game >>` | `/game-over`, by either seat. |

Extra definition messages for backgammon: `/turns` (`state -- [[step ...] ...]`, every
distinct maximal turn from the current position, deduplicated by resulting position),
`/turn-results` (`state -- [<< /steps [step ...] /position [28 ints] >> ...]`, the same turns
with the position each leads to: the 24 of `/board`, then the 2 of `/bar` and the 2 of `/off`),
`/pips` (`state seat -- n`), `/from-observation` (`observation -- state`; the game has no
hidden information).

Events: `/opening-roll (/dice /seat)`, `/rolled (/seat /dice)`, `/moved (/seat /from /to /die /hit)`,
`/undone (/seat /from /to /die /hit)`, `/no-move (/seat)`, `/turn-ended (/seat)`,
`/doubled (/seat /value)`, `/taken (/seat /value)`, `/dropped (/seat)`, `/game-won (/seat /kind /points /score)`,
`/match-won (/seat /score)`, `/game-started (/game-number /crawford)`.

Scoring: single 1, gammon 2 (loser bore off none), backgammon 3 (loser bore off none and
has a checker on the bar or in the winner's home board), times the cube. Crawford rule:
the first game after a player reaches match point minus one is played without doubling.
No Jacoby, no beavers, no automatic doubles in `/standard`.

## 7. Open points found by the second and third games (2026-12-22)

Checkers and dominoes were written against sections 1 to 5 without changing the SDK.
Each point below is what the packages do today; only those marked settled are normative.

| Point | Today | Proposed |
|---|---|---|
| Event visibility | `Match` gives every event to every listener. Dominoes marks events `/visible` (`/all` or seats) and answers `/events-for (events viewer -- events)`. | `/visible` in the contract; `Match` filters per participant. A caller must use `/events-for` when the definition understands it. |
| Hidden information | `/from-observation` cannot exist without inventing hands; dominoes answers `/legal-from-observation`. | Make `/legal-from-observation` the optional message; strategies for `/hidden` games work on observations only. |
| Teams | Settled 2026-12-24 (#62): `/teams` in state and observation, section 2. | |
| Seat counts | `/seats [min max]` cannot say "2 or 4". | Allow a list of counts. |
| One identity on two seats | `Match /observe` resolves an id to its first seat. | Observe by (id, seat). |
| Chance | A deal is one chance node per tile (28 log entries). | A sampled-chance message, or batched entries. |
| Observation per event | `/on-event` gets one observation per action. | One per event, or a note that the observation may be ahead of the event. |
| Draws | Checkers returns 0 for both seats; `/outcome` kinds are per game. | A standard `/draw` outcome. |
| Set-up positions | Checkers accepts `/board` and `/turn` in config so a set-up match replays. | A standard `/position` config key. |
| Situations and vocabulary | Settled 2026-12-24 (#42): `/situations` in the package dict, section 2; `/game-lines` in personas. | |
| Strategy defaults | Personas carry `/play` per game id; other games get the last registered strategy. | Manifest names a default strategy and a level mapping. |
| Theme ids | The room's `/board-theme` is passed as is; unknown ids fall back per game. | State that ids are shared hints and unknown ids must fall back. |
| Config | Unknown config keys are ignored by both packages. | Say so. |
| Attach context | `/names` and `/focus-on-click` are used by all three boards. | Add to section 5. |
| Budget | `bg-play-step` fixes `/budget-ms 50`. | Parameter. |
