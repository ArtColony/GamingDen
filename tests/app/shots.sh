#!/usr/bin/env bash
# tests/app/shots.sh: actual screenshots of the application into gallery/app/ (1280x800).
# Headless and deterministic (gdhost shot, fake services, fixed seed). Look at them after a
# change to app.ps, sdk/ui.ps, a room or a board: they are the visual check of docs/qa-report.md.
set -u
. "$(dirname "$0")/../lib.sh"
OUT="$ROOT/gallery/app"; mkdir -p "$OUT"
shot() { # NAME SCRIPT ARGS...
  local name="$1" script="$2"; shift 2
  "$G" shot --out "$OUT/$name.png" --script "$script" --root "$ROOT" --seed 7 --scale 1 "$@" >"$TMP/$name.log" 2>&1 \
    && echo "wrote gallery/app/$name.png" || { echo "FAILED $name: $(tail -2 "$TMP/$name.log")"; fail=$((fail+1)); }
}
BOT="--set seat0=bot"
{ ticks 60; click 620 22; ticks 5; click 337 513; ticks 3; click 165 239; ticks 3; } > "$TMP/lobby.jsonl"
shot lobby-open "$TMP/lobby.jsonl"
shot terrace-seaside "$ROOT/tests/app/lobby-terrace.jsonl"
{ ticks 1500; click 1000 30; typed "Professor, I live in Camelot. Any hint for me?"; key Return; ticks 200; } > "$TMP/den-chat.jsonl"
shot den-midgame-chat "$TMP/den-chat.jsonl" $BOT
ticks 2960 > "$TMP/half.jsonl"; ticks 90 > "$TMP/t90.jsonl"; rm -rf "$TMP/shot-data"
"$G" script "$TMP/half.jsonl" --root "$ROOT" --seed 7 --data "$TMP/shot-data" $BOT --save-at-end >/dev/null 2>&1
shot den-saved-at-2960 "$TMP/half.jsonl" $BOT
shot den-restored "$TMP/t90.jsonl" $BOT --data "$TMP/shot-data"
ticks 6345 > "$TMP/gamewon.jsonl";  shot den-game-won "$TMP/gamewon.jsonl" $BOT
ticks 16900 > "$TMP/matchover.jsonl"; shot den-match-over "$TMP/matchover.jsonl" $BOT
ticks 1200 > "$TMP/t1200.jsonl"
shot den-four-avatars "$TMP/t1200.jsonl" $BOT --set extras=pip,vesper
for g in $("$G" catalog --root "$ROOT" 2>/dev/null | awk -F'\t' '$2=="game" && $1!="backgammon" {print $1}'); do
  shot "den-$g" "$TMP/t1200.jsonl" $BOT --set game=$g --set extras=pip
done
[ "$fail" -eq 0 ]
