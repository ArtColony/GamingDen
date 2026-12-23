#!/bin/sh
# scripts/films.sh: render the psanim films of films/*.ps with the RELEASED psanim CLI.
#
#   scripts/films.sh            # check and render every film
#   scripts/films.sh room       # only films/room.ps
#
# For each film NAME it writes, into gallery/films/ and a copy into site/assets/films/:
#   NAME.mp4          H.264, 960 px wide (the films are authored at 1280 stage units)
#   NAME-poster.png   one frame, as `psanim frame` would write it
#   NAME-sheet.png    a contact sheet of 8 frames
# The films load the real packages from the repository, so psanim gets it as a read
# root. A film that fails `psanim check` is not rendered and the script exits 1.
#
#   PSANIM=path/to/psanim  FFMPEG_DIR=/opt/homebrew/bin  scripts/films.sh
set -eu
cd "$(dirname "$0")/.."
PSANIM="${PSANIM:-.tools/bin/psanim}"
PATH="${FFMPEG_DIR:-/opt/homebrew/bin}:$PATH"; export PATH
OUT=gallery/films
SITE=site/assets/films
mkdir -p "$OUT" "$SITE"

want=$("$PSANIM" --version)
case "$want" in
  "psanim 0.3.0") ;;
  *) echo "films.sh: expected the released psanim 0.3.0, found '$want'" >&2; exit 1 ;;
esac

# name  poster-time
films="pitch:28 dice-and-moves:6.2 actors:7.6 room:13.6 transition:5.5"
fail=0
for entry in $films; do
  name=${entry%%:*}; at=${entry##*:}
  if [ $# -gt 0 ] && [ "$1" != "$name" ]; then continue; fi
  src="films/$name.ps"
  if ! "$PSANIM" check --read-root . "$src" >"$OUT/$name.check.txt" 2>&1; then
    echo "FAIL $name: psanim check"; cat "$OUT/$name.check.txt"; fail=1; continue
  fi
  if ! grep -q 'ok: no problems found' "$OUT/$name.check.txt"; then
    echo "WARN $name: psanim check reported:"; grep -e 'warning' -e 'error' "$OUT/$name.check.txt" || true
  fi
  "$PSANIM" render --read-root . "$src" -q --width 960 --crf 23 \
      --poster "$OUT/$name-poster.png" --poster-at "$at" \
      --contact-sheet "$OUT/$name-sheet.png" --count 8 --cols 4 \
      -o "$OUT/$name.mp4"
  cp "$OUT/$name.mp4" "$OUT/$name-poster.png" "$OUT/$name-sheet.png" "$SITE/"
  echo "ok   $name  $(du -h "$OUT/$name.mp4" | cut -f1)  $(sed -n 1p "$OUT/$name.check.txt")"
done
exit $fail
