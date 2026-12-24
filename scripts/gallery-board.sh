#!/bin/sh
# scripts/gallery-board.sh: render the board and room gallery with the real code.
# Run from anywhere; writes gallery/*.png (1280 x 800). Fails if a demo page reports a
# failure, if an animation's final picture differs from /sync of the same observation,
# or if a paint leaves an error.
#
#   PSCAT=path/to/pscat scripts/gallery-board.sh
set -eu
cd "$(dirname "$0")/.."
PSCAT="${PSCAT:-.tools/bin/pscat}"
OUT=gallery
TMP="${TMPDIR:-/tmp}/gd-gallery-$$"
mkdir -p "$OUT" "$TMP"
trap 'rm -rf "$TMP"' EXIT
fail=0

# render NAME.png 'postscript prologue' page.ps
render() {
  out="$1"; pre="$2"; page="$3"
  log="$TMP/log.txt"
  if ! printf '%s (%s) run\n' "$pre" "$page" | "$PSCAT" --read-root . --no-meta --png "$out" - >"$log" 2>&1; then
    echo "FAIL $out: pscat exited with an error"; cat "$log"; fail=1; return
  fi
  if grep -q -e 'FAIL' -e 'Error' "$log"; then echo "FAIL $out"; cat "$log"; fail=1; return; fi
  grep '^perf:' "$log" >>"$TMP/perf.txt" || true
  echo "ok   $out  ($(grep -e '^demo:' -e '^room:' "$log" | tr '\n' ' '))"
}

BOARD=games/backgammon/tests/board_demo.ps
ROOM=rooms/den/tests/room_demo.ps

# the board in each theme (in the den; the seaside board on the terrace as well)
for theme in walnut midnight seaside; do
  render "$OUT/board-$theme.png" "/DemoTheme /$theme def /DemoScene /sync def" "$BOARD"
done
render "$OUT/board-seaside-terrace.png" "/DemoTheme /seaside def /DemoRoom (terrace) def /DemoScene /keys def" "$BOARD"
render "$OUT/board-drag.png" "/DemoScene /drag def" "$BOARD"
render "$OUT/board-dice.png" "/DemoScene /dice def" "$BOARD"
render "$OUT/board-hit.png" "/DemoScene /moved-hit def" "$BOARD"
render "$OUT/board-double.png" "/DemoTheme /midnight def /DemoScene /double def" "$BOARD"
render "$OUT/board-win.png" "/DemoScene /win def" "$BOARD"
render "$OUT/board-win-bar.png" "/DemoScene /won-bar def" "$BOARD"
render "$OUT/board-bearoff.png" "/DemoTheme /seaside def /DemoRoom (terrace) def /DemoScene /bearoff def" "$BOARD"
render "$OUT/board-seat1.png" "/DemoSeat 1 def /DemoScene /roll def" "$BOARD"

# the rooms alone, and the den's layout boxes
render "$OUT/room-den.png" "/DemoRoom (den) def" "$ROOM"
render "$OUT/room-terrace.png" "/DemoRoom (terrace) def" "$ROOM"
render "$OUT/room-den-layout.png" "/DemoRoom (den) def /DemoLayout true def" "$ROOM"
render "$OUT/room-terrace-layout.png" "/DemoRoom (terrace) def /DemoLayout true def" "$ROOM"

# checks that leave no picture in the gallery
for scene in dropped keys-submit roll-click button-away unknown detach moved-mid double-mid won perf; do
  render "$TMP/$scene.png" "/DemoScene /$scene def" "$BOARD"
done
render "$TMP/spectator.png" "/DemoSeat null def /DemoScene /spectator def" "$BOARD"
render "$TMP/seat1-drop.png" "/DemoSeat 1 def /DemoScene /seat1-drop def" "$BOARD"
render "$OUT/board-live.png" "/DemoScene /live def" "$BOARD"

# same PNG, byte for byte
same() {
  if cmp -s "$1" "$2"; then echo "ok   $3"; else echo "FAIL $3"; fail=1; fi
}
for ev in rolled opening moved hit undone undone-hit no-move doubled taken dropped game-won bear-off; do
  render "$TMP/fin-$ev.png" "/DemoFinal /$ev def /DemoScene /final def" "$BOARD"
  render "$TMP/syn-$ev.png" "/DemoFinal /$ev def /DemoScene /final-sync def" "$BOARD"
  same "$TMP/fin-$ev.png" "$TMP/syn-$ev.png" "after /$ev the picture is that of /sync"
done
render "$TMP/illegal.png" "/DemoScene /illegal-drop def" "$BOARD"
render "$TMP/plain.png" "/DemoScene /sync def" "$BOARD"
same "$TMP/illegal.png" "$TMP/plain.png" "after an illegal drop the picture is that of /sync"
cat "$TMP/perf.txt" 2>/dev/null || true
exit $fail
