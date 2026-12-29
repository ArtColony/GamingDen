#!/usr/bin/env bash
# tests/integration.sh: the application end to end, headless, through the real host.
#
#   bash tests/integration.sh            every group, then tests/security/run.sh
#   bash tests/integration.sh match save one or more groups: match save cuts rooms chat lobby games packages security
#   GD_TEST_TMP=DIR                      keep the working files there (default: a temp dir, removed on success)
#
# One PASS / FAIL / KNOWN line per test; exit status 1 when anything failed. KNOWN marks a
# limitation that is measured and reported in docs/qa-report.md; it does not fail the run.
# Every run is deterministic: `gdhost script` advances time only by Tick lines, the
# services are the fake adapters, and each process gets an explicit --seed and its own --data.
# The test hooks of app.ps used here (--set seat0=bot trace=yes extras= rematch= game= room=
# opponent= length= botlevel= botstrategy=) are listed at the top of app.ps.
set -u
. "$(dirname "$0")/lib.sh"
[ -x "$G" ] || { echo "integration: $G not found; run bash scripts/setup.sh"; exit 2; }

groups=("$@"); [ ${#groups[@]} -eq 0 ] && groups=(match save cuts rooms chat lobby games packages security)
want() { local g; for g in "${groups[@]}"; do [ "$g" = "$1" ] && return 0; done; return 1; }
SEED=7
snap() { # DATA PYTHON-EXPRESSION-OVER-d   print a value from the stored snapshot
  python3 - "$1/gamingden.db" "$2" <<'PY'
import sqlite3, json, sys
row = sqlite3.connect(sys.argv[1]).execute("select json from kv where ns='app' and key='snapshot'").fetchone()
d = json.loads(row[0]) if row else None
print(eval(sys.argv[2]))
PY
}
status() { grep -E '^app: status ' "$1" | tail -1 | sed -E 's/^app: status //; s/ t=[0-9]+$//'; }   # the last status line of a run
keep_copy() { rm -rf "$2"; cp -R "$1" "$2"; }   # DIR COPY: a copy left by an earlier try is replaced, not added to
same() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "want: $3 | got: $2 | ${4:-}"; fi; }   # NAME GOT WANT [DETAIL]
says() { # LABEL OUT RETURNS TEXT     the run ended with these returns and this status line
  verdict "$1: \"$4\" (returns $3)" $(clean "$2" && has "$2.out" "^app: match-over id=m-1 returns=$3, " && [ "$(status "$2.out")" = "$4" ] && echo 0 || echo 1) \
    "status: $(status "$2.out") | $(grep -m1 '^app: match-over' "$2.out") | $(why "$2")"
}
ANOTHER="Press Games for another."
vseq() { grep -E '^app: v=' "$1" | sed -E 's/ t=[0-9]+$//'; }   # the action log without tick stamps

# ---------------------------------------------------------------------------------
if want match; then
echo "== match: a complete match and a human-driven game"
ticks 30000 > "$TMP/t30000.jsonl"

D="$TMP/match"; rm -rf "$D"
gd "$TMP/match" script "$TMP/t30000.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --save-at-end
if clean "$TMP/match" && has "$TMP/match.out" '^app: match-start id=m-1 game=backgammon room=den opponent=professor seats=2' \
   && has "$TMP/match.out" '^app: event match-won' && has "$TMP/match.out" '^app: match-over id=m-1 returns='; then
  ok "match: a bot-driven backgammon match runs from the first roll to /match-over ($(count "$TMP/match.out" '^app: v=') actions, $(count "$TMP/match.out" '^app: event game-won') games)"
else bad "match: a bot-driven backgammon match runs from the first roll to /match-over" "$(why "$TMP/match")"; fi

python3 - "$D/gamingden.db" personas/professor/persona.ps personas/sophia/persona.ps <<'PY'; verdict "match: nobody praises doubles that cannot be played, and \"I double\" is said by the one who doubles" $?
import json, re, sqlite3, sys
lines = {}                                              # text -> situation, from the /lines of the two personas
for f in sys.argv[2:]:
    for key, body in re.findall(r'\n    /([a-z-]+) \[\n(.*?)\n    \]', open(f).read().split('/game-lines')[0], re.S):
        for text in re.findall(r'^\s+\((.*)\)$', body, re.M): lines[text] = key
name = lambda x: x['$n'] if isinstance(x, dict) else x
blocked = doubles = offers = 0; roll = cube = None; wrong = []
for (j,) in sqlite3.connect(sys.argv[1]).execute("select json from logs where log like 'room:%' order by seq"):
    e = json.loads(j); kind = name(e['type'])
    if kind == 'game':
        ev = e['event']; t = name(ev['type'])
        if t == 'rolled': roll = ev; blocked += bool(ev.get('blocked')) and ev['dice'][0] == ev['dice'][1]
        if t == 'doubled': cube = ev; doubles += 1
    elif kind == 'said':
        s = lines.get(e['text'], '')
        if s in ('own-good-roll', 'opp-good-roll', 'see-roll') and roll and roll.get('blocked'): wrong.append(e['text'])
        offers += s == 'double-offer'
        if s == 'double-offer' and (not cube or cube['seat'] != 1): wrong.append(e['text'])
print('blocked doubles %d, cube turned %d, "I double" %d, wrong %s' % (blocked, doubles, offers, wrong), file=sys.stderr)
sys.exit(bool(wrong) or not blocked or not offers)
PY
says "match: the status line names the human as the winner" "$TMP/match" 3,2 "You win the match. $ANOTHER"
ticks 6000 > "$TMP/t6000.jsonl"
gd "$TMP/lost" script "$TMP/t6000.jsonl" --seed 4 --set seat0=bot --set trace=yes --set length=1
says "match: the status line names the character who won" "$TMP/lost" 0,1 "Professor Quill wins the match. $ANOTHER"

# every action type of a real match was exercised through the app
miss=""; for a in chance roll move end-turn next-game; do has "$TMP/match.out" " a=$a " || miss="$miss $a"; done
verdict "match: the log shows chance, roll, move, end-turn and next-game actions applied in order" $([ -z "$miss" ] && echo 0 || echo 1) "missing:$miss"
python3 - "$TMP/match.out" <<'PY'; verdict "match: versions advance by exactly one per applied action, with no gap or repeat" $?
import re, sys
v = [int(m.group(1)) for m in re.finditer(r'^app: v=(\d+) ', open(sys.argv[1]).read(), re.M)]
sys.exit(0 if v and v == list(range(1, len(v) + 1)) else 1)
PY

"$G" memory list --data "$D" --owner char-professor-1 > "$TMP/match.mem" 2>&1
if grep -Eq $'^[0-9]+\tchar-professor-1\tgame\t.*user-jerome\t.* at backgammon' "$TMP/match.mem"; then
  ok "match: a match-result memory is stored for char-professor-1 ($(grep -E 'at backgammon' "$TMP/match.mem" | cut -f7))"
else bad "match: a match-result memory is stored for char-professor-1" "$(tail -2 "$TMP/match.mem" | tr '\n' ' ')"; fi
rel="$(snap "$D" "[c['relationships']['user-jerome'] for c in d['characters'] if c['id']=='char-professor-1'][0]")"
verdict "match: the Professor's relationship with the user records the match (matches 1, one win or loss)" \
  $(python3 -c "import sys; r=$rel; sys.exit(0 if r['matches']==1 and r['wins']+r['losses']==1 else 1)"; echo $?) "$rel"
verdict "match: a finished match is not kept as the active match in the snapshot" $([ "$(snap "$D" "d['match']")" = None ] && echo 0 || echo 1)

# the next session: the same individual, greeted as someone known
ticks 400 > "$TMP/t400.jsonl"
gd "$TMP/match2" script "$TMP/t400.jsonl" --seed 8 --data "$D" --set trace=yes
g1="$(grep -m1 -E '^app: say t=[0-9]+ Professor Quill:' "$TMP/match.out" | sed -E 's/^app: say t=[0-9]+ //')"
g2="$(grep -E '^app: say t=[0-9]+ Professor Quill:' "$TMP/match2.out" | awk -F' t=' '{split($2,a," "); if (a[1]+0 > 0) print}' | head -1 | sed -E 's/^app: say t=[0-9]+ //')"
if clean "$TMP/match2" && [ -n "$g2" ] && [ "$g1" != "$g2" ] && has "$TMP/match2.out" '^app: match-start id=m-2 '; then
  ok "match: next session the Professor greets a known player with a different line ($g2)"
else bad "match: next session the Professor greets a known player with a different line" "first: $g1 | second: $g2 | $(why "$TMP/match2")"; fi
verdict "match: next session the status line is about the new match, not the last result" $([ "$(status "$TMP/match2.out")" = "Backgammon in The Den" ] && echo 0 || echo 1) "$(status "$TMP/match2.out")"

gd "$TMP/play" script tests/app/play.jsonl --seed $SEED --set trace=yes
nmove=$(count "$TMP/play.out" ' a=move by=0 '); nopp=$(count "$TMP/play.out" ' a=move by=1 ')
if clean "$TMP/play" && [ "$nmove" -ge 4 ] && [ "$nopp" -ge 2 ] && has "$TMP/play.out" ' a=roll by=0 '; then
  ok "match: a human plays by keyboard (Tab, Return, Space): $nmove own moves, a roll, and $nopp moves by the Professor"
else bad "match: a human plays by keyboard" "own moves $nmove, opponent moves $nopp; $(why "$TMP/play")"; fi

# the pointer: two moves and the end of the turn by keyboard, then, when the turn comes
# back, a click on the board's Roll button (x 736, y 68 in the Den)
{ ticks 150; key Tab; ticks 20; key Return; ticks 20; key Tab; ticks 20; key Return; ticks 20; key Space; ticks 250; click 736 68; ticks 100; } > "$TMP/pointer.jsonl"
gd "$TMP/pointer" script "$TMP/pointer.jsonl" --seed $SEED --set trace=yes
troll=$(grep -m1 -E ' a=roll by=0 ' "$TMP/pointer.out" | sed -E 's/.* t=//')
if clean "$TMP/pointer" && [ -n "$troll" ] && [ "$troll" -ge 480 ] && [ "$troll" -le 484 ]; then ok "match: a pointer click on the board's Roll button submits the human's roll (applied at tick $troll, the click at 480)"
else bad "match: a pointer click on the board's Roll button submits the human's roll" "roll by seat 0 at tick ${troll:-never}; $(why "$TMP/pointer")"; fi
fi

# ---------------------------------------------------------------------------------
if want save; then
echo "== save: save half way, restart, restore"
SAVE_AT=2960      # with seed 7 this falls between two checker moves of one turn (asserted below)
ticks $SAVE_AT > "$TMP/s-a.jsonl"; ticks 30000 > "$TMP/t30000.jsonl"
BOT="--set seat0=bot --set trace=yes"
D="$TMP/save"; rm -rf "$D" "$TMP/save-u"
gd "$TMP/sA" script "$TMP/s-a.jsonl" --seed $SEED --data "$D" $BOT --save-at-end;  rcA=$rc
keep_copy "$D" "$TMP/save-copy"
gd "$TMP/sB" script "$TMP/t30000.jsonl" --seed $SEED --data "$D" $BOT --save-at-end; rcB=$rc
gd "$TMP/sU" script "$TMP/t30000.jsonl" --seed $SEED --data "$TMP/save-u" $BOT;      rcU=$rc
verdict "save: three processes (first half, restart, uninterrupted reference) exit without error" \
  $([ $rcA -eq 0 ] && [ $rcB -eq 0 ] && [ $rcU -eq 0 ] && hasnt "$TMP/sA.err" "$ERRSIGNS" && hasnt "$TMP/sB.err" "$ERRSIGNS" && echo 0 || echo 1)

lastA="$(grep -E '^app: v=' "$TMP/sA.out" | tail -1)"; firstB="$(grep -E '^app: v=' "$TMP/sB.out" | head -1)"
byA="$(echo "$lastA" | sed -E 's/.* a=([a-z-]+) by=([0-9a-z]+) .*/\1 \2/')"; byB="$(echo "$firstB" | sed -E 's/.* a=([a-z-]+) by=([0-9a-z]+) .*/\1 \2/')"
verdict "save: the save falls in the middle of a turn (a move before it, the same seat's next move after it)" \
  $([ "${byA%% *}" = move ] && [ "$byA" = "$byB" ] && echo 0 || echo 1) "before: $lastA | after: $firstB"

dS="$(grep -E '^app: save v=' "$TMP/sA.out" | sed -E 's/^app: save //; s/ tick=[0-9]+$//')"
dR="$(grep -E '^app: restore v=' "$TMP/sB.out" | sed -E 's/^app: restore //; s/ room=.*$//')"
if [ -n "$dS" ] && [ "$dS" = "$dR" ]; then ok "save: the restored match equals the saved one: version, state, PRNG, log length, seats ($dS)"
else bad "save: the restored match equals the saved one" "saved: $dS | restored: $dR"; fi

# the stored snapshot's match state, compared structurally with what the next process saved
# before it applied anything further is not observable; instead the digest covers the whole
# state dict, and the continuation below must reproduce the uninterrupted run action for action.
{ vseq "$TMP/sA.out"; vseq "$TMP/sB.out"; } > "$TMP/s-restart.seq"; vseq "$TMP/sU.out" > "$TMP/s-reference.seq"
if cmp -s "$TMP/s-restart.seq" "$TMP/s-reference.seq"; then
  ok "save: after the restart the match continues exactly as the uninterrupted run: $(wc -l < "$TMP/s-reference.seq" | tr -d ' ') actions, identical state digest after each"
else bad "save: after the restart the match continues exactly as the uninterrupted run" "$(diff "$TMP/s-restart.seq" "$TMP/s-reference.seq" | head -3 | tr '\n' ' ')"; fi
oB="$(grep -E '^app: match-over' "$TMP/sB.out" | sed -E 's/ tick=[0-9]+$//')"; oU="$(grep -E '^app: match-over' "$TMP/sU.out" | sed -E 's/ tick=[0-9]+$//')"
verdict "save: both runs end the match with the same result and final state digest" $([ -n "$oU" ] && [ "$oB" = "$oU" ] && echo 0 || echo 1) "restart: $oB | reference: $oU"

verdict "save: the status line says resumed after the restart, and names the same winner at the end" \
  $(has "$TMP/sB.out" '^app: status Backgammon in The Den \(resumed\) t=0$' && [ -n "$(status "$TMP/sU.out")" ] && [ "$(status "$TMP/sB.out")" = "$(status "$TMP/sU.out")" ] && [ "$(status "$TMP/sU.out")" = "You win the match. $ANOTHER" ] && echo 0 || echo 1) "restart: $(status "$TMP/sB.out") | reference: $(status "$TMP/sU.out")"
# saved when the last action is applied and its animation still runs: the result is not yet announced
tL=$(grep -E '^app: v=' "$TMP/sU.out" | tail -1 | sed -E 's/.* t=//'); ticks $((tL + 2)) > "$TMP/s-last.jsonl"; ticks 600 > "$TMP/t600.jsonl"; rm -rf "$TMP/save-last"
gd "$TMP/sL1" script "$TMP/s-last.jsonl" --seed $SEED --data "$TMP/save-last" $BOT --save-at-end
gd "$TMP/sL2" script "$TMP/t600.jsonl" --seed 99 --data "$TMP/save-last" $BOT
verdict "save: saved after the last action, before the result is shown: the restarted run announces it" \
  $(clean "$TMP/sL2" && hasnt "$TMP/sL1.out" '^app: match-over' && has "$TMP/sL2.out" '^app: match-over id=m-1 returns=3,2, ' && [ "$(status "$TMP/sL2.out")" = "You win the match. $ANOTHER" ] && echo 0 || echo 1) "$(status "$TMP/sL2.out") $(why "$TMP/sL2")"

tB=$(grep -E '^app: match-over' "$TMP/sB.out" | sed -E 's/.* tick=//'); tU=$(grep -E '^app: match-over' "$TMP/sU.out" | sed -E 's/.* tick=//')
if [ $((SAVE_AT + tB)) -eq "$tU" ]; then ok "save: the restarted run is also tick for tick in step with the reference"
else bad "save: the restarted run is tick for tick in step with the reference" "match over at tick $((SAVE_AT + tB)) (restart) against $tU (reference)"; fi

idA="$(snap "$TMP/save-copy" "sorted((c['id'], c['persona']['\$n'], c['name'], c['memory-ns']) for c in d['characters'])")"
idB="$(snap "$D" "sorted((c['id'], c['persona']['\$n'], c['name'], c['memory-ns']) for c in d['characters'])")"
castB="$(grep -E '^app: restore ' "$TMP/sB.out" | sed -E 's/.* cast=([^ ]*) .*/\1/')"
verdict "save: character identity survives: the same instance ids, personas and memory namespaces, seated again" \
  $([ -n "$idA" ] && [ "$idA" = "$idB" ] && [ "$castB" = "char-professor-1,char-sophia-1," ] && echo 0 || echo 1) "before: $idA | after: $idB | cast: $castB"
relA="$(snap "$TMP/save-copy" "[c['relationships']['user-jerome']['familiarity'] for c in d['characters'] if c['id']=='char-professor-1'][0]")"
relB="$(snap "$D" "[c['relationships']['user-jerome']['familiarity'] for c in d['characters'] if c['id']=='char-professor-1'][0]")"
verdict "save: the relationship carries over and keeps growing (familiarity $relA at the save, $relB after)" \
  $(python3 -c "import sys; sys.exit(0 if 0 < $relA <= $relB else 1)"; echo $?)

nT="$(snap "$TMP/save-copy" "len(d['transcript'])")"; nR="$(grep -E '^app: restore ' "$TMP/sB.out" | sed -E 's/.* transcript=//')"
snap "$TMP/save-copy" "'\n'.join(t['name'] + ': ' + t['text'] for t in d['transcript'])" > "$TMP/s-transcript.saved"
grep -E '^app: say t=0 ' "$TMP/sB.out" | sed -E 's/^app: say t=0 //' | head -n "$nT" > "$TMP/s-transcript.restored"
verdict "save: the conversation transcript survives ($nT turns, same speakers and text, shown again)" \
  $([ "$nT" -gt 0 ] && [ "$nT" = "$nR" ] && cmp -s "$TMP/s-transcript.saved" "$TMP/s-transcript.restored" && echo 0 || echo 1) "saved $nT, restored $nR"

ticks 200 > "$TMP/t200.jsonl"
gd "$TMP/sF" script "$TMP/t200.jsonl" --seed $SEED --data "$TMP/save-copy" $BOT --fresh
verdict "save: --fresh ignores the stored snapshot (a new match m-1 from the first roll, no restore)" \
  $(clean "$TMP/sF" && hasnt "$TMP/sF.out" '^app: restore' && has "$TMP/sF.out" '^app: match-start id=m-1 .* tick=0' && has "$TMP/sF.out" '^app: v=1 ' && echo 0 || echo 1) "$(why "$TMP/sF")"

# a second restart of the same snapshot gives the same continuation (restore is repeatable)
ticks 1500 > "$TMP/t1500.jsonl"; keep_copy "$TMP/save-copy" "$TMP/save-c2"
gd "$TMP/sC1" script "$TMP/t1500.jsonl" --seed $SEED --data "$TMP/save-copy" $BOT
gd "$TMP/sC2" script "$TMP/t1500.jsonl" --seed $SEED --data "$TMP/save-c2" $BOT
verdict "save: two restarts from one snapshot behave identically, tick for tick" \
  $(grep -E '^app: v=' "$TMP/sC1.out" > "$TMP/c1" ; grep -E '^app: v=' "$TMP/sC2.out" > "$TMP/c2"; [ -s "$TMP/c1" ] && cmp -s "$TMP/c1" "$TMP/c2" && echo 0 || echo 1)

# strategies that use their own random numbers (levels 1 and 2) take them up where they were
NB="--set seat0=bot --set botlevel=2 --set trace=yes"; ticks 9000 > "$TMP/t9000.jsonl"; ticks $((9000 + SAVE_AT)) > "$TMP/s-long.jsonl"
rm -rf "$TMP/save-n" "$TMP/save-nu"
gd "$TMP/nA" script "$TMP/s-a.jsonl" --seed $SEED --data "$TMP/save-n" $NB --save-at-end
gd "$TMP/nB" script "$TMP/t9000.jsonl" --seed $SEED --data "$TMP/save-n" $NB
gd "$TMP/nU" script "$TMP/s-long.jsonl" --seed $SEED --data "$TMP/save-nu" $NB
dS="$(grep -E '^app: save v=' "$TMP/nA.out" | sed -E 's/^app: save //; s/ tick=[0-9]+$//')"
dR="$(grep -E '^app: restore v=' "$TMP/nB.out" | sed -E 's/^app: restore //; s/ room=.*$//')"
verdict "save: with a noisy (level 2) strategy the restored state is still exactly the saved one" $([ -n "$dS" ] && [ "$dS" = "$dR" ] && echo 0 || echo 1) "saved: $dS | restored: $dR"
{ vseq "$TMP/nA.out"; vseq "$TMP/nB.out"; } > "$TMP/n-restart.seq"; vseq "$TMP/nU.out" | head -n "$(wc -l < "$TMP/n-restart.seq")" > "$TMP/n-reference.seq"
if cmp -s "$TMP/n-restart.seq" "$TMP/n-reference.seq"; then ok "save: with a noisy (level 2) strategy the continuation equals the uninterrupted run"
else bad "save: with a noisy (level 2) strategy the continuation equals the uninterrupted run" "it diverges at $(diff "$TMP/n-restart.seq" "$TMP/n-reference.seq" | sed -n 2p | sed -E 's/^< app: //')"; fi

# Every strategy at every level it registers, in every game: saved half way, restarted by a
# process with another --seed (as a real restart has), played to the end. The restarted run
# must apply the same actions at the same ticks, end with the same result, and give the
# director the same events, each exactly once.
shifted() { # OUT TICKS     the action and director lines of a run, their ticks moved on by TICKS
  python3 - "$1" "$2" <<'PY'
import re, sys
for l in open(sys.argv[1]):
    if re.match(r'app: (v=|director v=|match-over )', l):
        print(re.sub(r' (t|tick)=(\d+)$', lambda m: ' %s=%d' % (m[1], int(m[2]) + int(sys.argv[2])), l.rstrip()))
PY
}
save_point() { # OUT turn|waiting      a tick count past half way: inside seat 0's turn, or with events waiting
  python3 - "$1" "$2" <<'PY'
import re, sys
t = open(sys.argv[1]).read()
acts = [(int(v), a, by, int(k)) for v, a, by, k in re.findall(r'^app: v=(\d+) h=\d+ a=(\S+) by=(\S+) t=(\d+)$', t, re.M)]
at = {v: k for v, _, _, k in acts}; half = len(acts) // 2; pick = None
if sys.argv[2] == 'turn':
    pick = next((a[3] + 1 for a, b in zip(acts[half:], acts[half + 1:]) if a[1] == b[1] == 'move' and a[2] == b[2] == '0'), acts[half][3] + 1)
else:  # an event delivered well after its action was applied: it was waiting in between
    pick = next((at[int(v)] + 2 for v, k in re.findall(r'^app: director v=(\d+) .* t=(\d+)$', t, re.M) if int(v) > half and int(k) > at[int(v)] + 3), '')
print(pick)
PY
}
was_cut() { local f; for f in "$@"; do has "$f.err" 'the time budget' && return 0; done; return 1; }
# The host cuts a dispatch after 2 s of wall time, so on a heavily loaded machine a deep
# checkers search can be cut, in any of the three runs. Such a run says nothing about the
# restore: it is never accepted, the comparison is made again, three times at most.
continues() { # LABEL GAME STRATEGY LEVEL turn|waiting
  local try; for try in 1 2 3; do
    continues_once "$@" && return
    [ $try -lt 3 ] && echo "      (a run was cut by the host's time budget, not by a restore: comparing again)"
  done
}
continues_once() { # as above; status 1 when the host cut a run and it should be repeated
  local label="$1" o="$TMP/c-$2-$3-$4-$5" at; local a=(--set seat0=bot --set trace=yes --set "botstrategy=$3" --set "botlevel=$4")
  gd "$o-U" script "$TMP/t12000.jsonl" --seed $SEED "${a[@]}" --set "game=$2" --set length=1
  at="$(save_point "$o-U.out" "$5")"
  was_cut "$o-U" && [ "$try" -lt 3 ] && return 1
  if ! clean "$o-U" || hasnt "$o-U.out" '^app: match-over' || [ -z "$at" ]; then bad "$label" "no reference run to compare with (save point: ${at:-none}) $(why "$o-U")"; return 0; fi
  ticks "$at" > "$o.jsonl"; rm -rf "$o-d"
  gd "$o-A" script "$o.jsonl" --seed $SEED --data "$o-d" "${a[@]}" --set "game=$2" --set length=1 --save-at-end
  keep_copy "$o-d" "$o-saved"
  gd "$o-B" script "$TMP/t12000.jsonl" --seed 99 --data "$o-d" "${a[@]}"
  was_cut "$o-A" "$o-B" && [ "$try" -lt 3 ] && return 1
  shifted "$o-U.out" 0 > "$o.ref"; { shifted "$o-A.out" 0; shifted "$o-B.out" "$at"; } > "$o.got"
  if clean "$o-A" && clean "$o-B" && cmp -s "$o.got" "$o.ref"; then
    ok "$label: saved at tick $at, then the same $(count "$o.ref" '^app: v=') actions, $(count "$o.ref" '^app: director') director events and result ($(grep '^app: match-over' "$o.ref" | sed -E 's/.*(returns=[^ ]*),.*/\1/')), tick for tick"
  else bad "$label" "saved at tick $at; $(diff "$o.got" "$o.ref" | head -3 | tr '\n' ' ') first half: $(why "$o-A") second: $(why "$o-B")"; fi
  return 0
}
ticks 12000 > "$TMP/t12000.jsonl"
matrix="backgammon:random:1 backgammon:racer:1 backgammon:racer:2 backgammon:racer:3 backgammon:positional:1 backgammon:positional:2 backgammon:positional:3
checkers:random:1 checkers:minimax:1 checkers:minimax:2 checkers:minimax:3 dominoes:random:1 dominoes:greedy:1 dominoes:partner:1"
for c in $matrix; do IFS=: read -r g s l <<< "$c"; continues "save: $g, strategy $s level $l, continues identically" "$g" "$s" "$l" turn; done
# a strategy or a level that a package adds later must be added to the matrix above
cat > "$TMP/levels.ps" <<PS
(sdk/base.ps) run (lib/oop.ps) run (lib/canvas.ps) run (lib/events.ps) run (lib/timeline.ps) run (sdk/kernel.ps) run (sdk/pkboardgame.ps) run
[ (backgammon) (checkers) (dominoes) ] { /g exch def
  (games/) g gd-concat (/) gd-concat (game.ps) gd-load-package /Strategies get { dup /levels get { /l exch def (LEVEL ) print g print (:) print dup /id get gd-str print (:) print l gd-str = } forall pop } forall } forall
PS
"$PSCAT" --read-root "$ROOT" --read-root "$TMP" --headless "$TMP/levels.ps" 2>&1 | sed -n 's/^LEVEL //p' | sort > "$TMP/levels.have"
printf '%s\n' $matrix | sort > "$TMP/levels.tested"
verdict "save: the list above names every strategy and level the packages register" $([ -s "$TMP/levels.have" ] && cmp -s "$TMP/levels.have" "$TMP/levels.tested" && echo 0 || echo 1) "$(diff "$TMP/levels.have" "$TMP/levels.tested" | tr '\n' ' ')"

# events applied but still waiting for their animation when the session is saved
for c in backgammon:positional:3 checkers:minimax:1 dominoes:partner:1; do IFS=: read -r g s l <<< "$c"
  continues "save: $g saved with events waiting: each reaches the director exactly once" "$g" "$s" "$l" waiting
  o="$TMP/c-$g-$s-$l-waiting"
  [ -d "$o-saved" ] || continue
  nq="$(snap "$o-saved" "(len(d['table']['queue']), d['table']['current'] is not None)")"
  verdict "save: $g: that save did hold a running animation and waiting events (waiting, running: $nq)" $(echo "$nq" | grep -Eq '^\([1-9][0-9]*, True\)$' && echo 0 || echo 1)
done
# saved again before the first event of the new process (nothing restored yet), and again one tick on
o="$TMP/c-backgammon-positional-3-waiting"; b=(--set seat0=bot --set trace=yes --set botstrategy=positional --set botlevel=3)
if [ -d "$o-saved" ]; then
  at="$(wc -l < "$o.jsonl" | tr -d ' ')"; keep_copy "$o-saved" "$TMP/chain"; : > "$TMP/t0.jsonl"; ticks 1 > "$TMP/t1.jsonl"
  gd "$TMP/ch0" script "$TMP/t0.jsonl" --seed 98 --data "$TMP/chain" "${b[@]}" --save-at-end
  gd "$TMP/ch1" script "$TMP/t1.jsonl" --seed 97 --data "$TMP/chain" "${b[@]}" --save-at-end
  gd "$TMP/ch2" script "$TMP/t12000.jsonl" --seed 96 --data "$TMP/chain" "${b[@]}"
  { shifted "$o-A.out" 0; shifted "$TMP/ch0.out" "$at"; shifted "$TMP/ch1.out" "$at"; shifted "$TMP/ch2.out" $((at + 1)); } > "$TMP/chain.got"
  verdict "save: three restarts in a row (after 0 ticks, after 1) lose and repeat nothing" $(clean "$TMP/ch2" && cmp -s "$TMP/chain.got" "$o.ref" && echo 0 || echo 1) "$(diff "$TMP/chain.got" "$o.ref" | head -3 | tr '\n' ' ') $(why "$TMP/ch2")"
fi

# a piece dragged by hand settles sooner than one that is moved: checkers, 11 to 15, saved
# while it settles
drag() { ticks 60; printf '{"Name":"Down","X":227,"Y":237,"Button":0}\n'; ticks 2; printf '{"Name":"Move","X":260,"Y":270}\n'; ticks 2
  printf '{"Name":"Move","X":283,"Y":293}\n'; ticks 2; printf '{"Name":"Up","X":283,"Y":293,"Button":0}\n'; ticks 3; }
drag > "$TMP/drag-a.jsonl"; ticks 120 > "$TMP/t120.jsonl"; cat "$TMP/drag-a.jsonl" "$TMP/t120.jsonl" > "$TMP/drag-u.jsonl"
rm -rf "$TMP/drag-d"
gd "$TMP/dragU" script "$TMP/drag-u.jsonl" --seed $SEED --set trace=yes --set game=checkers
gd "$TMP/dragA" script "$TMP/drag-a.jsonl" --seed $SEED --data "$TMP/drag-d" --set trace=yes --set game=checkers --save-at-end
nq="$(snap "$TMP/drag-d" "(len(d['table']['queue']), d['table']['left'])")"
gd "$TMP/dragB" script "$TMP/t120.jsonl" --seed 99 --data "$TMP/drag-d" --set trace=yes
shifted "$TMP/dragU.out" 0 > "$TMP/drag.ref"; { shifted "$TMP/dragA.out" 0; shifted "$TMP/dragB.out" 69; } > "$TMP/drag.got"
verdict "save: a move dragged by hand, saved while the piece settles, goes on tick for tick (waiting, ticks left: $nq)" \
  $(clean "$TMP/dragB" && echo "$nq" | grep -Eq '^\(1, [1-3]\)$' && has "$TMP/drag.ref" ' a=move by=0 ' && has "$TMP/drag.ref" ' a=move by=1 ' && cmp -s "$TMP/drag.got" "$TMP/drag.ref" && echo 0 || echo 1) "$(diff "$TMP/drag.got" "$TMP/drag.ref" | head -4 | tr '\n' ' ') $(why "$TMP/dragB")"

# a comparison made again must look at its own save, not at the one before it
rm -rf "$TMP/kc"; mkdir -p "$TMP/kc/d"; echo first > "$TMP/kc/d/db"; keep_copy "$TMP/kc/d" "$TMP/kc/saved"; echo second > "$TMP/kc/d/db"; keep_copy "$TMP/kc/d" "$TMP/kc/saved"
verdict "save: (this script) a second try replaces the copy of the first" $([ "$(cat "$TMP/kc/saved/db")" = second ] && [ "$(ls "$TMP/kc/saved")" = db ] && echo 0 || echo 1) "$(ls "$TMP/kc/saved" | tr '\n' ' ')"

# strategies no package has, in a copy of checkers: tests/app/test-strategies.ps
teststrat() { # DATA-DIR ID     a fresh data directory with that copy in it; every seat, and the coach, plays by strategy ID
  local d="$1/packages/games/teststrat"; rm -rf "$1"; mkdir -p "$1/packages/games"; cp -R games/checkers "$d"; rm -rf "$d/tests"
  sed -i.bak -E 's/^id = "checkers"/id = "teststrat"/' "$d/manifest.toml"; rm -f "$d/manifest.toml.bak"
  { cat tests/app/test-strategies.ps; echo "/Strategies [ Strategies { dup /id get /$2 ne { pop } if } forall ] def"; } >> "$d/game.ps"
}
F="--set seat0=bot --set trace=yes --set game=teststrat --set length=1"; ticks 4000 > "$TMP/t4000.jsonl"
teststrat "$TMP/fa-u" factory; teststrat "$TMP/fa-d" factory
gd "$TMP/faU" script "$TMP/t4000.jsonl" --seed $SEED --data "$TMP/fa-u" $F
at="$(save_point "$TMP/faU.out" turn)"; ticks "${at:-1}" > "$TMP/fa.jsonl"
gd "$TMP/faA" script "$TMP/fa.jsonl" --seed $SEED --data "$TMP/fa-d" $F --save-at-end
gd "$TMP/faB" script "$TMP/t4000.jsonl" --seed 99 --data "$TMP/fa-d" $F
n=$(count "$TMP/faU.out" '^app: v='); shifted "$TMP/faU.out" 0 | awk '/^app: v=/' > "$TMP/fa.ref"
{ shifted "$TMP/faA.out" 0; shifted "$TMP/faB.out" "${at:-1}"; } | awk '/^app: v=/' | head -n "$n" > "$TMP/fa.got"
verdict "save: a strategy that goes by the seed it was made with plays on alike after a restart with another --seed ($n actions, saved at tick $at)" \
  $(clean "$TMP/faU" && clean "$TMP/faA" && clean "$TMP/faB" && [ "$n" -gt 20 ] && has "$TMP/faU.out" ' a=move by=1 ' && has "$TMP/faB.out" '^app: restore v=' && cmp -s "$TMP/fa.got" "$TMP/fa.ref" && echo 0 || echo 1) "$(diff "$TMP/fa.got" "$TMP/fa.ref" | head -3 | tr '\n' ' ') $(why "$TMP/faB")"

# a strategy that raises: its seat plays the first legal action, and nothing else is disturbed
quiet() { grep -v 'a strategy failed' "$1.out" > "$1-q.out"; cp "$1.err" "$1-q.err"; clean "$1-q"; }   # OUT: `clean`, but for the line expected here
teststrat "$TMP/ra-d" raiser; gd "$TMP/ra" script "$TMP/t4000.jsonl" --seed $SEED --data "$TMP/ra-d" $F --set botlevel=1
nf=$(count "$TMP/ra.out" '^app: a strategy failed'); n0=$(count "$TMP/ra.out" ' a=move by=0 '); n1=$(count "$TMP/ra.out" ' a=move by=1 ')
verdict "save: strategies that raise (seat 0's with nothing left open, seat 1's with an array and dictionaries open) cost their seats the choice, not the match ($nf raised, $n0 and $n1 moves)" \
  $(quiet "$TMP/ra" && [ "$n0" -gt 5 ] && [ "$n1" -gt 5 ] && [ "$nf" -eq $((n0 + n1)) ] && has "$TMP/ra.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(why "$TMP/ra-q")"
# the coach asks the last registered strategy for a hint while it builds what a character may
# know; when that failed, "game-context failed" was logged and the character knew nothing
{ ticks 60; click 1000 30; typed "Professor any hint for me"; key Return; ticks 200; } > "$TMP/hint.jsonl"
teststrat "$TMP/ra-d" raiser; gd "$TMP/hint" script "$TMP/hint.jsonl" --seed $SEED --data "$TMP/ra-d" --set trace=yes --set game=teststrat
verdict "save: a strategy that raises when it is asked for a hint does not cost the character its view of the game" \
  $(quiet "$TMP/hint" && tail -n +"$(grep -n ' Jerome: ' "$TMP/hint.out" | head -1 | cut -d: -f1)" "$TMP/hint.out" | grep -Eq '^app: say t=[0-9]+ Professor Quill: ' && echo 0 || echo 1) "$(grep '^app: say' "$TMP/hint.out" | tail -1) $(why "$TMP/hint-q")"

# other snapshots: one the application wrote before it saved the table (commit f7b8503,
# checkers, seed 7, 1714 ticks), and tables that are damaged or belong to another match
stored() { # NAME JSON-FILE PYTHON-OVER-d     a data directory holding that snapshot, edited; then 6000 ticks
  rm -rf "$TMP/o-$1"; gd "$TMP/o-$1-0" script "$TMP/t1.jsonl" --seed $SEED --data "$TMP/o-$1" --save-at-end
  python3 - "$TMP/o-$1/gamingden.db" "$2" "$3" <<'PY'
import sqlite3, json, sys
d = json.load(open(sys.argv[2])); exec(sys.argv[3])
c = sqlite3.connect(sys.argv[1]); c.execute("update kv set json=? where ns='app' and key='snapshot'", (json.dumps(d),)); c.commit()
PY
  gd "$TMP/o-$1" script "$TMP/t6000.jsonl" --seed $SEED --data "$TMP/o-$1" --set seat0=bot --set trace=yes
}
ticks 1 > "$TMP/t1.jsonl"; ticks 6000 > "$TMP/t6000.jsonl"
stored old tests/app/snapshot-without-table.json ""
verdict "save: a snapshot from before the table was saved still loads: the match goes on from action 62 to its end"   $(clean "$TMP/o-old" && has "$TMP/o-old.out" '^app: restore v=62 state=8167853 rng=7915 log=62 ' && has "$TMP/o-old.out" '^app: restore: no table' && has "$TMP/o-old.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(grep restore "$TMP/o-old.out" | tr '\n' ' ') $(why "$TMP/o-old")"
W="$TMP/c-backgammon-positional-3-waiting-saved"
if [ -d "$W" ]; then
  snap "$W" "json.dumps(d)" > "$TMP/waiting.json"
  refused() { # NAME PYTHON
    stored "$1" "$TMP/waiting.json" "$2"
    verdict "save: a table that $3 is dropped and the match is restored without it"       $(clean "$TMP/o-$1" && has "$TMP/o-$1.out" '^app: restore: table-ignored' && has "$TMP/o-$1.out" '^app: restore v=' && has "$TMP/o-$1.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(grep restore "$TMP/o-$1.out" | tr '\n' ' ') $(why "$TMP/o-$1")"
  }
  refused version "d['table']['version'] += 1" "belongs to another point of the match"
  refused queue "d['table']['queue'] = [{'event': {'type': '(sec) = quit'}, 'obs': 3}]" "holds a queue of the wrong shape"
  refused board "d['table']['current']['event'] = {'type': {'\$n': 'moved'}}" "makes the board raise"
  # an entry that passes the check of its shape but cannot be shown: found out only when its
  # turn comes. The dispatch it raised in is lost (so
  # gdhost exits with 1); the match is not, however many such entries there are.
  stored entries "$TMP/waiting.json" "d['table']['queue'] = [dict(d['table']['current'], event={'type': {'\$n': 'moved'}})] * 4"
  verdict "save: waiting entries that make the board raise later are dropped, and the restored match is played to the end" \
    $(has "$TMP/o-entries.out" '^app: restore: table-ignored' && hasnt "$TMP/o-entries.out" 'match-abandoned' && [ "$(count "$TMP/o-entries.err" 'gd-dispatch failed')" -eq 1 ] && has "$TMP/o-entries.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(why "$TMP/o-entries")"
  refused seed "d['table']['seed'] = 2**63 - 1" "has a seed no strategy can be made with"
  refused kind "d['table'] = [1, 2]" "is not a dictionary"
  stored state "$TMP/waiting.json" "d['table']['strategies'][0]['state'] = {'rs': 'quit', 'plan': {'\$n': 'quit'}}"
  verdict "save: a strategy that cannot use its saved state starts afresh, and the match is played to the end"     $(clean "$TMP/o-state" && has "$TMP/o-state.out" '^app: restore: strategy state not taken, seat=0' && has "$TMP/o-state.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(grep restore "$TMP/o-state.out" | tr '\n' ' ') $(why "$TMP/o-state")"
fi
fi

# ---------------------------------------------------------------------------------
# tests/run-all.sh, and so CI, gets this group as a part of `save`
if want cuts || want save; then
echo "== cuts: the host cuts a dispatch inside a tick of one of the two clocks (#96)"
# A scratch copy of the application with tests/app/cuts.ps added plants code that never
# returns; nothing in app.ps itself can be asked to do that. GD_CUTS_APP=FILE takes another
# app.ps, to see these tests fail on an older one.
CUTS="$TMP/cuts-app"; rm -rf "$CUTS"; mkdir -p "$CUTS"
cp -R manifest.toml lib sdk games rooms personas policies cast "$CUTS/"
sed 's|^    /advance stage send$|    cut-probe /advance stage send|' "${GD_CUTS_APP:-app.ps}" > "$CUTS/app.ps"
cat tests/app/cuts.ps >> "$CUTS/app.ps"
verdict "cuts: the scratch copy calls the probe" $([ "$(count "$CUTS/app.ps" '^    cut-probe /advance stage send$')" -eq 1 ] && echo 0 || echo 1)
# The planted loop is always cut in the operator loop. A cut anywhere else is the 2 s limit
# on a busy machine (#94), not what is tested: the run is made again, at most four times.
cutrun() { # OUT CASE SCRIPT [ARGS...]
  local o="$1" c="$2" s="$3" try; shift 3
  for try in 1 2 3 4 5; do
    [ -n "${CUTDATA:-}" ] && rm -rf "$CUTDATA"
    "$G" script "$s" --seed 4 --set seat0=bot --set trace=yes --set length=1 --set cut=$c "$@" --root "$CUTS" > "$o.out" 2> "$o.err"; rc=$?
    grep 'limitexceeded' "$o.err" | grep -qv 'in `loop`' || break
    echo "      (run $try of $c met the time limit elsewhere: the machine is busy)"
  done
}
cuts() { count "$1.err" 'gd-dispatch failed: limitexceeded .*in `loop`'; }
probe() { grep -m1 '^app: cuts: ' "$1.out" | sed -E "s/.* $2=([0-9,]*).*/\1/"; }
cutwhy() { echo "cuts $(cuts "$1"), refused ticks $(count "$1.err" 'callback of the same timeline'); $(grep -E '^app: (cuts|unfinished|clock-|match-(ab|over)|restore)' "$1.out" | head -5 | tr '\n' '|')"; }
sameplay() { cmp -s <(vseq "$1.out") <(vseq "$2.out" | head -n "$(count "$1.out" '^app: v=')") && [ "$(count "$1.out" '^app: v=')" -ge "$3" ]; }   # OUT REFERENCE AT-LEAST
one_cut() { [ "$(cuts "$1")" -eq 1 ] && has "$1.out" "^app: clock-freed $2\$" && hasnt "$1.out" 'match-abandoned' && hasnt "$1.err" 'callback of the same timeline'; }
ended() { grep -m1 '^app: match-over' "$1.out" | sed -E 's/ tick=.*//'; }
ticks 6000 > "$TMP/t6000.jsonl"; ticks 1300 > "$TMP/t1300.jsonl"
cutrun "$TMP/c-ref" none "$TMP/t6000.jsonl"
verdict "cuts: the reference, without a cut, plays a match to its end" $(clean "$TMP/c-ref" && [ -n "$(ended "$TMP/c-ref")" ] && echo 0 || echo 1) "$(why "$TMP/c-ref")"

for clock in actors board; do
  o="$TMP/c-$clock"; cutrun "$o" $clock-once "$TMP/t6000.jsonl"
  verdict "cuts: one cut in a call on the clock of the $clock: the match goes on to the same end, action for action" \
    $(one_cut "$o" $clock && sameplay "$o" "$TMP/c-ref" 20 && [ -n "$(ended "$o")" ] && [ "$(ended "$o")" = "$(ended "$TMP/c-ref")" ] && echo 0 || echo 1) "$(cutwhy "$o")"
  verdict "cuts: ... what else was on both clocks runs to its end, the board still animates and the characters still speak ($(grep -m1 -oE 'tweens=.*' "$o.out"))" \
    $([ "$(probe "$o" tweens)" = 100,100, ] && [ "0$(probe "$o" moving)" -gt 100 ] && [ "0$(probe "$o" talking)" -gt 0 ] && echo 0 || echo 1) "$(cutwhy "$o")"
done

o="$TMP/c-beat"; cutrun "$o" actors-beat "$TMP/t1300.jsonl"
verdict "cuts: a repeating call that is cut once keeps its beat ($(probe "$o" beats) beats in the 600 ticks)" \
  $(one_cut "$o" actors && sameplay "$o" "$TMP/c-ref" 20 && [ "0$(probe "$o" beats)" -ge 11 ] && [ "0$(probe "$o" beats)" -le 12 ] && echo 0 || echo 1) "$(cutwhy "$o")"
o="$TMP/c-tween"; cutrun "$o" board-tween "$TMP/t1300.jsonl"
verdict "cuts: a tween whose first step is cut goes on from the next tick ($(probe "$o" beats) of the 49 steps left)" \
  $(one_cut "$o" board && sameplay "$o" "$TMP/c-ref" 20 && [ "0$(probe "$o" beats)" -eq 49 ] && echo 0 || echo 1) "$(cutwhy "$o")"
o="$TMP/c-own"; cutrun "$o" board-own "$TMP/t1300.jsonl"
verdict "cuts: a cut at the end of the board's own animation: the match goes on and no moving piece is left over the board" \
  $(one_cut "$o" board && sameplay "$o" "$TMP/c-ref" 20 && [ "$(probe "$o" left-over)" = 0 ] && echo 0 || echo 1) "$(cutwhy "$o")"

# the match of the issue: another game, with another board and four seats. The run without a
# cut is the last: `clean` reads its exit status, and a run with a cut has status 1
for c in actors-once board-own none; do cutrun "$TMP/c-dom-$c" $c "$TMP/t1300.jsonl" --set game=dominoes; done
verdict "cuts: dominoes with one cut on either clock goes on, action for action ($(count "$TMP/c-dom-none.out" '^app: v=') actions)" \
  $(clean "$TMP/c-dom-none" && one_cut "$TMP/c-dom-actors-once" actors && one_cut "$TMP/c-dom-board-own" board && sameplay "$TMP/c-dom-actors-once" "$TMP/c-dom-none" 20 && sameplay "$TMP/c-dom-board-own" "$TMP/c-dom-none" 20 && echo 0 || echo 1) "$(cutwhy "$TMP/c-dom-actors-once") $(cutwhy "$TMP/c-dom-board-own") $(why "$TMP/c-dom-none")"

# saved after the repair, and saved with the cut still unrepaired: the real application goes on
for n in 301 900; do
  o="$TMP/c-save$n"; ticks $n > "$TMP/c-t$n.jsonl"; CUTDATA="$TMP/cuts-data"
  cutrun "$o" board-once "$TMP/c-t$n.jsonl" --data "$CUTDATA" --save-at-end
  CUTDATA="" ; keep_copy "$TMP/cuts-data" "$TMP/cuts-data$n"
  for try in 1 2 3 4 5; do
    keep_copy "$TMP/cuts-data$n" "$TMP/cuts-data"
    gd "$o-B" script "$TMP/t6000.jsonl" --seed 4 --data "$TMP/cuts-data" --set seat0=bot --set trace=yes
    has "$o-B.err" 'the time budget' || break
  done
  verdict "cuts: saved at tick $n, $([ $n = 301 ] && echo 'cut and not yet repaired' || echo 'after the repair'): the restarted app plays on to the same end" \
    $([ "$(cuts "$o")" -eq 1 ] && clean "$o-B" && [ "$(count "$o.out" '^app: clock-freed')" -eq $([ $n = 301 ] && echo 0 || echo 1) ] && cmp -s <(vseq "$o.out"; vseq "$o-B.out") <(vseq "$TMP/c-ref.out") && [ "$(ended "$o-B")" = "$(ended "$TMP/c-ref")" ] && echo 0 || echo 1) "$(cutwhy "$o") $(grep -m1 '^app: restore' "$o-B.out") $(why "$o-B")"
done

# code that never returns, each time: closed after three strikes, and the next game can be played
{ ticks 700; click 620 22; ticks 3; click 165 413; ticks 3; click 180 128; ticks 600; } > "$TMP/c-again.jsonl"
for clock in actors board; do
  o="$TMP/c-$clock-always"; cutrun "$o" $clock-always "$TMP/c-again.jsonl"
  tail -n +"$(grep -n '^app: match-start id=m-2' "$o.out" | cut -d: -f1 | grep . || echo 999999)" "$o.out" > "$o.next"
  verdict "cuts: code on the clock of the $clock that never returns: the game is closed after three strikes, $(cuts "$o") cuts in all, and the next one plays ($(count "$o.next" '^app: v=') actions)" \
    $([ "$(cuts "$o")" -eq 3 ] && has "$o.out" '^app: match-abandoned id=m-1 .*reason=three-strikes' && [ "$(count "$o.next" '^app: v=')" -ge 8 ] && hasnt "$o.next" 'unfinished-dispatch|abandoned' && echo 0 || echo 1) "$(cutwhy "$o")"
done
# what a game left on the board's clock does not run in the next match
{ ticks 400; click 620 22; ticks 3; click 165 413; ticks 3; click 180 128; ticks 600; } > "$TMP/c-leave.jsonl"
o="$TMP/c-late"; cutrun "$o" board-late "$TMP/c-leave.jsonl"
verdict "cuts: what a game left on the board's clock is gone when the user starts another match" \
  $([ "$(cuts "$o")" -eq 0 ] && has "$o.out" '^app: match-start id=m-2' && hasnt "$o.out" 'unfinished-dispatch' && echo 0 || echo 1) "$(cutwhy "$o")"
fi

# ---------------------------------------------------------------------------------
if want rooms; then
echo "== rooms: the RoomInstance, its match and the room log across a restart"
out="$("$PSCAT" --read-root "$ROOT" --headless tests/app/rooms_test.ps 2>&1)"
verdict "rooms: storage that answers late, refuses or fails, on the scripted host ($(printf '%s\n' "$out" | grep -c '^PASS ') checks)" \
  $(printf '%s\n' "$out" | tail -1 | grep -q '^RESULT: PASS$' && ! printf '%s\n' "$out" | grep -Eq '^FAIL|%%\[ Error' && echo 0 || echo 1) "$(printf '%s\n' "$out" | grep -v '^PASS ' | head -3 | tr '\n' ' ')"

rdb() { # DATA PYTHON [ARG]     runs statements on the database, or prints an expression; for the names see below
  python3 - "$1/gamingden.db" "$2" "${3:-}" <<'PY'
import sqlite3, json, sys
c = sqlite3.connect(sys.argv[1]); arg = sys.argv[3]
def get(ns, key):
    r = c.execute("select json from kv where ns=? and key=?", (ns, key)).fetchone(); return r and r[0]
def put(ns, key, v): c.execute("insert or replace into kv (ns, key, json, at) values (?, ?, ?, 0)", (ns, key, v if isinstance(v, str) else json.dumps(v)))
def drop(ns): c.execute("delete from kv where ns=?", (ns,))
snap = json.loads(get('app', 'snapshot') or 'null')
def inst(room): return json.loads(get('rooms', f'room-{room}-1'))
def match(room): return inst(room)['active-match']
def log(room):
    rows = [json.loads(r[0]) for r in c.execute("select json from logs where log=? order by seq", (f'room:room-{room}-1',))]
    return [e for r in rows for e in (r['events'] if r['type']['$n'] == 'batch' else [r])]
def seqs(room): return [e['seq'] for e in log(room)]
def types(room): return [e['type']['$n'] for e in log(room)]
try: code = compile(sys.argv[2], 'q', 'eval')
except SyntaxError: exec(sys.argv[2]); c.commit()
else: print(eval(code)); c.commit()
PY
}
acts() { grep -hE '^app: v=' "$@" | sed -E 's/ t=[0-9]+$//'; }        # the actions, without tick stamps
digest() { grep -E "^app: $2 v=" "$1.out" | sed -E "s/^app: $2 //; s/ (room|tick)=.*$//"; }     # OUT save|restore
from_room() { has "$1.out" '^app: restore: the match of the room goes on'; }
BOT="--set seat0=bot --set trace=yes"; ticks 1500 > "$TMP/r-half.jsonl"; ticks 9000 > "$TMP/r-rest.jsonl"; ticks 10500 > "$TMP/r-all.jsonl"
again() { # NAME SAVED [PYTHON [ARG]]      a restart, by a process with another --seed, from an edited copy of a saved data directory
  keep_copy "$TMP/$2" "$TMP/r-$1"; [ -n "${3:-}" ] && rdb "$TMP/r-$1" "$3" "${4:-}" > /dev/null
  gd "$TMP/r-$1" script "$TMP/r-rest.jsonl" --seed 99 --data "$TMP/r-$1" $BOT ${room:+--set room=$room} --save-at-end
}
for where in den:professor terrace:sophia; do IFS=: read -r room who <<< "$where"
  D="r-$room-d"; rm -rf "${TMP:?}/$D" "$TMP/r-$room-Ud"
  gd "$TMP/r-$room-U" script "$TMP/r-all.jsonl" --seed $SEED --data "$TMP/r-$room-Ud" $BOT --set room=$room --set length=1
  gd "$TMP/r-$room-A" script "$TMP/r-half.jsonl" --seed $SEED --data "$TMP/$D" $BOT --set room=$room --set length=1 --save-at-end
  saved="$(digest "$TMP/r-$room-A" save)"; over="$(grep '^app: match-over' "$TMP/r-$room-U.out" | sed -E 's/ tick=.*//')"
  same "rooms: $room: a save keeps the match in the room, as it is in the snapshot" "$(rdb "$TMP/$D" "match('$room') == snap['match'] and len(match('$room')['log']) > 20")" True "$(why "$TMP/r-$room-A")"
  same "rooms: $room: the seats and members are in the RoomInstance" "$(rdb "$TMP/$D" "(inst('$room')['seating'], inst('$room')['members'], inst('$room')['visits'])")" "({'seat-0': 'user-jerome', 'seat-1': 'char-$who-1'}, ['user-jerome'], 1)"
  n1="$(rdb "$TMP/$D" "len(log('$room'))")"

  again "$room-B" "$D"; B="$TMP/r-$room-B"
  same "rooms: $room: after a restart the match goes on to the same end, action for action" "$(clean "$B" && acts "$TMP/r-$room-A.out" "$B.out" | cmp -s - <(acts "$TMP/r-$room-U.out") && ! from_room "$B" && grep '^app: match-over' "$B.out" | sed -E 's/ tick=.*//')" "${over:-an end}" "$(why "$B")"
  same "rooms: $room: the log went on with increasing /seq, 1 2 3 ... over both processes" "$(rdb "$B" "seqs('$room') == list(range(1, len(log('$room')) + 1)) and len(log('$room')) > $n1 > 20")" True
  same "rooms: $room: it tells the story: entered, started; entered, resumed, over" "$(rdb "$B" "[t for t in types('$room') if t not in ('game', 'said')]")" "['entered', 'match-started', 'entered', 'match-resumed', 'match-over']"
  games="[e['event'] for e in log('$room') if e['type']['\$n'] == 'game']"
  same "rooms: $room: every event of the match is in it once: the same as in an uninterrupted run" "$(rdb "$B" "len($games) > 100 and $games")" "$(rdb "$TMP/r-$room-Ud" "$games")"
  same "rooms: $room: a match that is over is no longer the room's" "$(rdb "$B" "(match('$room'), inst('$room')['visits'])")" "(None, 2)"

  # the snapshot is lost, refused, or older: the room has the match
  for c in "missing|c.execute(\"delete from kv where ns='app'\")" "refused|snap['schema'] = 99; put('app', 'snapshot', snap)" "unreadable|put('app', 'snapshot', '{ not json')"; do
    again "$room-${c%%|*}" "$D" "${c#*|}"; o="$TMP/r-$room-${c%%|*}"
    verdict "rooms: $room: the snapshot is ${c%%|*}: the match goes on from the room, against $who, to its end" \
      $(clean "$o" && from_room "$o" && [ -n "$saved" ] && [ "$(digest "$o" restore)" = "$saved" ] && has "$o.out" "^app: restore .* cast=char-$who-1," && has "$o.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(grep -E 'restore|match-' "$o.out" | head -4 | tr '\n' ' ') $(why "$o")"
  done
done

room=
# two saves of one match, 300 ticks apart: the records of one with those of the other
D="$TMP/r-den-d"; ticks 300 > "$TMP/r-300.jsonl"; keep_copy "$D" "$TMP/r-later"
gd "$TMP/r-L" script "$TMP/r-300.jsonl" --seed 99 --data "$TMP/r-later" $BOT --save-at-end
early="$(digest "$TMP/r-den-A" save)"; late="$(digest "$TMP/r-L" save)"
rdb "$D" "get('app', 'snapshot')" > "$TMP/r-snap-early.json"; rdb "$D" "get('rooms', 'room-den-1')" > "$TMP/r-room-early.json"
again older r-later "put('app', 'snapshot', open(arg).read())" "$TMP/r-snap-early.json"
verdict "rooms: the snapshot is older than the room's match: the room's goes on" \
  $(clean "$TMP/r-older" && from_room "$TMP/r-older" && [ "$early" != "$late" ] && [ "$(digest "$TMP/r-older" restore)" = "$late" ] && echo 0 || echo 1) "early: $early | late: $late | restored: $(digest "$TMP/r-older" restore) $(why "$TMP/r-older")"
again newer r-later "put('rooms', 'room-den-1', open(arg).read())" "$TMP/r-room-early.json"
verdict "rooms: the room's match is older than the snapshot: the snapshot goes on, with its table, action for action" \
  $(clean "$TMP/r-newer" && ! from_room "$TMP/r-newer" && [ "$(digest "$TMP/r-newer" restore)" = "$late" ] && acts "$TMP/r-den-A.out" "$TMP/r-L.out" "$TMP/r-newer.out" | cmp -s - <(acts "$TMP/r-den-U.out") && echo 0 || echo 1) "$(why "$TMP/r-newer")"
again ended r-den-B "put('rooms', 'room-den-1', open(arg).read())" "$TMP/r-room-early.json"
verdict "rooms: the snapshot says the room's match is over: a new one starts" \
  $(clean "$TMP/r-ended" && hasnt "$TMP/r-ended.out" '^app: restore' && has "$TMP/r-ended.out" '^app: match-start id=m-2 ' && echo 0 || echo 1) "$(why "$TMP/r-ended")"
again broken r-den-d "snap['match']['state'] = {'bogus': 1}; snap['match']['version'] += 1; put('app', 'snapshot', snap)"
verdict "rooms: the snapshot's match cannot be restored: the room's is tried" \
  $(has "$TMP/r-broken.out" '^app: restore-failed' && from_room "$TMP/r-broken" && has "$TMP/r-broken.out" '^app: match-over id=m-1 ' && echo 0 || echo 1) "$(why "$TMP/r-broken")"
again damaged r-den-d "snap['match']['state'] = {'bogus': 1}; put('app', 'snapshot', snap)"
verdict "rooms: the same when both are at the same point and the snapshot's copy is damaged" \
  $(has "$TMP/r-damaged.out" '^app: restore-failed' && from_room "$TMP/r-damaged" && [ "$(digest "$TMP/r-damaged" restore)" = "$early" ] && echo 0 || echo 1) "$(why "$TMP/r-damaged")"
again otheropp r-den-d "i = inst('den'); m = i['active-match']; m['id'] = 'm-2'; m['seats'][1] = 'char-pekoe-1'; m['state'] = {'bogus': 1}; put('rooms', 'room-den-1', i)"
verdict "rooms: a later room's match, against somebody else, cannot be restored: the snapshot's goes on against its own opponent" \
  $(has "$TMP/r-otheropp.out" '^app: restore-failed' && has "$TMP/r-otheropp.out" '^app: restore v=.* id=m-1 room=den cast=char-professor-1,char-sophia-1, ' && echo 0 || echo 1) "$(grep '^app: restore' "$TMP/r-otheropp.out" | tr '\n' ' ') $(why "$TMP/r-otheropp")"
again nonsense r-den-d "c.execute(\"delete from kv where ns='app'\"); i = inst('den'); i['active-match'] = {'id': 'm-1', 'version': 3, 'game': 'backgammon', 'state': {'bogus': 1}, 'log': []}; put('rooms', 'room-den-1', i)"
verdict "rooms: a room's match that is nonsense is given up, and a new one starts" \
  $([ $rc -eq 0 ] && has "$TMP/r-nonsense.out" '^app: restore-failed' && has "$TMP/r-nonsense.out" '^app: match-start ' && has "$TMP/r-nonsense.out" '^app: match-over' && echo 0 || echo 1) "$(why "$TMP/r-nonsense")"
keep_copy "$D" "$TMP/r-fresh"; gd "$TMP/r-fresh" script "$TMP/r-300.jsonl" --seed $SEED --data "$TMP/r-fresh" $BOT --fresh
verdict "rooms: --fresh is a new start: the room's match is not brought back either" \
  $(clean "$TMP/r-fresh" && hasnt "$TMP/r-fresh.out" '^app: restore' && has "$TMP/r-fresh.out" '^app: match-start id=m-1 ' && echo 0 || echo 1) "$(why "$TMP/r-fresh")"
again before r-den-d "drop('rooms'); c.execute('delete from logs')"
verdict "rooms: a data directory from before rooms were stored: the snapshot loads and goes on action for action, and the room is made" \
  $(clean "$TMP/r-before" && acts "$TMP/r-den-A.out" "$TMP/r-before.out" | cmp -s - <(acts "$TMP/r-den-U.out") && [ "$(rdb "$TMP/r-before" "(inst('den')['visits'], seqs('den')[0])")" = "(1, 1)" ] && echo 0 || echo 1) "$(why "$TMP/r-before")"
again roomnew r-den-d "i = inst('den'); i['schema'] = 2; put('rooms', 'room-den-1', i)"
verdict "rooms: a room of a newer version is refused: the snapshot goes on, and the stored room is left as it was" \
  $(clean "$TMP/r-roomnew" && has "$TMP/r-roomnew.out" '^room: room-den-1 refused: schema' && has "$TMP/r-roomnew.out" '^app: match-over id=m-1 ' && [ "$(rdb "$TMP/r-roomnew" "(inst('den')['schema'], match('den') is not None, inst('den')['visits'])")" = "(2, True, 1)" ] && echo 0 || echo 1) "$(why "$TMP/r-roomnew")"

# who the opponent was, when only the room knows
rm -rf "$TMP/r-soph-d"; gd "$TMP/r-soph" script "$TMP/r-half.jsonl" --seed $SEED --data "$TMP/r-soph-d" $BOT --set opponent=pekoe --save-at-end
again pekoe r-soph-d "c.execute(\"delete from kv where ns='app'\")"
verdict "rooms: a visiting opponent is seated again from the room's match alone" \
  $(clean "$TMP/r-pekoe" && from_room "$TMP/r-pekoe" && has "$TMP/r-pekoe.out" '^app: restore .* cast=char-pekoe-1,char-professor-1,char-sophia-1, ' && echo 0 || echo 1) "$(grep '^app: restore' "$TMP/r-pekoe.out" | tr '\n' ' ') $(why "$TMP/r-pekoe")"

# stored characters are never written over by new ones
chars="{k: json.loads(get('characters', k))['stats']['matches'] for k in ('char-professor-1', 'char-sophia-1')}"
five="[put('characters', k, dict(json.loads(get('characters', k)), stats={'matches': 5})) for k in ('char-professor-1', 'char-sophia-1')]; c.execute(\"delete from kv where ns='app'\"); drop('rooms');"
again index r-den-d "$five put('characters', 'index', '{ not json')"
same "rooms: the index of the characters cannot be read: the opponent's record is read all the same and gains this match, the other's stays" "$(rdb "$TMP/r-index" "$chars")" "{'char-professor-1': 6, 'char-sophia-1': 5}" "$(why "$TMP/r-index")"
again newerchar r-den-d "$five put('characters', 'char-professor-1', dict(json.loads(get('characters', 'char-professor-1')), schema=2))"
same "rooms: a character's record of a newer version: a match is played to its end, and the record stays" "$(has "$TMP/r-newerchar.out" '^app: match-over' && rdb "$TMP/r-newerchar" "$chars")" "{'char-professor-1': 5, 'char-sophia-1': 5}" "$(why "$TMP/r-newerchar")"

# from room to room
rm -rf "$TMP/r-lobby-d"; gd "$TMP/r-lobby" script tests/app/lobby-terrace.jsonl --seed $SEED --data "$TMP/r-lobby-d" --set trace=yes --save-at-end; L="$TMP/r-lobby-d"
same "rooms: the lobby: the Den was left, without a match, and the Terrace has the new one" \
  "$(clean "$TMP/r-lobby" && rdb "$L" "([t for t in types('den') if t not in ('game', 'said')], match('den'), inst('den')['seating'], [t for t in types('terrace') if t not in ('game', 'said')], match('terrace')['id'])")" \
  "(['entered', 'match-started', 'match-abandoned', 'left'], None, {}, ['entered', 'match-started'], 'm-2')" "$(why "$TMP/r-lobby")"
again back r-lobby-d
same "rooms: and the Terrace's match goes on after a restart" "$(clean "$TMP/r-back" && has "$TMP/r-back.out" '^app: restore .* id=m-2 room=terrace ' && rdb "$TMP/r-back" "types('terrace').count('match-resumed')")" 1 "$(why "$TMP/r-back")"

# hidden information: dominoes
rm -rf "$TMP/r-dom-d"; { ticks 60; click 1000 30; typed "Professor any hint for me"; key Return; ticks 900; } > "$TMP/r-dom.jsonl"
gd "$TMP/r-dom" script "$TMP/r-dom.jsonl" --seed $SEED --data "$TMP/r-dom-d" $BOT --set game=dominoes --save-at-end
same "rooms: dominoes: only events everybody may see are in the log, and talk during the match is /private" \
  "$(clean "$TMP/r-dom" && has "$TMP/r-dom.out" '^app: private-event ' && rdb "$TMP/r-dom-d" "(sum(e['type']['\$n'] == 'game' for e in log('den')) > 10, [e for e in log('den') if e['type']['\$n'] == 'game' and e['event'].get('visible', {'\$n': 'all'}) != {'\$n': 'all'}], {e['visibility']['\$n'] for e in log('den') if e['type']['\$n'] == 'said' and e['seq'] > 2}, any(e.get('text') == 'Professor any hint for me' for e in log('den')))")" "(True, [], {'private'}, True)" "$(why "$TMP/r-dom")"
same "rooms: in backgammon nothing is hidden, and talk is the room's" "$(rdb "$D" "{e['visibility']['\$n'] for e in log('den')}")" "{'room'}"
fi

# ---------------------------------------------------------------------------------
if want chat; then
echo "== chat: conversation, service failures, bounded chatter"
D="$TMP/chat"; rm -rf "$D"
gd "$TMP/chat" script tests/app/chat.jsonl --seed $SEED --data "$D" --set trace=yes
uline=$(grep -nE '^app: say t=[0-9]+ Jerome: My name is Jerome and I live in Camelot\. Any hint for me\?' "$TMP/chat.out" | cut -d: -f1)
reply="$(tail -n +"$((${uline:-999999} + 1))" "$TMP/chat.out" | grep -m1 -E '^app: say ')"
verdict "chat: typed text (click on the input, Key events, Return) appears as the user's line in the transcript" $([ -n "$uline" ] && clean "$TMP/chat" && echo 0 || echo 1) "$(why "$TMP/chat")"
verdict "chat: a character answers through the inference service (fake adapter)" $(echo "$reply" | grep -Eq 'Professor Quill: Fake reply [0-9a-f]{8}\.' && echo 0 || echo 1) "next line: $reply"
"$G" memory list --data "$D" > "$TMP/chat.mem" 2>&1
verdict "chat: the fact the user stated is remembered (semantic, about user-jerome, in the Professor's namespace)" \
  $(grep -Eq $'char-professor-1\tsemantic\t.*user-jerome\tThe user said: My name is Jerome and I live in Camelot\\.' "$TMP/chat.mem" && echo 0 || echo 1) "$(tail -2 "$TMP/chat.mem" | tr '\n' ' ')"
verdict "chat: the question (Any hint for me?) is not stored as a fact" $(hasnt "$TMP/chat.mem" 'hint' && echo 0 || echo 1)
nv=$(count "$TMP/chat.out" '^app: v='); nvref=$nv

# asking for advice (#107). Dominoes hides the hands: whoever is asked, whoever is to play, no
# character names a move or tells what anybody holds, aloud or in the prompt a model gets. The
# prompts are what the claude-cli adapter hands to a stand-in for `claude`.
# The long wait is for the budget of six requests a minute.
{ ticks 400; ask "Professor any hint for me" 300; ask "Sophia what should I play" 2000; ask "Vesper what should I play" 300; } > "$TMP/coach.jsonl"
mkdir -p "$TMP/coach-bin"
cat > "$TMP/coach-bin/claude" <<'SH'
#!/bin/sh
cat > "$COACH_PROMPTS/$(ls "$COACH_PROMPTS" | wc -l | tr -d ' ').txt"
echo "As you like."
SH
chmod +x "$TMP/coach-bin/claude"
cat > "$TMP/coach.py" <<'PY'
# coach.py RUN.out PROMPT-DIR: who was to play at each question, what was wrong
import glob, os, re, sys
said = [re.match(r"app: say t=\d+ ([^:]+): (.*)", l).groups() for l in open(sys.argv[1]) if l.startswith("app: say ")]
DECLINE = "What anybody holds stays hidden, so I cannot name a move for you. Seat "
SECRET = r"\[\d\|\d\]|[Yy]our hand|\bpips\b|playable|\bdoubles?\b|pick:|would play"
bad, asked = [], [(said[i][1], *said[i + 1]) for i, s in enumerate(said[:-1]) if s[0] == "Jerome"]
who = [a[1] for a in asked]
if who != ["Professor Quill", "Sophia", "Vesper"]: bad.append("answered by %s" % who)
for q, name, line in asked:
    if not line.startswith(DECLINE) or re.search(SECRET, line): bad.append("%s said: %s" % (name, line))
turns, seen, roles = [], 0, set()
for p in sorted(glob.glob(sys.argv[2] + "/*.txt"), key=lambda p: int(os.path.basename(p)[:-4])):
    text = open(p).read(); seen += 1
    system = text.split("\n\nConversation so far:")[0]
    game = system[system.index("The game as you see it"):]      # the description, the rule, the tool results
    rest = "\n".join(l for l in game.split("\n") if not l.startswith(("Line, left to right:", "Hands are hidden in this game", "Dominoes (double-six")))
    if "Hands are hidden in this game" not in game: bad.append("prompt %d: no word about hidden hands" % seen)
    if "recommend_action" in system or re.search(SECRET, rest): bad.append("prompt %d: %s" % (seen, re.search("recommend_action.*|.*(?:%s).*" % SECRET, rest).group(0)))
    # the turn is public and must be right; what the human can do now is not (#113)
    now = re.search(r"Seat (\d) is to play", game)
    waits = re.search(r"The game is waiting for (.*?) to act", game)
    names = dict(re.findall(r"^Seat (\d) is (.*?)(?:, .*)?\.$", game, re.M))
    if len(names) != 4: bad.append("prompt %d: seats named: %s" % (seen, names))
    elif now and (not waits or waits.group(1) != ("you" if ("Seat %s is %s, that is you" % (now.group(1), names[now.group(1)])) in game else names[now.group(1)])): bad.append("prompt %d: seat %s is to play, waiting for %s" % (seen, now.group(1), waits and waits.group(1)))
    # the human's partner is one, and nobody else is (#62)
    me = re.search(r"^Seat (\d) is .*?, that is you, playing (on the side of|against) Jerome\.$", game, re.M)
    role = re.search(r"Your role in the room right now: (\w+)", text).group(1)
    want = {None: "spectator", "2": "partner"}.get(me and me.group(1), "opponent")
    if role != want or me and (me.group(2) == "against") != (want == "opponent"): bad.append("prompt %d: role %s, wanted %s: %s" % (seen, role, want, me and me.group(0)))
    roles.add(role)
    if "can do now" in game: bad.append("prompt %d: says what the human can do" % seen)
    # what the board tells the human is the same whatever the hand holds (#116)
    step = re.search(r"The next step for .*", game)
    if ("0" == (now and now.group(1))) != bool(step) or step and not step.group(0).startswith("The next step for Jerome at the board: Click a tile with a bright edge, then an end of the line, or press Pass if no tile fits."):
        bad.append("prompt %d: next step: %s" % (seen, step and step.group(0)))
    if "evaluate_position: " in game: turns.append(re.search(r"Seat (\d) is to play", game).group(1))
if roles != {"opponent", "partner", "spectator"}: bad.append("roles %s" % sorted(roles))
if len(turns) != 3: bad.append("%d prompts with an evaluation" % len(turns))
if "0" not in turns or set(turns) == {"0"}: bad.append("to play at the questions: seats %s, wanted the human's and another" % turns)
print("; ".join(bad) or "ok")
PY
coach() { # OUT ARGS...
  local out="$1"; shift
  gd "$out" script "$TMP/coach.jsonl" --seed $SEED --set game=dominoes --set extras=pip,vesper --set trace=yes "$@"
}
coach "$TMP/coach" --deny inference; coachok=0; clean "$TMP/coach" || coachok=1
rm -rf "$TMP/coach-prompts"; mkdir -p "$TMP/coach-prompts"
COACH_PROMPTS="$TMP/coach-prompts" PATH="$TMP/coach-bin:$PATH" GAMINGDEN_LLM=claude-cli GAMINGDEN_TTS=none \
  coach "$TMP/coach-live" --live-services --deny speech --deny audio --data "$TMP/coach-live-d" --fresh
clean "$TMP/coach-live" || coachok=1
said="$(python3 "$TMP/coach.py" "$TMP/coach.out" "$TMP/coach-prompts" 2>&1)"
verdict "chat: in dominoes an opponent, a partner and an onlooker are asked for advice, on the human's turn and another's: no hidden tile, no hand and no move in what they say or in their prompts" \
  $([ $coachok -eq 0 ] && [ "$said" = ok ] && echo 0 || echo 1) "$said; $(why "$TMP/coach") $(why "$TMP/coach-live")"
answer() { grep -A1 -E "^app: say t=[0-9]+ Jerome: $1" "$2" | tail -1 | sed -E 's/^app: say t=[0-9]+ //'; }
for g in backgammon checkers; do
  { ticks 300; ask "Professor any hint for me" 300; ask "Professor how do I move" 300; } > "$TMP/coach-$g.jsonl"
  gd "$TMP/coach-$g" script "$TMP/coach-$g.jsonl" --seed $SEED --set game=$g --set trace=yes --deny inference
  reply="$(answer "Professor any" "$TMP/coach-$g.out")"
  verdict "chat: in $g, where nothing is hidden, the same question still gets a move" \
    $(clean "$TMP/coach-$g" && echo "$reply" | grep -Eq '^Professor Quill: Seat 1 .* The move I would pick: [0-9]+[-x/][0-9]' && echo 0 || echo 1) "$reply; $(why "$TMP/coach-$g")"
done
reply="$(answer "Professor how" "$TMP/coach-checkers.out")"
verdict "chat: in checkers \"how do I move\" is answered with what the board wants" \
  $(echo "$reply" | grep -Eq '^Professor Quill: It is your turn, Jerome\. (You must capture: click a ringed piece|Click a ringed piece, then a marked square)\.$' && echo 0 || echo 1) "$reply"

# whose turn it is (#113) and the keyboard after a message (#114). The human won the opening, so
# the dice are rolled and the game waits for a move, not for a roll.
{ ticks 400; ask "how do I roll" 300; ask "Sophia tell me what to do" 300; ask "Sophia please don't tell me what to do" 300; ask "prof can you move now" 300; ask "prof help me start a new game" 300; key Tab; ticks 5; key Space; ticks 60; } > "$TMP/turn.jsonl"
gd "$TMP/turn" script "$TMP/turn.jsonl" --seed $SEED --set trace=yes --deny inference
YOURS='^Professor Quill: It is your turn, Jerome\. Play [1-6]-[1-6]: click a ringed checker\.$'
a1="$(answer "how do I roll" "$TMP/turn.out")"; a2="$(answer "Sophia tell me" "$TMP/turn.out")"; a3="$(answer "prof can you" "$TMP/turn.out")"
verdict "chat: without a model, \"how do I roll\" and \"can you move now\" are answered with whose turn it is and what to do" \
  $(clean "$TMP/turn" && echo "$a1" | grep -Eq "$YOURS" && echo "$a3" | grep -Eq "$YOURS" && echo 0 || echo 1) "$a1 | $a3 | $(why "$TMP/turn")"
verdict "chat: \"tell me what to do\" gets a move" $(echo "$a2" | grep -Eq '^Sophia: .*The move I would pick: ' && echo 0 || echo 1) "$a2"
a4="$(answer "Sophia please don't" "$TMP/turn.out")"; a5="$(answer "prof help me start" "$TMP/turn.out")"
NEWGAME="For a new game, press Games and then Play. That ends the match on the table."
same "chat: without a model, asked for a new game during a match, a character names the Games button" "$a5" "Professor Quill: $NEWGAME" "$(why "$TMP/turn")"
verdict "chat: \"don't tell me what to do\" gets an answer and no move" $(echo "$a4" | grep '^Sophia: ' | grep -vq 'The move I would pick' && echo 0 || echo 1) "$a4"
verdict "chat: after a message is sent, Tab and Space play on the board without another click" \
  $([ "$(count "$TMP/turn.out" ' a=move by=0 ')" -eq 1 ] && echo 0 || echo 1) "moves by the human: $(count "$TMP/turn.out" ' a=move by=0 ')"
rm -rf "$TMP/turn-prompts"; mkdir -p "$TMP/turn-prompts"
COACH_PROMPTS="$TMP/turn-prompts" PATH="$TMP/coach-bin:$PATH" GAMINGDEN_LLM=claude-cli GAMINGDEN_TTS=none \
  gd "$TMP/turn-live" script "$TMP/turn.jsonl" --seed $SEED --set trace=yes --live-services --deny speech --deny audio --data "$TMP/turn-live-d" --fresh
said="$(python3 - "$TMP/turn-prompts" <<'PY'
import glob, sys
files, bad = glob.glob(sys.argv[1] + "/*.txt"), []
for p in files:
    t = open(p).read()
    for want in ("Seat 0 is Jerome", ", with the light checkers.", "Seat 1 is Professor Quill", ", with the dark checkers.",
                 "The game is waiting for Jerome to act, and for nobody else. What Jerome can do now: move."):
        if want not in t: bad.append("missing: " + want)
    want = "because you cannot start it yourself: For a new game, press Games and then Play."
    if (want in t) != ("You are talking with Jerome" in t): bad.append("in a reply to Jerome, and only there: " + want)
print("; ".join(sorted(set(bad))) or ("ok" if len(files) >= 3 else "%d prompts" % len(files)))
PY
)"
verdict "chat: every prompt says who sits where, with which checkers, that the game waits for the human's move, and those that answer the human how to get a new game" \
  $(clean "$TMP/turn-live" && [ "$said" = ok ] && echo 0 || echo 1) "$said; $(why "$TMP/turn-live")"

# letters typed after a message, or after a stray Space or arrow, are never commands to the board
{ ticks 400; ask "wait" 60; key Space; ticks 5; typed "do not drop it"; key Return; ticks 60
  click 1000 30; key Space; key Left; typed "do you play"; key Return; ticks 60; } > "$TMP/letters.jsonl"
gd "$TMP/letters" script "$TMP/letters.jsonl" --seed $SEED --set trace=yes --deny inference
verdict "chat: a message typed after a stray Space or arrow is said, letter for letter, and plays nothing" \
  $(clean "$TMP/letters" && has "$TMP/letters.out" 'Jerome: do not drop it$' && has "$TMP/letters.out" 'Jerome:  do you play$' && [ "$(count "$TMP/letters.out" ' by=0 ')" -eq 0 ] && echo 0 || echo 1) \
  "$(grep -E ' Jerome: | by=0 ' "$TMP/letters.out" | tr '\n' '|') $(why "$TMP/letters")"
{ ticks 400; ask "wait" 60; click 620 22; ticks 20; key Tab; ticks 5; key Space; ticks 60; } > "$TMP/covered.jsonl"
gd "$TMP/covered" script "$TMP/covered.jsonl" --seed $SEED --set trace=yes --deny inference
verdict "chat: keys from the text box do not play behind the open lobby" $(clean "$TMP/covered" && [ "$(count "$TMP/covered.out" ' by=0 ')" -eq 0 ] && echo 0 || echo 1) "$(why "$TMP/covered")"
# the same with the focus on the board: nothing while the lobby is open, the keys back when it closes (#116)
{ ticks 400; click 400 640; ticks 5; click 620 22; ticks 20; key Tab; ticks 5; key Space; ticks 60; } > "$TMP/behind.jsonl"
{ cat "$TMP/behind.jsonl"; click 356 128; ticks 20; key Tab; ticks 5; key Space; ticks 60; } > "$TMP/uncovered.jsonl"
for s in behind uncovered; do gd "$TMP/$s" script "$TMP/$s.jsonl" --seed $SEED --set trace=yes --deny inference; done
verdict "chat: with the focus on the board, keys do not play behind the open lobby, and do again when it is closed" \
  $(clean "$TMP/behind" && clean "$TMP/uncovered" && [ "$(count "$TMP/behind.out" ' by=0 ')" -eq 0 ] && [ "$(count "$TMP/uncovered.out" ' by=0 ')" -eq 1 ] && echo 0 || echo 1) \
  "moves by the human: $(count "$TMP/behind.out" ' by=0 ') and $(count "$TMP/uncovered.out" ' by=0 ') $(why "$TMP/behind") $(why "$TMP/uncovered")"

# the turn at an offered double and between two games: a bot plays seat 0 up to there, then the
# saved match goes on with the human in that seat
ticks 6500 > "$TMP/t6500.jsonl"
gd "$TMP/upto" script "$TMP/t6500.jsonl" --seed $SEED --set seat0=bot --set trace=yes
at() { grep -m1 -E " a=$1 " "$TMP/upto.out" | sed -E 's/.* t=//'; }
{ ticks 100; ask "Whose turn is it" 300; ask "Can we start a new game" 300; } > "$TMP/whose.jsonl"
moment() { # NAME TICK SENTENCE NEW-GAME-SENTENCE
  local d="$TMP/moment-$1" line said=1; rm -rf "$d" "$d-p"; mkdir -p "$d-p"
  ticks "$2" > "$d.jsonl"
  gd "$d-a" script "$d.jsonl" --seed $SEED --set seat0=bot --data "$d" --save-at-end
  cp -R "$d" "$d-2"
  gd "$d-b" script "$TMP/whose.jsonl" --data "$d" --set trace=yes --deny inference
  line="$(answer "Whose turn is it" "$d-b.out")"
  COACH_PROMPTS="$d-p" PATH="$TMP/coach-bin:$PATH" GAMINGDEN_LLM=claude-cli GAMINGDEN_TTS=none \
    gd "$d-c" script "$TMP/whose.jsonl" --data "$d-2" --live-services --deny speech --deny audio
  grep -q "The game is waiting for Jerome to act" "$d-p"/*.txt && ! grep -q "It is your turn to play" "$d-p"/*.txt && said=0
  verdict "chat: $1: the character says it is the human's turn and what to press, and no prompt says it is the character's" \
    $(clean "$d-c" && [ $said -eq 0 ] && [ "$line" = "Professor Quill: It is your turn, Jerome. $3" ] && echo 0 || echo 1) "$line; prompts ok: $said; $(why "$d-b")"
  same "chat: $1: asked for a new game, the character says how to get it, and so does every prompt that answers the human" \
    "$(answer "Can we start" "$d-b.out") $(python3 -c 'import glob, sys; t = [s for s in (open(f).read() for f in glob.glob(sys.argv[1] + "/*.txt")) if "You are talking with Jerome" in s]; print(len(t) >= 2 and all(sys.argv[2] in s for s in t))' "$d-p" "because you cannot start it yourself: $4")" "Professor Quill: $4 True" "$(why "$d-c")"
}
td="$(at "double by=1")"; tn="$(at next-game)"
moment "at an offered double" "$(( ${td:-0} + 6 ))" "Take or drop the double." "$NEWGAME"
moment "between two games" "$(( ${tn:-0} - 4 ))" "Game over: press Next game." "Game over: press Next game. For a different match, press Games and then Play; that ends this one."
# after the match: seed 4 in a match to 1 ends before tick 6000 (group match)
{ ticks 6000; ask "Can we start a new game" 300; } > "$TMP/after.jsonl"
gd "$TMP/after" script "$TMP/after.jsonl" --seed 4 --set seat0=bot --set trace=yes --set length=1 --deny inference
same "chat: after the match, asked for a new game, the character names the Games button" \
  "$(count "$TMP/after.out" '^app: match-over') $(answer "Can we start" "$TMP/after.out")" "1 Professor Quill: For another game, press Games and then Play." "$(why "$TMP/after")"

for svc in inference speech memory storage audio clock; do
  gd "$TMP/deny-$svc" script tests/app/chat.jsonl --seed $SEED --set trace=yes --deny $svc
  uline=$(grep -nE '^app: say t=[0-9]+ Jerome: My name' "$TMP/deny-$svc.out" | cut -d: -f1)
  reply="$(tail -n +"$((${uline:-999999} + 1))" "$TMP/deny-$svc.out" | grep -m1 -E '^app: say ' | sed -E 's/^app: say t=[0-9]+ //')"
  nv=$(count "$TMP/deny-$svc.out" '^app: v=')
  good=1
  [ "$rc" -eq 0 ] && hasnt "$TMP/deny-$svc.err" 'failed|\[ps\] events:' && [ -n "$reply" ] && [ "$nv" -eq "$nvref" ] && good=0
  case $svc in
    inference) echo "$reply" | grep -q 'Fake reply' && good=1
      verdict "chat: without inference the character still answers, with an authored line, and the game goes on ($nv actions; \"$(echo "$reply" | cut -c1-70)...\")" $good "$(why "$TMP/deny-$svc")";;
    speech) has "$TMP/deny-$svc.out" 'speech-fallback=[1-9]' || good=1
      verdict "chat: without speech the reply is shown as text (speech-fallback counted) and the game goes on ($nv actions)" $good "$(why "$TMP/deny-$svc")";;
    *) verdict "chat: without $svc the conversation and the game go on ($nv actions, reply shown)" $good "reply: $reply; actions $nv of $nvref; $(why "$TMP/deny-$svc")";;
  esac
done
gd "$TMP/deny-all" script tests/app/chat.jsonl --seed $SEED --set trace=yes --deny inference --deny speech --deny memory --deny storage --deny audio --deny clock
verdict "chat: with every service denied at once the game still plays the same actions" \
  $([ "$rc" -eq 0 ] && hasnt "$TMP/deny-all.err" 'failed|\[ps\] events:' && [ "$(count "$TMP/deny-all.out" '^app: v=')" -eq "$nvref" ] && echo 0 || echo 1) "$(why "$TMP/deny-all")"
vseq "$TMP/chat.out" > "$TMP/chat.seq"; vseq "$TMP/deny-all.out" > "$TMP/deny-all.seq"
verdict "chat: service failures do not change the game (identical action log with and without services)" $(cmp -s "$TMP/chat.seq" "$TMP/deny-all.seq" && echo 0 || echo 1)

# bounded chatter. Policy: /inference-per-minute 6 over a sliding 1800 ticks, all characters together.
window() { # FILE -> the largest number of inference replies whose ticks fall in any 1800-tick window
  python3 - "$1" <<'PY'
import re, sys
t = [int(m.group(1)) for m in re.finditer(r'^app: say t=(\d+) [^:]+: Fake reply', open(sys.argv[1]).read(), re.M)]
print(max([sum(1 for b in t if a <= b < a + 1800) for a in t] or [0]))
PY
}
stat() { grep -E '^app: stats ' "$1" | tail -1 | sed -E "s/.* $2=([0-9]+).*/\1/"; }
ticks 20000 > "$TMP/t20000.jsonl"
bounded() { # NAME OUT ARGS...
  local name="$1" out="$2"; shift 2
  gd "$out" script "$TMP/t20000.jsonl" --seed $SEED --set trace=yes "$@"
  local req done_ w says; req=$(stat "$out.out" inference-requested); done_=$(stat "$out.out" inference-completed)
  w=$(window "$out.out"); says=$(count "$out.out" '^app: say t=[0-9]+ [^:]+: Fake reply')
  if clean "$out" && [ "$req" -le 67 ] && [ "$w" -le 6 ] && [ "$says" -eq "$done_" ]; then
    ok "chat: $name: $req inference requests in 20 000 ticks (budget 6 a minute = 67), at most $w in any minute, $(count "$out.out" '^app: say ') lines spoken in all"
  else bad "chat: $name" "requests $req, completed $done_, replies seen $says, worst minute $w; $(why "$out")"; fi
}
bounded "two characters, nobody playing, nobody talking" "$TMP/idle2" --set autoplay=no
bounded "two characters watching a bot match" "$TMP/idle2m" --set seat0=bot --set rematch=yes
bounded "four characters watching a bot match" "$TMP/idle4m" --set seat0=bot --set rematch=yes --set extras=pip,vesper
has "$TMP/idle4m.out" 'cast=4 ' || bad "chat: extras=pip,vesper seats four characters" "$(grep -m1 match-start "$TMP/idle4m.out")"

# a human who will not stop talking: 40 utterances, one every 2 s
{ ticks 60; click 1000 30; for i in $(seq 1 40); do typed "Professor what do you think $i"; key Return; ticks 60; done; ticks 600; } > "$TMP/flood.jsonl"
gd "$TMP/flood" script "$TMP/flood.jsonl" --seed $SEED --set trace=yes --set autoplay=no
req=$(stat "$TMP/flood.out" inference-requested); sup=$(stat "$TMP/flood.out" suppressed-by-budget); w=$(window "$TMP/flood.out")
nuser=$(count "$TMP/flood.out" '^app: say t=[0-9]+ Jerome: '); nans=$(grep -E '^app: say ' "$TMP/flood.out" | grep -vc ' Jerome: ')
if clean "$TMP/flood" && [ "$nuser" -eq 40 ] && [ "$w" -le 6 ] && [ "$sup" -gt 0 ] && [ "$nans" -ge 30 ]; then
  ok "chat: 40 utterances in 80 s: $req inference requests, at most $w in any minute, $sup held back by the budget, and $nans answers all the same (authored lines fill in)"
else bad "chat: a talkative human cannot run inference past the budget" "user lines $nuser, requests $req, worst minute $w, suppressed $sup, answers $nans; $(why "$TMP/flood")"; fi
fi

# ---------------------------------------------------------------------------------
if want lobby; then
echo "== lobby: rooms, games, opponents"
gd "$TMP/lobby" script tests/app/lobby-terrace.jsonl --seed $SEED --set trace=yes
if clean "$TMP/lobby" && has "$TMP/lobby.out" '^app: match-start id=m-2 game=backgammon room=terrace opponent=sophia seats=2 cast=1 '; then
  ok "lobby: clicks on Games, The Terrace, Sophia and Play start match m-2 in the terrace against Sophia"
else bad "lobby: clicks on Games, The Terrace, Sophia and Play start a match in the terrace against Sophia" "$(grep match-start "$TMP/lobby.out" | tail -1) $(why "$TMP/lobby")"; fi
verdict "lobby: in the new room the opponent greets the player and then plays (moves by seat 1)" \
  $(tail -n +"$(grep -n 'id=m-2' "$TMP/lobby.out" | cut -d: -f1)" "$TMP/lobby.out" > "$TMP/lobby.m2"; has "$TMP/lobby.m2" '^app: say t=[0-9]+ Sophia: ' && has "$TMP/lobby.m2" ' a=(move|roll) by=1 ' && echo 0 || echo 1)
# Games, then Pekoe (second card of the opponent row), Play: same room, a visiting opponent, the residents watch
{ ticks 60; click 620 22; ticks 3; click 337 313; ticks 3; click 180 128; ticks 400; } > "$TMP/lobby-pekoe.jsonl"
gd "$TMP/lobby2" script "$TMP/lobby-pekoe.jsonl" --seed $SEED --set trace=yes
verdict "lobby: choosing Pekoe in the Den seats Pekoe as opponent with both residents watching (cast 3)" \
  $(clean "$TMP/lobby2" && has "$TMP/lobby2.out" '^app: match-start id=m-2 game=backgammon room=den opponent=pekoe seats=2 cast=3 ' && echo 0 || echo 1) "$(grep match-start "$TMP/lobby2.out" | tail -1) $(why "$TMP/lobby2")"
# Games, Close: nothing changes; Games twice toggles
{ ticks 60; click 620 22; ticks 3; click 356 128; ticks 3; click 620 22; ticks 3; click 620 22; ticks 60; } > "$TMP/lobby-close.jsonl"
gd "$TMP/lobby3" script "$TMP/lobby-close.jsonl" --seed $SEED --set trace=yes
verdict "lobby: Close and the Games toggle leave the running match alone" $(clean "$TMP/lobby3" && [ "$(count "$TMP/lobby3.out" '^app: match-start')" -eq 1 ] && echo 0 || echo 1) "$(why "$TMP/lobby3")"
# more opponents than the panel shows (#67): 21 copies of Pip beside the six
D="$TMP/lobby-many"; rm -rf "$D"; mkdir -p "$D/packages/personas"
for i in $(seq 21); do
  d="$D/packages/personas/extra$i"; cp -R personas/pip "$d"
  sed -E "s/^id = \"pip\"/id = \"extra$i\"/; s/^name = \"Pip\"/name = \"Extra $i\"/" personas/pip/manifest.toml > "$d/manifest.toml"
  sed -E "s/\/id \/pip/\/id \/extra$i/; s/\/name \(Pip\)/\/name (Extra $i)/" personas/pip/persona.ps > "$d/persona.ps"
done
many() { # NAME WHO LABEL     the script picks an opponent; the next match is against WHO
  gd "$TMP/many-$1" script "$TMP/many-$1.jsonl" --seed $SEED --data "$D" --fresh --set trace=yes
  verdict "$3" $(clean "$TMP/many-$1" && has "$TMP/many-$1.out" "^app: match-start id=m-2 game=$4 room=den opponent=$2 " && echo 0 || echo 1) "$(grep match-start "$TMP/many-$1.out" | tail -1) $(why "$TMP/many-$1")"
}
last=$("$G" catalog --root "$ROOT" --data "$D" 2>/dev/null | awk -F'\t' '$2=="persona" {id=$1} END {print id}')
{ ticks 60; click 620 22; for i in 1 2 3 4 5; do ticks 3; click 739 359; done; ticks 3; click 509 313; ticks 3; click 180 128; ticks 60; } > "$TMP/many-mouse.jsonl"
many mouse "$last" "lobby: with 27 opponents the last one is chosen with the page button and a click" backgammon
{ ticks 60; click 620 22; ticks 3; key Down; for i in 1 2 3 4 5 6 7 8 9; do ticks 2; key Down; done; ticks 2; key Up; for i in 1 2 3; do ticks 2; key Right; done
  ticks 2; key Space; ticks 2; key Tab; ticks 2; key Tab; ticks 2; key Tab; ticks 2; key Right; ticks 2; key Return; ticks 2; key Tab; ticks 2; key Tab; ticks 2; key Return; ticks 60; } > "$TMP/many-keys.jsonl"
many keys "$last" "lobby: the same, and checkers, with the keyboard alone" checkers
# the text box had the keys: the lobby takes them, Escape gives them back, and nothing is played
{ ticks 60; click 1000 30; ticks 2; typed "one"; ticks 2; click 620 22; ticks 3; key Right; ticks 2; key Space; ticks 2; key Escape; ticks 3; typed "two"; key Return; ticks 60; } > "$TMP/lobby-esc.jsonl"
gd "$TMP/lobby-esc" script "$TMP/lobby-esc.jsonl" --seed $SEED --set trace=yes
verdict "lobby: Escape closes it and the text box has the keys and its text again" \
  $(clean "$TMP/lobby-esc" && has "$TMP/lobby-esc.out" ' Jerome: onetwo$' && [ "$(count "$TMP/lobby-esc.out" ' by=0 ')" -eq 0 ] && [ "$(count "$TMP/lobby-esc.out" '^app: match-start')" -eq 1 ] && echo 0 || echo 1) "$(grep Jerome: "$TMP/lobby-esc.out") $(why "$TMP/lobby-esc")"
# a message was sent before that: the keys still play on the board afterwards, by Escape and by Close
for how in escape close; do
  { ticks 400; ask "wait" 60; click 620 22; ticks 3; if [ $how = escape ]; then key Escape; else click 356 128; fi; ticks 20; key Tab; ticks 5; key Space; ticks 60; } > "$TMP/lobby-sent-$how.jsonl"
  gd "$TMP/lobby-sent-$how" script "$TMP/lobby-sent-$how.jsonl" --seed $SEED --set trace=yes --deny inference
  verdict "lobby: closed with $how after a chat message, Tab and Space play on the board" \
    $(clean "$TMP/lobby-sent-$how" && has "$TMP/lobby-sent-$how.out" ' Jerome: wait$' && [ "$(count "$TMP/lobby-sent-$how.out" ' by=0 ')" -eq 1 ] && echo 0 || echo 1) "moves by the human: $(count "$TMP/lobby-sent-$how.out" ' by=0 ') $(why "$TMP/lobby-sent-$how")"
done
# the room choice survives a restart
D="$TMP/lobby-d"; rm -rf "$D"
gd "$TMP/lobby4" script tests/app/lobby-terrace.jsonl --seed $SEED --data "$D" --set trace=yes --save-at-end
gd "$TMP/lobby5" script "$TMP/lobby-close.jsonl" --seed $SEED --data "$D" --set trace=yes
verdict "lobby: after a restart the session is back in the terrace with Sophia and the same match" \
  $(clean "$TMP/lobby5" && has "$TMP/lobby5.out" '^app: restore .* id=m-2 room=terrace cast=char-sophia-1, ' && echo 0 || echo 1) "$(grep -E 'restore|match-start' "$TMP/lobby5.out" | head -2 | tr '\n' ' ') $(why "$TMP/lobby5")"
fi

# ---------------------------------------------------------------------------------
if want games; then
echo "== games: every other installed game, through the same app and host"
"$G" catalog --root "$ROOT" > "$TMP/catalog.txt" 2>&1
others=$(awk -F'\t' '$2=="game" && $1!="backgammon" {print $1}' "$TMP/catalog.txt")
if [ -z "$others" ]; then known "games: a second game is installed" "gdhost catalog lists no game but backgammon"; fi
ticks 60000 > "$TMP/t60000.jsonl"
for g in $others; do
  gd "$TMP/game-$g" script "$TMP/t60000.jsonl" --seed $SEED --set seat0=bot --set trace=yes --set game=$g --set length=1
  line="$(grep -m1 -E '^app: match-start' "$TMP/game-$g.out")"; over="$(grep -m1 -E '^app: match-over' "$TMP/game-$g.out")"
  if clean "$TMP/game-$g" && [ -n "$over" ]; then ok "games: $g runs to the end through the app with no host change (${line#app: match-start id=m-1 }; ${over#app: match-over id=m-1 }; $(count "$TMP/game-$g.out" '^app: v=') actions)"
  else bad "games: $g runs to the end through the app with no host change" "start: $line | over: $over | $(why "$TMP/game-$g")"; fi
  # save in the middle and restore, as for backgammon
  n=$(count "$TMP/game-$g.out" '^app: v='); half=$(grep -E '^app: v=' "$TMP/game-$g.out" | sed -n "$((n / 2))p" | sed -E 's/.* t=//')
  if [ -n "$half" ] && [ -n "$over" ]; then
    ticks "$half" > "$TMP/g-half.jsonl"; rm -rf "$TMP/gsave-$g"
    gd "$TMP/gA-$g" script "$TMP/g-half.jsonl" --seed $SEED --data "$TMP/gsave-$g" --set seat0=bot --set trace=yes --set game=$g --set length=1 --save-at-end
    gd "$TMP/gB-$g" script "$TMP/t60000.jsonl" --seed $SEED --data "$TMP/gsave-$g" --set seat0=bot --set trace=yes
    dS="$(grep -E '^app: save v=' "$TMP/gA-$g.out" | sed -E 's/^app: save //; s/ tick=[0-9]+$//')"
    dR="$(grep -E '^app: restore v=' "$TMP/gB-$g.out" | sed -E 's/^app: restore //; s/ room=.*$//')"
    verdict "games: $g saved half way restores to the same state digest ($dS)" $([ -n "$dS" ] && [ "$dS" = "$dR" ] && [ "$rc" -eq 0 ] && echo 0 || echo 1) "saved: $dS | restored: $dR | $(why "$TMP/gB-$g")"
    oB="$(grep -m1 -E '^app: match-over' "$TMP/gB-$g.out" | sed -E 's/ tick=[0-9]+$//')"
    if [ "$oB" = "$(echo "$over" | sed -E 's/ tick=[0-9]+$//')" ]; then ok "games: $g continues after the restart to the same final result as the uninterrupted run"
    else bad "games: $g continues after the restart to the same final result as the uninterrupted run" "restart: ${oB:-no match-over} | reference: $over"; fi
    verdict "games: $g: the status line gives that result after the restart too ($(status "$TMP/game-$g.out"))" \
      $(has "$TMP/game-$g.out" '^app: status .* Press Games for another\. t=' && [ "$(status "$TMP/gB-$g.out")" = "$(status "$TMP/game-$g.out")" ] && echo 0 || echo 1) "restart: $(status "$TMP/gB-$g.out")"
  fi
done
# In a game no persona names under /play the characters react to what the game package says its
# events are (/situations) and speak the lines they have for it, or their /any lines: nothing
# about pips, dice, hits or the cube, in any line, whatever it answers (#42).
BGWORDS='\bpips\b|[Pp]ip count|\bdice\b|\broll|\bbar\b|\bcube\b|\bdoubl|\bhit\b|\bblot|checker|\bshots?\b|\bpoints?\b|gammon|\brac(e|ing)\b'
for g in $others; do
  grep -E '^app: say ' "$TMP/game-$g.out" | grep -vE ' Jerome: ' | sed -E 's/^app: say t=[0-9]+ [^:]+: //' > "$TMP/said-$g.txt"
  bad="$(grep -E "$BGWORDS" "$TMP/said-$g.txt" | head -3 | tr '\n' '|')"
  verdict "games: during $g no character says a word of backgammon ($(count "$TMP/said-$g.txt" .) lines spoken)" $([ -s "$TMP/said-$g.txt" ] && [ -z "$bad" ] && echo 0 || echo 1) "$bad"
done
# and they do react to what is particular to the game: lines a persona has for this game alone
own_line() { # GAME SITUATIONS     how many spoken lines come from these tables of any persona
  python3 - "$TMP/said-$1.txt" "$1" "$2" personas/*/persona.ps <<'PY'
import re, sys
said, game, keys = open(sys.argv[1]).read().splitlines(), sys.argv[2], sys.argv[3].split(",")
lines = set()
for f in sys.argv[4:]:
    block = re.search(r"\n    /%s <<\n(.*?)\n    >>" % game, open(f).read(), re.S).group(1)
    for k in keys: lines.update(re.findall(r"\n        \((.*)\)", re.search(r"/%s \[(.*?)\n      \]" % k, block, re.S).group(1)))
print(sum(s in lines for s in said))
PY
}
echo "$others" | grep -qx checkers && { n=$(own_line checkers hit,got-hit,multi-jump,crown,opp-crown); verdict "games: in checkers the characters speak of jumps and kings ($n lines)" $([ "$n" -gt 0 ] && echo 0 || echo 1); }
echo "$others" | grep -qx dominoes && { n=$(own_line dominoes stuck,opp-stuck,one-left,opp-one-left,round-win,round-lose); verdict "games: in dominoes they speak of passes, last tiles and hands ($n lines)" $([ "$n" -gt 0 ] && echo 0 || echo 1); }
if echo "$others" | grep -qx checkers; then
  # seed 7, length 1, two level-3 strategies: this checkers game is a draw (returns 0,0)
  D="$TMP/draw"; rm -rf "$D"; ticks 6000 > "$TMP/t6000.jsonl"
  gd "$TMP/draw" script "$TMP/t6000.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set game=checkers --set length=1 --save-at-end
  if has "$TMP/draw.out" '^app: match-over id=m-1 returns=0,0,'; then
    "$G" memory list --data "$D" --owner char-professor-1 > "$TMP/draw.mem" 2>&1
    rel="$(snap "$D" "[(r.get('matches'), r.get('wins'), r.get('losses'), r.get('draws')) for c in d['characters'] if c['id']=='char-professor-1' for r in c['relationships'].values()]")"
    says "games: the status line says a drawn match is a draw" "$TMP/draw" 0,0 "A draw. $ANOTHER"
    verdict "games: a drawn checkers match is remembered as a draw, not as a loss ($(grep -E 'at checkers' "$TMP/draw.mem" | cut -f7))" \
      $(clean "$TMP/draw" && grep -Eq 'drew with Jerome at checkers' "$TMP/draw.mem" && ! grep -Eq 'lost to|beat' "$TMP/draw.mem" && echo 0 || echo 1) "$(tail -2 "$TMP/draw.mem" | tr '\n' ' ') $(why "$TMP/draw")"
    verdict "games: and the relationship counts one match, no win, no loss, one draw ($rel)" $([ "$rel" = "[(1, 0, 0, 1)]" ] && echo 0 || echo 1) "$rel"
  else known "games: a drawn checkers match is remembered as a draw" "this seed no longer produces a draw: $(grep -m1 match-over "$TMP/draw.out")"; fi
fi
if echo "$others" | grep -qx dominoes; then
  priv=$(count "$TMP/game-dominoes.out" '^app: private-event '); pub=$(count "$TMP/game-dominoes.out" '^app: v=')
  verdict "games: dominoes events pass through the definition's /events-for: $priv events shown to seat 0 only and kept from the director; none in backgammon" \
    $([ "$priv" -gt 0 ] && [ "$(count "$TMP/match.out" '^app: private-event ')" -eq 0 ] && echo 0 || echo 1) "private=$priv actions=$pub"
  for extra in "" "pip" "pip,vesper"; do
    gd "$TMP/dom" script "$TMP/t60000.jsonl" --seed $SEED --set seat0=bot --set trace=yes --set game=dominoes --set length=1 --set "extras=$extra"
    line="$(grep -m1 -E '^app: match-start' "$TMP/dom.out" | sed -E 's/.*(seats=[0-9]+ cast=[0-9]+).*/\1/')"
    verdict "games: dominoes with ${extra:-no} extra characters in the Den: $line, to the end" $(clean "$TMP/dom" && has "$TMP/dom.out" '^app: match-over' && echo 0 || echo 1) "$(why "$TMP/dom")"
  done
  # four seats, two sides: both winners are named, as the board names them (an empty chair is Guest)
  dom4() { gd "$TMP/dom4" script "$TMP/t20000.jsonl" --seed "$1" --set seat0=bot --set trace=yes --set game=dominoes --set length=1 "${@:2}"; }
  ticks 20000 > "$TMP/t20000.jsonl"
  dom4 $SEED --set opponent=sophia; says "games: dominoes for four, the human's side wins" "$TMP/dom4" 127,38,127,38 "You and Professor Quill win the match. $ANOTHER"
  dom4 2; says "games: dominoes for four, the other side wins" "$TMP/dom4" 61,110,61,110 "Professor Quill and Guest win the match. $ANOTHER"
  dom4 2 --set extras=pip; says "games: dominoes for four, two characters win" "$TMP/dom4" 61,110,61,110 "Professor Quill and Pip win the match. $ANOTHER"
fi
# the status label is 510 units wide in both rooms (the /status box less 250) and has one 13 unit line
{ echo '/Helvetica-Bold findfont 13 scalefont setfont /names ['; sed -n 's/^name = "\(.*\)"/(\1)/p' personas/*/manifest.toml
  echo '(You) (Guest) ] def /top 0 def names { /a exch def names { /b exch def 0 [ a ( and ) b ( win the match. Press Games for another.) ] { stringwidth pop add } forall dup top gt { /top exch def } { pop } ifelse } forall } forall (WIDEST ) print top =='; } > "$TMP/widest.ps"
wide="$("$PSCAT" --headless "$TMP/widest.ps" 2>&1 | sed -n 's/^WIDEST //p')"
verdict "games: the result fits the status line for any two installed characters (widest ${wide%.*} of 510 units)" $(python3 -c "import sys; sys.exit(0 if 200 < float('${wide:-0}') <= 510 else 1)"; echo $?) "$wide"
fi

# ---------------------------------------------------------------------------------
if want packages; then
echo "== packages: a new persona and a new room with the host binary untouched"
sha() { shasum -a 256 "$G" | cut -d' ' -f1; }
before=$(sha)
D="$TMP/pk"; rm -rf "$D"; mkdir -p "$D/packages/personas" "$D/packages/rooms" "$D/packages/policies"
cp -R personas/pekoe "$D/packages/personas/guest"
sed -i.bak -E 's/^id = "pekoe"/id = "guest"/; s/^name = "Pekoe"/name = "The Guest"/' "$D/packages/personas/guest/manifest.toml"
sed -i.bak -E 's|/id /pekoe|/id /guest|; s|/name \(Pekoe\)|/name (The Guest)|' "$D/packages/personas/guest/persona.ps"
cp -R rooms/terrace "$D/packages/rooms/loft"; rm -rf "$D/packages/rooms/loft/tests"
sed -i.bak -E 's/^id = "terrace"/id = "loft"/; s/^name = "The Terrace"/name = "The Loft"/; s/^residents = .*/residents = ["guest", "sophia"]/; s/^policy = .*/policy = "hush"/' "$D/packages/rooms/loft/manifest.toml"
sed -i.bak -E 's|/id /terrace|/id /loft|; s|/name \(The Terrace\)|/name (The Loft)|' "$D/packages/rooms/loft/room.ps"
cp -R policies/quiet "$D/packages/policies/hush"
sed -i.bak -E 's/^id = "quiet"/id = "hush"/; s/^name = .*/name = "Hush"/' "$D/packages/policies/hush/manifest.toml"
find "$D/packages" -name '*.bak' -delete
"$G" catalog --root "$ROOT" --data "$D" > "$TMP/pk.catalog" 2>&1
verdict "packages: gdhost catalog lists the copied persona (guest), room (loft) and policy (hush) from the user package directory" \
  $(grep -Eq $'^guest\tpersona\t' "$TMP/pk.catalog" && grep -Eq $'^loft\troom\t' "$TMP/pk.catalog" && grep -Eq $'^hush\tpolicy\t' "$TMP/pk.catalog" && echo 0 || echo 1) "$(grep -E 'guest|loft|hush' "$TMP/pk.catalog" | tr '\n' ' ')"
ticks 20000 > "$TMP/t20000.jsonl"
gd "$TMP/pk" script "$TMP/t20000.jsonl" --seed $SEED --data "$D" --set room=loft --set opponent=guest --set seat0=bot --set trace=yes --set length=1 --save-at-end
verdict "packages: the app enters the new room and seats the new persona as opponent, with Sophia watching" \
  $(has "$TMP/pk.out" '^app: match-start id=m-1 game=backgammon room=loft opponent=guest seats=2 cast=2 ' && echo 0 || echo 1) "$(grep -m1 match-start "$TMP/pk.out")"
verdict "packages: the new persona speaks its lines and plays a whole match there" \
  $(clean "$TMP/pk" && has "$TMP/pk.out" '^app: say t=[0-9]+ The Guest: ' && has "$TMP/pk.out" ' a=move by=1 ' && has "$TMP/pk.out" '^app: match-over' && echo 0 || echo 1) "$(why "$TMP/pk")"
verdict "packages: it is a new individual (char-guest-1), not Pekoe's" $([ "$(snap "$D" "sorted(c['id'] for c in d['characters'])")" = "['char-guest-1', 'char-sophia-1']" ] && echo 0 || echo 1) "$(snap "$D" "sorted(c['id'] for c in d['characters'])")"
verdict "packages: the room's own policy package is applied (hush: no idle chatter, no inference unless named)" \
  $([ "$(grep -E '^app: stats ' "$TMP/pk.out" | tail -1 | sed -E 's/.* inference-requested=([0-9]+).*/\1/')" -eq 0 ] && echo 0 || echo 1) "$(grep -E '^app: stats ' "$TMP/pk.out" | tail -1)"
# through the lobby too: the room is the third card of the room row, the persona the seventh opponent
{ ticks 30; click 620 22; ticks 3; click 509 513; ticks 3; click 509 239; ticks 3; click 180 128; ticks 300; } > "$TMP/pk-lobby.jsonl"
gd "$TMP/pk2" script "$TMP/pk-lobby.jsonl" --seed $SEED --data "$D" --fresh --set trace=yes
verdict "packages: the new room and persona can be chosen in the lobby by clicking their cards" \
  $(clean "$TMP/pk2" && has "$TMP/pk2.out" '^app: match-start id=m-2 game=backgammon room=loft opponent=guest ' && echo 0 || echo 1) "$(grep match-start "$TMP/pk2.out" | tail -1) $(why "$TMP/pk2")"
after=$(sha)
verdict "packages: the host binary is byte for byte the same before and after (sha256 ${before:0:16}...)" $([ "$before" = "$after" ] && echo 0 || echo 1)
fi

# ---------------------------------------------------------------------------------
int_pass=$pass; int_fail=$fail; int_known=$nknown
sec_status=0
if want security; then
  echo "== security: tests/security/run.sh"
  GD_TEST_TMP="$TMP/security" bash "$ROOT/tests/security/run.sh"; sec_status=$?
fi
printf 'RESULT integration: %d passed, %d failed, %d known limitation(s)\n' "$int_pass" "$int_fail" "$int_known"
[ "${GD_TEST_TMP_OWNED:-0}" = 1 ] && [ "$fail" -eq 0 ] && [ $sec_status -eq 0 ] && rm -rf "$TMP"
[ "$fail" -eq 0 ] && [ $sec_status -eq 0 ]
