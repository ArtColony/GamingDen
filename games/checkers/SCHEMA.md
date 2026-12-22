# Checkers (English draughts): state schema v1

Package `games/checkers`, game id `checkers`, variant `english`. The contract is
[docs/contracts/pkboardgame.md](../../docs/contracts/pkboardgame.md); this file is the
game's own part of it (what section 6 of that contract is for backgammon). Everything
here is plain data (runtime contract section 6).

## Board and squares

The 32 dark squares carry the standard draughts numbers 1 to 32. Actions, events and text
use those numbers; `/board` is an array of 32 ints where **index = square - 1**.

```
        col  0   1   2   3   4   5   6   7
row 0          1       2       3       4        Dark (seat 0) starts on 1-12
row 1      5       6       7       8
row 2          9      10      11      12
row 3     13      14      15      16
row 4         17      18      19      20
row 5     21      22      23      24
row 6         25      26      27      28
row 7     29      30      31      32            Light (seat 1) starts on 21-32
```

Row = `(square - 1) / 4`; square k (0..3) of a row is in column `2k + 1` on even rows and
`2k` on odd rows. Seat 0 is **Dark**: it moves first and its men move toward higher
numbers (crowned on 29-32). Seat 1 is **Light**: its men move toward lower numbers
(crowned on 1-4). So the usual notation reads as usual: `11-15`, `22-18`, `15x22`.

Square values: `0` empty, `1` Dark man, `2` Dark king, `-1` Light man, `-2` Light king.

## State

```postscript
<< /schema 1 /game /checkers /variant /english
   /board [ 32 ints ]     % start: twelve 1, eight 0, twelve -1
   /turn 0                % the seat to act
   /phase /play           % /play or /game-over
   /jumper null           % the square (1..32) of the piece that must go on jumping, or null
   /ply 0                 % whole turns played
   /quiet 0               % consecutive whole turns with no capture and no man move
   /draw-moves 40         % the game is drawn when /quiet reaches 2 * /draw-moves
   /history [ ]           % position keys since the last capture or man move (see Draws)
   /last null             % the turn being played or just played:
                          %   << /seat s /path [ from to to ... ] /captured [ squares ] >>
   /winner null           % after the game: the winning seat, null for a draw
   /result null           % after the game: << /kind /win|/draw /reason name >>
>>
```

Config for `/new-state` (and so for a `Match`): `/variant /english` (the only one),
`/draw-moves n` (default 40), and for problems and tests a set-up position: `/board`
(32 ints as above, default the starting position) and `/turn` (default 0). The position
is taken as given; it is the caller's business that it is a possible one. Seat count is
always 2.

`/reason`: `/no-pieces` or `/no-moves` (the loser's situation) for a win; `/no-progress` or
`/repetition` for a draw. `/returns` is `[ 1 -1 ]`, `[ -1 1 ]` or `[ 0 0 ]`.

The game has perfect information: `/observe` gives every viewer a copy of the state with
`/public true` added, and `/from-observation` takes that key off again.

## Actions

One action type. A turn is one action, or several when a piece makes a multi-jump.

| Action | Legal when |
|---|---|
| `<< /type /move /from sq /to sq >>` | `/play`, by `/turn`. A man moves one square diagonally forward, a king one square diagonally either way, onto an empty square. A capture jumps an adjacent opposing piece onto the empty square directly behind it (men forward only, kings either way) and removes that piece. **If any capture exists, only captures are legal.** After a capture, if the same piece can capture again, `/jumper` is set and only that piece's captures are legal for the same seat; the turn passes when it cannot. A man that reaches the far row is crowned and its turn ends there, even if the new king could capture. |

There is no chance node: `/current` is never `/chance` and `/chance-outcomes` is `[ ]`.
There is no "huff" (a missed capture cannot happen, the match refuses the move) and no
rule to take the largest capture: any capturing sequence may be chosen, but once begun it
must be finished.

Text (`/describe-action`): `11-15` for a move, `22x15` for a capture. A whole multi-jump
reads `1x10x19` (in `/describe`, from `/last`).

## End of the game

- **Win**: after a turn, the player to move has no piece (`/no-pieces`) or no legal move
  (`/no-moves`); the player who just moved wins.
- **Draw, no progress** (`/no-progress`): 40 consecutive moves by each side (80 whole
  turns, `/quiet` = 2 x `/draw-moves`) without a capture and without a man move. This is
  the 40-move rule of English draughts applied automatically, without a claim.
- **Draw, repetition** (`/repetition`): the same position with the same side to move
  arises for the third time. `/history` holds one 33-character ASCII string per position
  reached at the end of a turn since the last capture or man move (`A`..`E` for the
  values -2..2 of the 32 squares, then `0` or `1` for the side to move); those two kinds
  of move are irreversible, so older positions can never recur and the array is emptied.

A finished game is terminal (`/phase /game-over`); a new game is a new match.

## Events (from `/apply`)

| Event | Keys |
|---|---|
| `/moved` | `/seat /from /to`, `/king` (the piece was a king before the move), `/capture` (the square of the piece taken, or null), `/capture-king` (it was a king), `/hit` (true for a capture: the key the SDK director's stock situation table reads), `/crowned`, `/continues` (the same piece must jump again) |
| `/turn-ended` | `/seat` (who just finished) |
| `/game-won` | `/seat /reason /points 1` |
| `/game-drawn` | `/reason` |

## Extra definition messages

| Message | Stack | Meaning |
|---|---|---|
| `/turns` | `state -- [ [sq sq ...] ... ]` | Every whole turn of the player to move as a path of squares (from the jumper only, in the middle of a multi-jump). |
| `/perft` | `state depth -- n` | Positions after `depth` whole turns (a multi-jump counts once), for tests. |
| `/from-observation` | `observation -- state` | |

`/evaluate` (`observation seat -- dict`): `/men [a b]`, `/kings [a b]`, `/pieces [a b]`,
`/material-lead` (the seat's lead in men, a king counting 1.5), `/advancement [a b]` (rows
the men have advanced), `/back-rank [a b]` (men still on the home row), `/mobility [a b]`
(whole turns each side would have on the move), `/must-capture` bool, `/quiet`, `/summary`.
