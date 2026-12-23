#!/usr/bin/env bash
# tests/app/perf.sh: the measurements of docs/performance.md, as Markdown tables on stdout.
#   bash tests/app/perf.sh            frame cost by avatars, activity and scale; worst case; room paint
#   bash tests/app/perf.sh soak       memory over 60 000 ticks of back-to-back bot matches
# Uses `gdhost bench` (paints after every tick; fake services; fixed seed). Not pass/fail.
set -u
. "$(dirname "$0")/../lib.sh"
TICKS=${PERF_TICKS:-900}
field() { echo "$1" | sed -nE "s/.*$2.*/\1/p" | head -1; }
row() { # LABEL ARGS...   one bench run, one table row
  local label="$1"; shift
  local out; out="$("$G" bench --root "$ROOT" --seed 7 "$@" 2>&1)"
  local head steady first
  head="$(echo "$out" | grep '^bench:')"; steady="$(echo "$out" | grep '^steady:')"; first="$(echo "$out" | grep '^first frame:')"
  printf '| %s | %s | %s / %s | %s / %s (%s) | %s / %s (%s) | %s (%s) | %s | %s | %s | %s | %s |\n' "$label" \
    "$(field "$head" ', ([0-9.]+) ms per tick wall')" \
    "$(field "$steady" 'dispatch avg ([0-9.]+) ms')" "$(field "$steady" 'dispatch avg [0-9.]+ ms max ([0-9.]+) ms')" \
    "$(field "$steady" 'paint actors avg ([0-9.]+) ms')" "$(field "$steady" 'paint actors avg [0-9.]+ ms max ([0-9.]+) ms')" "$(field "$steady" 'paint actors [^|]*\(n=([0-9]+)\)')" \
    "$(field "$steady" 'paint board avg ([0-9.]+) ms')" "$(field "$steady" 'paint board avg [0-9.]+ ms max ([0-9.]+) ms')" "$(field "$steady" 'paint board avg [^|]*\(n=([0-9]+)\)')" \
    "$(field "$steady" 'paint ui avg ([0-9.]+) ms')" "$(field "$steady" 'paint ui [^|]*\(n=([0-9]+)\)')" \
    "$(field "$steady" 'composite avg ([0-9.]+) ms')" "$(field "$steady" 'frames ([0-9]+)')" \
    "$(field "$first" 'paint room avg ([0-9.]+) ms')" "$(field "$steady" 'rss ([0-9.]+) MiB')" "$(echo "$out" | grep '^errors:' | sed 's/errors: //')"
}
HDR='| Scenario | wall ms/tick | dispatch avg / max | paint actors avg / max (n) | paint board avg / max (n) | paint ui avg (n) | composite avg | frames | room paint (once) | RSS MiB | errors |
|---|---|---|---|---|---|---|---|---|---|---|'
# conversation: the human asks for a hint; without inference the opponent answers with a long
# authored coaching line (about 9 s of speech at the fake adapter's 60 ms a character), and
# the bench window is those 9 s. The board is still (it is the human's turn).
{ ticks 400; click 1000 30; typed "Professor any hint for me?"; key Return; } > "$TMP/talk.jsonl"
avatars() { case $1 in 1) echo "--set solo=yes";; 2) echo "";; 3) echo "--set extras=pip";; 4) echo "--set extras=pip,vesper";; esac; }

if [ "${1:-}" = soak ]; then
  echo "### Memory over a long run (back-to-back bot matches, rematch=yes, two avatars)"
  echo; echo '| Run | ticks | matches finished | max RSS MiB | wall s |'; echo '|---|---|---|---|---|'
  for n in 2000 30000 60000; do
    ticks $n > "$TMP/soak.jsonl"
    /usr/bin/time -l "$G" script "$TMP/soak.jsonl" --root "$ROOT" --seed 7 --set seat0=bot --set rematch=yes >"$TMP/soak.out" 2>"$TMP/soak.err"
    printf '| script, no painting | %s | %s | %s | %s |\n' $n "$(grep -c '^app: match-over' "$TMP/soak.out")" \
      "$(awk '/maximum resident set size/ {printf "%.1f", $1/1048576}' "$TMP/soak.err")" "$(awk '/ real / {print $1}' "$TMP/soak.err")"
  done
  for n in 2000 15000 30000; do
    out="$("$G" bench --root "$ROOT" --seed 7 --scale 1 --ticks $n --set seat0=bot --set rematch=yes 2>&1)"
    printf '| bench, painting every tick at 1x | %s | %s | %s | %s |\n' $n "$(echo "$out" | grep -c 'app: match-over')" \
      "$(echo "$out" | grep '^steady:' | sed -nE 's/.*rss ([0-9.]+) MiB.*/\1/p')" "$(echo "$out" | grep '^bench:' | sed -nE 's/.* ([0-9.]+) ms per tick wall.*/\1/p' | awk -v n=$n '{printf "%.0f", $1*n/1000}')"
  done
  exit 0
fi

for scale in 1 2; do
  echo; echo "### Scale $scale ($((1280 * scale)) x $((800 * scale)) px), $TICKS ticks"; echo; echo "$HDR"
  for n in 1 2 3 4; do
    row "$n avatar(s), idle (no match)" --scale $scale --ticks $TICKS --set autoplay=no $(avatars $n)
    row "$n avatar(s), bot match" --scale $scale --ticks $TICKS --set seat0=bot $(avatars $n)
    row "$n avatar(s), a character speaking (board still)" --scale $scale --ticks 270 --script "$TMP/talk.jsonl" --deny inference $(avatars $n)
  done
done
echo; echo "### Worst case: every layer repainted every tick (--full), bot match, $TICKS ticks"; echo; echo "$HDR"
for scale in 1 2; do for n in 2 4; do
  row "$n avatars, scale $scale, --full" --scale $scale --ticks $TICKS --full --set seat0=bot $(avatars $n)
done; done
