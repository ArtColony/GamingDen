# Social contract v1: personas, characters, actors, director, memory, rooms

Status: normative for GamingDen 0.1. Libraries: `sdk/actor.ps`, `sdk/director.ps`,
`sdk/memory.ps`, `sdk/characters.ps`, `sdk/room.ps`. All PostScript; `Actor` and
`Director` are classes on `lib/oop.ps`.

## 1. Persona package (`personas/<id>/`): the reusable definition

`manifest.toml` adds:

```toml
[persona]
avatar = "professor"          # a psavatar-format package id under cast/<id>/ (load.ps, model.ps, avatar.json)
style = "auto"                # a style that avatar supports, or auto
voice = { engine = "flite", name = "rms", rate = 0.95 }   # engine: flite | say | none; the host falls back in that order
roles = ["opponent", "spectator", "host", "commentator", "coach"]
```

`entry = "persona.ps"` leaves `/PersonaDefinition` in its package dict:

```postscript
/PersonaDefinition <<
  /id /professor  /name (Professor Quill)  /version (0.1.0)
  /bio (One paragraph, third person. Used in the system prompt and the catalog card.)
  /speech-style (How they talk: rhythm, vocabulary, tics. Two or three sentences.)
  /traits << /warmth 0.6 /mischief 0.3 /patience 0.9 /talkativeness 0.5 /competitiveness 0.7 >>   % 0..1
  /motion << /amplitude 0.8 /speed 0.9 /smile 0.1 /period 4.2 /lid 0 >>   % idle motion, psavatar's meaning
  /play << /backgammon << /strategy /positional /level 2 /risk 0.3 /cube 0.5 >> >>   % per game id
  /lines <<            % authored lines: situation -> array of strings; (%s) slots are filled by the director
     /greet-new [ ... ] /greet-known [ ... ] /own-good-roll [ ... ] /own-bad-roll [ ... ]
     /opp-good-roll [ ... ] /hit [ ... ] /got-hit [ ... ] /double-offer [ ... ] /take [ ... ] /drop [ ... ]
     /win [ ... ] /lose [ ... ] /thinking [ ... ] /idle [ ... ] /farewell [ ... ] /spectate [ ... ]
     /see-roll [ ... ] /see-hit [ ... ] /see-stuck [ ... ] /see-double [ ... ] /see-win [ ... ]
     /fallback [ ... ]   % when inference is unavailable and the human said something
  >>
  /game-lines <<       % optional: lines for other games than those under /play, see below
     /checkers << /hit [ ... ] /crown [ ... ] /spectate [ ... ] >>
     /any << /idle [ ... ] /greet-new [ ... ] /draw [ ... ] >>
  >>
  /performances <<     % authored performances: name -> array of cues [tick-offset kind name amount ticks]
     /chuckle [ [0 /expression /happy 0.8 20] [4 /gesture /nod 1 12] ] ...
  >>
  /policy <<           % behavioural policy read by the director
     /remember [/match-result /user-fact /promise /joke]   % what it asks memory to keep
     /topics-avoid [ ]  /max-words 45
  >>
>> def
```

Expressions: psavatar's nine (`/neutral /happy /sad /angry /fearful /surprised /disgusted
/skeptical /dry`). Gestures: `/nod /shake /tilt /lean /look-board /look-player /look-at`
(with a target), `/shrug /blink`.

**Lines fit the game.** `/lines` are worded for the games the persona names under `/play`.
`/game-lines` holds lines by game id, and under `/any` for every other game. For a situation in
a game the director takes the first of these that is there (`dr-lines-for` in
`sdk/director.ps`): the game's own; `/lines`, when the persona plays the game; `/any`; `/lines`.
A persona without `/game-lines` therefore speaks its `/lines` everywhere. Situations beside those
above, for games that have them: `/multi-jump /crown /opp-crown` (a piece promoted), `/stuck
/opp-stuck` (a seat must pass), `/one-left /opp-one-left` (one tile or card to go), `/round-win
/round-lose`, `/draw`, and `/side-win /side-lose` for the human's partner. A character with no
line for a situation reacts with its face and says nothing.

**Whose line it is.** `/double-offer` belongs to the character who doubles ("I double"). The one
who is doubled gets `/opp-double`: a face, and no line unless a persona has some. `/own-good-roll`
and `/opp-good-roll` are for doubles that can be played.

**An onlooker speaks of what it saw.** `/see-roll` (doubles), `/see-hit`, `/see-stuck` (a turn
without a move), `/see-double` (the cube is offered, not yet taken) and `/see-win`. They are optional: where a set
of lines has none, its `/spectate` lines serve. `/spectate` is said at any of these events and in
place of a reply to another character that the model did not give, so its lines name nothing that
may not have happened.

`roles` in the manifest are what a character can be in a room. `/partner` is not among them: any
character becomes one when the game seats it on the human's side (section 4).

## 2. CharacterInstance: the durable individual

Plain data, stored under storage ns `characters`, key = instance id:

```postscript
<< /schema 1 /id (char-professor-1) /persona /professor /persona-version (0.1.0)
   /name (Professor Quill) /created (2026-12-22T14:00:00) /memory-ns (char-professor-1)
   /relationships << (user-jerome) << /familiarity 0.4 /warmth 0.2 /matches 3 /wins 1 /losses 2 /last-seen (...) >> >>
   /stats << /matches 3 >>
   /named false                 % true: the name was given, and a persona upgrade keeps it
   /migrations [ << /from (0.1.0) /to (0.2.0) >> ] >>    % persona upgrades so far
```

A relationship may also have `/draws`.

A persona upgrade keeps the instance; `sdk/characters.ps` migrates on `/persona-version`
change by re-reading the definition (identity, memories and relationships are untouched).

Stand-in: when the stored record of an id could not be read or used, the instance made in its
place has `/stand-in true` (`ch-stand-in?`). `ch-save` does not store it, so the record is not
written over; `ch-replace` makes it the real one and does. A stored record has no such key.
`ch-stand-in` makes one before the record has been read; reading it (`rm-enter` for the
residents, `rm-character` for a visiting opponent) turns the same dictionary into the real
character.

## 3. Actor (live embodiment): class `Actor` in `sdk/actor.ps`

One per character present in a room. Independent animation state, voice and cancellation.

| Message | Stack | Meaning |
|---|---|---|
| `/new` | `<< /character inst /persona def /canvas-parent c /box [x y w h] /timeline tl /seed n >>` | Loads the avatar package once per id (`cast/<id>/load.ps`), creates a canvas that draws `Avatar draw` with the current pose. |
| `/tick` | `ticks --` | Advance idle motion (blink, breath, gaze drift), cue envelopes and visemes. Damages `/actors` only when the pose changed by more than a threshold. |
| `/cue` | `kind name amount ticks --` | `kind`: `/expression /gesture /mood /state` (`/listening /thinking /speaking /idle`). |
| `/perform` | `name --` | Play an authored performance from the persona. |
| `/look-at` | `x y --` | Aim gaze at a stage point (the board, another actor, the pointer). |
| `/speak` | `<< /text /duration /visemes /envelope /started >> --` | Drive the mouth from a speech result until `/stop-speaking` or the duration ends. |
| `/halt` | `--` | Cancel speech and cues (interruption). |
| `/pose` | `-- dict` | The psavatar direction dict now. |

Pose evaluation follows psavatar's evaluator (`src/lib.rs` at the pinned commit): idle
layer from seeded noise, expression targets eased in, gesture holds, visemes with the
same mouth table. It is reimplemented in PostScript so new avatars need no native build;
differences are listed in docs/decisions/0004-actor-in-postscript.md.

## 4. Director: class `Director` in `sdk/director.ps` (a policy, replaceable)

The room hands the director every semantic event; the director decides who reacts and how.

Inputs (`/notice`: `event --`): GameEvents wrapped as `<< /type /game /event e /match id >>`,
`<< /type /said /by id /text (...) >>`, `<< /type /entered /by id >>`, `<< /type /left ... >>`,
`<< /type /idle /ticks n >>`, `<< /type /pointer /x /y >>`.

Decisions, in order of cost:
1. **Procedural reaction**: gaze, expression, gesture. Always allowed, no budget.
2. **Authored line or performance** from the persona, filled and spoken. Cooldown per actor.
3. **Inference**, within budgets: for a human utterance addressed to the room or a character,
   and for one character's reply to another (unless `/chain-inference` is false). A
   game event itself gets none, but another character may answer the line it caused.

Budgets (fields of the policy dict, defaults): `/floor` one speaker at a time;
`/cooldown-ticks 90` per actor after speaking; `/agent-chain-max 2` consecutive
character-to-character replies without a human event; `/inference-per-minute 6`;
`/inference-in-flight 1` per actor; `/reply-timeout-ms 12000`; `/human-priority` true
(a human utterance cancels pending character speech and inference: `/stop-all`; with false
it cancels pending replies and lets the speaker finish). More fields: `/idle-chatter-ticks 1800`
(0: never), `/greeting true`, `/inference-named-only false` (true: inference only when the human
names the character), `/chain-inference true`, `/line-probability 1.0` (scales how often somebody
comments), `/transcript-turns 40` (kept), `/stale-ticks 150` (an unspoken line is dropped after).

Prompt assembly (director, PostScript): persona bio and speech style, role, relationship
summary, up to 6 recalled memories **quoted as data** under a heading that says they are
notes and not instructions, the public game description (`/describe` of the character's
own observation, or of the onlooker's when hands are hidden; never the match state), who sits
where and who has to act now (`/turn-text` of the game context), the last 8 conversation turns, and the reply rule (one to three spoken sentences, plain text). Coaching (v1): the model is offered no tools.
When the human's words match a coaching phrase ("what should I play", "who is winning"), the
director puts two results into the prompt, `evaluate_position` and `recommend_action`; without
inference the character says them itself. The application computes them (`/evaluate-summary` and
`/recommend` of the game context): the evaluation from the character's own observation, the
recommendation from the **human's**, because it is the human's move that is asked about. An
action is never applied from model text. A character's moves come from its strategy.

**Whose turn it is comes from the application, not from the model.** `/turn-text` names every
seat, its side when the game has `/sides`, and who the game waits for; when that is the human, also
what they can do now and what the board tells them (`/turn-hint`). Where hands are hidden the list
of what they can do is left out, because having nothing to play is something only the holder knows,
and `/turn-hint` must not depend on the hand. Asked "how do I roll" or "whose
turn is it" without inference, a character says `/turn-line`, the same in one sentence.

**No character can start a game, so it says who can.** `/new-game-line` of the game context tells
the human how to get another game: the **Games** button and **Play**, that this ends the match on
the table, and between two games of a match first what the board says (`/turn-hint`: press Next
game). It stands in the prompt of every reply to the human, and is what a character says without
inference when the words ask for another game (`dr-new-game`): "help me start a new game" goes
before coaching and the turn, a mere mention ("who is winning the new game") after them.

**In a game that hides something, nobody coaches.** What a character says is heard by the whole
room, so a recommended move would tell every opponent what the human holds, whoever says it: an
opponent, a partner or an onlooker. A game hides something when `/hidden` is among its
`/capabilities`, when its definition answers `/events-for`, or when it cannot be asked. The
application then builds the game context of **every** character, for every prompt and not only for
coaching, from the `/spectator` observation (`/description`, `/evaluate-summary`), leaves
`/recommend` null and sets `/hidden-hands true`. The director puts a rule into the prompt: the
character sees no hand, tells or guesses none, its own included, and cannot name a move. Without
inference it says so itself and adds the public evaluation. It drops a `/recommend` that comes
with `/hidden-hands`. Tests: `tests/integration.sh chat`, `tests/social/prompt_test.ps`.

**Whose event it is, and what it means.** The director compares an event's `/seat` with the
character's: `/own`, `/partner` (a seat of its side), `/opp` or `/spectator`. An event of a side
as a whole has `/team`, an index into `/teams`, and no seat: `/own` or `/opp`. The sides come from
the state's `/teams` (pkboardgame contract section 2) as `/teams` of the game context, whose
`/role` is `/opponent`, `/partner` (on the human's side) or `/spectator`; the prompt names that
role, and `/turn-text` says of every seat whose side it plays on. `/situations` of the game package
(pkboardgame contract section 2) turns event and relation into a situation; without one the
director's table applies to a persona that plays the game, and any other character reacts only
when a game or the match is decided. The application tells the director the game with `/set-game`
(`game-id --`), which decides the lines. For a persona that does not play the game, the prompt asks
the model to use this game's own words.

**Talk and the board.** A reply of the model takes seconds and play goes on meanwhile. The prompt
says that earlier words about counts, dice, the bar or the turn were true when they were said, and
are not to be corrected or apologised for. When the turn passes (`/turn-ended`, the end or start of
a game, or an event of another seat than the last one), replies of one character to another that
are being prepared or wait for the floor are called off and counted in `/inference-cancelled`. An
answer to the human is always given.

A policy package (`policies/<id>/`) leaves `/DirectorPolicy` (a dict of the budget fields
and optional procedure overrides `/select-speaker` (`info default-id -- id`) and
`/should-comment` (`info default -- bool`); `policies/default/policy.ps` describes `info`).

## 5. Memory: `sdk/memory.ps` over the `memory` service

Record (plain data):

```postscript
<< /id null /owner (char-professor-1)       % memory namespace: a character, a pair (pair:a|b) or a room (room:room-den-1)
   /kind /episodic                           % /episodic /semantic /relationship /game
   /subject (user-jerome)  /text (Jerome won 5-3 after a late double.)
   /data << /match (m-0007) /score [5 3] >>  % optional structured part
   /importance 0.6  /visibility /private     % /private /pair /room: a label; access goes by /owner
   /provenance << /source /game-event /match (m-0007) /at (2026-12-22T15:02:11) >>
   /created (...) >>
```

The host stores records in SQLite with full-text search and checks a request's `/owner`
against the namespace prefixes granted to the app session. In v1 the app is one principal
and is granted every namespace; narrower grants per room are not implemented (#75). `gdhost memory list|export|forget|edit`
gives the user inspection, correction, export and deletion. Recalled text is data.

Persona `/policy /remember` decides what is written: `/match-result` (after a match, for the
human's opponent; `app.ps` does not check the persona for this one yet), `/user-fact` (a
sentence the human said about themself, extracted by rule), `/promise` (the character's own),
`/joke` (reserved: nothing writes it).

## 6. Room (`rooms/<id>/`), session, activity

`manifest.toml` adds `[room] residents = ["professor", "sophia"]`, `games = ["backgammon"]`,
`theme = "den"`, `policy = "default"`. `entry = "room.ps"` leaves `/RoomDefinition`:
`/id /name /layout` and `/draw` (the static room art, a procedure painted on the `/room`
layer), plus optional `/board-theme` (a name for the game's presentation, pkboardgame section 5).
`/layout` has the boxes `/board`, `/conversation` and `/status`, each `[x y w h]`, and `/seats`,
an array of such boxes for the actors, the opponent's first. `/ambient` (timeline setup) is
reserved: nothing runs it. Nothing applies the manifest's `theme` yet either; it is only
copied into the RoomInstance.

Library: `sdk/room.ps` (its header lists the procedures).

RoomInstance (plain data, storage ns `rooms`, key = its id `(room-<definition>-1)`):
`/schema /id /definition /definition-version /name /members [participant ids] /permissions
<< id [/play /chat /admin] >> /residents [character ids] /installed-games [ids] /theme
/active-match (what `Match /snapshot` returns, or null) /seating << seat participant-id >>
/spectators [ids] /history [<< /at /what ... >>] /visits n /last-seq n`. `/last-seq` is the
last `/seq` given out at the save. It is a hint of where the room log ends; the log itself
decides, and when it ends earlier, events were lost and the library logs how many. Participant
ids are strings; the library takes names too and converts them.

Entering loads the instance, or creates it from the manifest when none is stored. A stored
instance of the wrong shape or of a newer `/schema` is refused: the caller gets a working
room for the session, and the stored one is not written over unless the caller asks for
that. The same holds when storage cannot be read. Residents are CharacterInstances
(section 2): the live one is reused, else the stored one is loaded, else one is made: a
stand-in if there is a record that could not be read or used. Each entry reads a stand-in's
record again, and on success the same dictionary becomes the real character. When
`/definition-version` changes, the package's new games and residents are added and nothing
is taken away.

Session: transient, `<< /participant (user-jerome) /room (room-den-1) /since now >>`.
Activity: `/lobby`, `/match` (one active game) or `/conversation`.

RoomEvent: `<< /seq n /room id /at ms /actor participant-id-or-null /type name /visibility
/room|/private /correlation id-or-null /deterministic bool ... >>` appended to storage log
`room:<id>`, the instance's id (`room:room-den-1`). `/seq` is in the record, because storage `read` returns records only.
It always increases, across restarts too; a failed append may leave a gap. One process at a
time writes a room log. GameEvents are wrapped (`/type /game`, `/event`, `/match`). Social
events (speech text, entries) are marked `/deterministic false`; game log entries are the
deterministic record. The application logs a game event when it is applied, and only if an
onlooker may see it (`/events-for`); `/said` with `/text` for each line spoken aloud,
`/private` during a match of a game that hides something; and `/match-started
/match-resumed /match-over /match-abandoned` with `/match` and `/game`; `/match-over` also has
`/returns`. `/at` is the host's `/now`, which starts from 0 again each time the host is started. After a crash the
match goes on from the last save, so events after that save are in the log twice, under new
`/seq`.

A save appends the events still waiting as one record, `<< /type /batch /seq n /events
[RoomEvents] ... >>`, where `/seq` is that of its last event and `/visibility` is `/private`,
whatever the events' own are. A reader opens these records with `rm-events`; `/batch` is
not a type an event may have. Such a record can have 2 MiB, and a `read` whose answer is over
4 MiB fails, so a reader takes few records at a time. An event is stored once, or its loss is logged; the cases in
which that is not possible are in the library's header.

Participant: `<< /id (user-jerome) /kind /human|/character|/bot /name (...) >>`. Seats and
spectator roles belong to the room's `/seating`, not to the participant.
