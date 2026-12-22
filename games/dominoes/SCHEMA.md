# Dominoes: rules, state schema v1, observations, events

Package `games/dominoes` (id `dominoes`). It implements the GameDefinition, Strategy and
Presentation of [docs/contracts/pkboardgame.md](../../docs/contracts/pkboardgame.md)
without changing that contract. Where this file says **convention**, the contract is
silent and this package chose; those places are listed again in the last section.

## 1. The game

Double-six block dominoes (28 tiles), no drawing.

- **Seats.** `4`: two partnerships, seats 0 and 2 against seats 1 and 3. `2`: heads-up.
  `/seats` in the config; any other number is refused (`/new-state` raises
  `dominoes-seats-must-be-2-or-4`). The default is 2, because `Match` assumes the
  minimum of `/meta /seats` when the config names none.
- **Deal.** Seven tiles each. With two seats the other fourteen are the boneyard: face
  down, never drawn from, never shown, not counted in any score.
- **First hand.** The holder of the highest double leads, and must lead that tile. With
  four seats every tile is dealt, so this is the double six. With two seats the doubles
  may all lie in the boneyard; then the heaviest tile leads (most pips; the higher end
  breaks a tie).
- **Later hands.** The winner of the previous hand leads any tile. After a blocked hand
  the leader is the winning side's seat with fewer pips left (the lower seat when they
  are level). After a tied hand the same seat leads again.
- **Play.** Clockwise (seat `s`, then `s + 1 mod n`). A tile must match one of the two
  open ends of the line. A double fits like any other tile and opens the same value.
- **Pass.** A seat that holds no fitting tile must pass; then `/pass` is its only legal
  action. A seat that can play may not pass.
- **Going out.** A hand ends when a seat plays its last tile. Its side scores the pips
  of every other hand, the partner's included.
- **Blocked.** A hand ends when every seat has passed in turn (`n` passes in a row). The
  side with fewer pips in hand scores the other side's pips. Level pips: nobody scores
  (`/kind /tie`).
- **Hands turned up.** When a hand ends, the tiles left in every hand are turned up to be
  counted: they become public in `/result /revealed`.
- **Match.** First side to `/target` points (config, default 100) wins. The score is per
  side: `/score [side0 side1]`, side = `seat mod 2`.

## 2. Tiles

A tile is a literal name `/tHL`, `H >= L`, the two pip values as digits: `/t64`, `/t00`.
A name cannot be confused with a score or a count, so "does this data mention tile X"
is a walk over its names (the isolation tests do exactly that). `/tile-values`
(`tile -- H L`) and `/tiles` (`-- [28 names]`) on the definition decode and list them.

## 3. State (authority side only)

```postscript
<< /schema 1 /game /dominoes /variant /block
   /seats 4  /target 100
   /teams [ [0 2] [1 3] ]        % [ [0] [1] ] with two seats
   /phase /deal                  % /deal /play /hand-over /match-over
   /hand-number 1
   /opening true                 % true in the first hand: the lead is forced
   /leader null                  % who leads this hand (null until the first deal ends)
   /turn null                    % seat to play in /play, else null
   /hands [ [tiles] ... ]        % HIDDEN. One array per seat, in the order dealt.
   /stock 28                     % tiles in nobody's hand and not on the table: the
                                 % undealt tiles during the deal, then 0 (14 with two seats)
   /line [ [tile a b seat] ... ] % the line, left to right. a is the value toward the
                                 % left end, b toward the right; seat laid it.
                                 % line[i][2] == line[i+1][1].
   /origin 0                     % index in /line of the first tile laid this hand
   /passed [ [values] ... ]      % per seat: the end values it has passed on this hand,
                                 % ascending, no repeats (what the table may infer)
   /passes 0                     % passes in a row up to now
   /score [0 0]
   /result null                  % after a hand, until /next-hand:
                                 % << /kind /out|/blocked|/tie  /seat who-went-out-or-null
                                 %    /team side-or-null  /points n  /pips [n per seat]
                                 %    /revealed [ [tiles] per seat ] >>
   /winner null >>               % the side that won the match
```

The boneyard is not stored: it is whatever is in no hand and not on the table. When a
hand ends `/hands` is emptied and its contents move to `/result /revealed`, so `/hands`
is hidden at every moment it is not empty.

`/current`: `/chance` in `/deal`, the seat in `/play`, `/simultaneous` in `/hand-over`
(`/actors` is then every seat, any of which may submit `/next-hand`), `/terminal` in
`/match-over`. `/returns`: for each seat, its side's score.

## 4. Chance: the deal

The deal is a **sequence of chance nodes, one per tile**: 28 with four seats, 14 with two.
At each node `/chance-outcomes` is `[[tile 1] ...]` for every tile in nobody's hand; the
tile drawn goes to seat `k mod n`, where `k` counts the tiles dealt so far in this hand.
After the last node the phase is `/play`. So the deal fits the contract's
`[[outcome weight] ...]` unchanged, the match log records the deal tile by tile, and
`/replay` reproduces it with `/force-chance` whatever the seed.

## 5. Actions

| Action | Legal when |
|---|---|
| `<< /type /chance /outcome tile >>` | `/deal`. A tile in nobody's hand. |
| `<< /type /play /tile t /end /left|/right >>` | `/play`, by `/turn`, `t` in its hand and matching that end. On an empty line `/end` is always `/right`: one action per tile, and in the first hand only the forced lead. A tile that fits both ends (including a line whose ends are equal) gives two actions. |
| `<< /type /pass >>` | `/play`, by `/turn`, when no tile of its hand fits. Then it is the only action. |
| `<< /type /next-hand >>` | `/hand-over`, by any seat. |

## 6. Observations and hidden information

`/observe state viewer`, `viewer` a seat or `/spectator`, returns a copy of the state
**without `/hands`**, plus:

| Key | Value |
|---|---|
| `/viewer` | the seat, or `/spectator` |
| `/public` | `true` for the spectator view only (a seat's view names its viewer and its hand) |
| `/counts` | `[n per seat]`: how many tiles each seat holds |
| `/ends` | `[left right]`, or `[ ]` when the line is empty |
| `/hand` | **seat viewers only**: the viewer's own tiles, in the order dealt |

So a seat sees: its own hand, how many tiles the others hold, the line with both ends
and who laid each tile, who has passed on which values, the scores, whose turn it is,
and after a hand the tiles turned up. During the deal it sees its own tiles so far. A
spectator sees no hand at all. `/stock` is a count; the boneyard's tiles are in no
observation.

What an observation may name is exactly: the viewer's hand, the tiles of `/line`, and
`/result /revealed`. The tile a seat must lead in the first hand is not written
anywhere: the leader works it out from its own hand, the others learn it when it is
played.

**`/legal` is computed from the seat's observation.** `/legal state seat` is
`/observe` followed by `/legal-from-observation` (`observation -- [actions]`, also a
message of the definition), which reads `/viewer /phase /turn /hand /line /opening`
and nothing else. A client or a strategy holding only an observation can call it.

**There is no `/from-observation`.** A state cannot be rebuilt from one seat's view
without inventing the other hands. Strategies work on the observation directly.
`/describe` and `/evaluate` take an observation, so they cannot say more than it holds;
`/evaluate observation seat` counts pips and playable tiles only when `seat` is the
viewer. `/describe-action` takes the state: its text for a chance action is
`(deals a tile)` and names no tile.

## 7. Events and their visibility (convention)

`/apply` returns plain dicts with `/type`. **Every event of this game carries
`/visible`: either `/all`, or an array of the seats that may be shown it.** A spectator
may be shown only `/all` events. `/events-for` (`events viewer -- events'`) on the
definition applies the rule; a host must filter with it before handing events to a
presentation, a commentator or a client, because `Match` returns and logs every event
unfiltered (that is the authority's record).

| Event | Keys | `/visible` |
|---|---|---|
| `/dealt-tile` | `/seat /tile` | `[seat]` |
| `/dealt` | `/seat /count /stock` | `/all` (says a tile went to the seat, not which) |
| `/hand-started` | `/hand-number /leader` | `/all` |
| `/played` | `/seat /tile /end /entry [tile a b seat] /remaining` | `/all` |
| `/passed` | `/seat /values [end values]` | `/all` |
| `/hand-won` | `/kind /out|/blocked /seat /team /points /pips /revealed /score` | `/all` |
| `/hand-tied` | `/kind /tie /seat null /team null /points 0 /pips /revealed /score` | `/all` |
| `/match-won` | `/team /score` | `/all` |
| `/hand-dealing` | `/hand-number /leader` | `/all` |

A dealt tile produces the private event first and the public one second, so that a
presentation's animation of the public one is not cut short by the other.

## 8. Strategies

`/random`, `/greedy`, `/partner` (see `strategy.ps`). Each answers `/choose` from the
observation, the legal array and the context. They read `/hand`, `/line`, `/ends`,
`/passed`, `/seats`; they never build or request a state.

## 9. Presentation

`board.ps` (`presentation` factory, themes in `themes.ps`: `/club`, `/midnight`,
`/cantina`). `/attach` takes the same context as the backgammon board:
`<< /parent /timeline /events /theme /submit /damage /seat /names /focus-on-click >>`,
`/names` one string per seat. It draws only from the observation it is given; another
hand is `/counts` tile backs. It ignores an event whose `/visible` does not include its
seat. Every action it submits is an element of the `legal` array it was given.

`/on-event` receives, for every event of an action, the observation after the whole
action. The tile that ends a hand therefore arrives with `/result` already set; the
board holds the banner and the hands turned up until that tile has landed (or the last
PASS has been shown), so nothing is revealed ahead of its animation.

## 10. Where the contract is silent (this package's conventions)

1. **Per-event visibility**: `/visible` and `/events-for`, section 7.
2. **Teams**: `/teams` in the state and observation, side = `seat mod 2`, `/score` per
   side, `/returns` gives each seat its side's score, `/team-of` on the definition.
3. **Seat counts that are not a range**: `/meta /seats [2 4]` means 2 or 4 here; 3 is
   refused by `/new-state`.
4. **Legal actions from an observation**: `/legal-from-observation`, section 6.
5. **Chance too large to enumerate**: one node per tile, section 4.
6. **Several seats may act but nothing is simultaneous**: `/hand-over` reports
   `/simultaneous` with every seat in `/actors`, as backgammon's `/game-over` does.
