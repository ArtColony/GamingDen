#!/bin/sh
# games/checkers/tests/gallery.sh: render the checkers gallery with the real code and
# check the presentation. Run from anywhere; writes gallery/checkers-*.png (1280 x 800).
# Fails if a demo page reports a failure, if an animation's final picture differs from
# /sync of the same observation, or if a paint leaves an error.
#
#   PSCAT=path/to/pscat games/checkers/tests/gallery.sh
set -eu
cd "$(dirname "$0")/../../.."
PSCAT="${PSCAT:-.tools/bin/pscat}"
OUT=gallery
TMP="${TMPDIR:-/tmp}/gd-checkers-gallery-$$"
mkdir -p "$OUT" "$TMP"
trap 'rm -rf "$TMP"' EXIT
fail=0
PAGE=games/checkers/tests/board_demo.ps

# render NAME.png 'postscript prologue'
render() {
  out="$1"; pre="$2"
  log="$TMP/log.txt"
  if ! printf '%s (%s) run\n' "$pre" "$PAGE" | "$PSCAT" --read-root . --no-meta --png "$out" - >"$log" 2>&1; then
    echo "FAIL $out: pscat exited with an error"; cat "$log"; fail=1; return
  fi
  if grep -q -e 'FAIL' -e 'Error' "$log"; then echo "FAIL $out"; cat "$log"; fail=1; return; fi
  if ! grep -q '^demo: ok' "$log"; then echo "FAIL $out: the page did not finish"; cat "$log"; fail=1; return; fi
  grep -e '^perf:' -e '^live:' "$log" >>"$TMP/notes.txt" || true
  echo "ok   $out  ($(grep -e '^demo:' "$log" | tr '\n' ' '))"
}

# the board in each theme: walnut in the den, seaside on the terrace
render "$OUT/checkers-walnut.png" "/DemoTheme /walnut def /DemoRoom (den) def /DemoScene /select def"
render "$OUT/checkers-seaside.png" "/DemoTheme /seaside def /DemoRoom (terrace) def /DemoScene /keys def"
render "$OUT/checkers-midnight.png" "/DemoTheme /midnight def /DemoRoom (den) def /DemoScene /sync def"
render "$OUT/checkers-jump.png" "/DemoScene /jump def"
render "$OUT/checkers-crown.png" "/DemoTheme /seaside def /DemoRoom (terrace) def /DemoScene /crown def"
render "$OUT/checkers-drag.png" "/DemoScene /drag def"
render "$OUT/checkers-win.png" "/DemoScene /win def"
render "$OUT/checkers-seat1.png" "/DemoSeat 1 def /DemoTheme /midnight def /DemoScene /seat1 def"
render "$OUT/checkers-live.png" "/DemoScene /live def"

# checks that leave no picture in the gallery
for scene in sync dropped click-click illegal-drop keys-submit multi won draw unknown detach perf; do
  render "$TMP/$scene.png" "/DemoScene /$scene def"
done
render "$TMP/spectator.png" "/DemoSeat null def /DemoScene /spectator def"
render "$TMP/spectator-live.png" "/DemoSeat null def /DemoScene /live def /DemoLiveSteps 60 def"
render "$TMP/seat1-live.png" "/DemoSeat 1 def /DemoScene /live def"

# an animation run to its end is the same PNG, byte for byte, as /sync of the observation
for final in moved king-moved jump crowned game-won game-drawn; do
  for seat in 0 1 null; do
    render "$TMP/f-$final-$seat.png" "/DemoSeat $seat def /DemoFinal /$final def /DemoScene /final def"
    render "$TMP/s-$final-$seat.png" "/DemoSeat $seat def /DemoFinal /$final def /DemoScene /final-sync def"
    if cmp -s "$TMP/f-$final-$seat.png" "$TMP/s-$final-$seat.png"; then
      echo "ok   final picture of /$final (seat $seat) equals /sync"
    else
      echo "FAIL final picture of /$final (seat $seat) differs from /sync"; fail=1
    fi
  done
done

[ -f "$TMP/notes.txt" ] && cat "$TMP/notes.txt"
if [ $fail -eq 0 ]; then echo "RESULT: PASS"; else echo "RESULT: FAIL"; exit 1; fi
