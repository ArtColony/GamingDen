#!/bin/sh
# site/shots/make.sh: capture the real application, headless, for the site and gallery.
#
#   site/shots/make.sh            (also run by: scripts/build-site.sh --shots)
#
# Every picture is the composite `gdhost shot` writes after feeding an event script to
# the real app.ps: same interpreter, same packages, same paint code as the window. The
# headless modes are deterministic and use the host's FAKE inference adapter and silent
# speech timing (host/README.md), so a typed message is answered "Fake reply xxxxxxxx."
# Nothing is read from or written to the user's data directory: each capture gets a
# scratch --data directory or none.
#
# Event scripts: the first lines of tests/app/play.jsonl and tests/app/chat.jsonl (read,
# never edited) plus the few events in site/shots/*.jsonl. Coordinates are stage units,
# y up. Output: gallery/site/NAME.png at 2560x1600 and site/assets/shots/NAME.png at
# 1280x800.
set -eu
cd "$(dirname "$0")/../.."
GDHOST="${GDHOST:-host/target/release/gdhost}"
PATH="${FFMPEG_DIR:-/opt/homebrew/bin}:$PATH"; export PATH
[ -x "$GDHOST" ] || cargo build --release --manifest-path host/Cargo.toml
OUT=gallery/site
WEB=site/assets/shots
TMP=$(mktemp -d "${TMPDIR:-/tmp}/gd-shots.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT" "$WEB"

ticks() { i=0; while [ "$i" -lt "$1" ]; do echo '{"Name": "Tick", "ticks": 1}'; i=$((i+1)); done; }
click() { printf '{"Name": "Down", "X": %s, "Y": %s, "Button": 0}\n{"Name": "Up", "X": %s, "Y": %s, "Button": 0}\n' "$1" "$2" "$1" "$2"; }

shot() { # name script [extra gdhost args...]
  name=$1; script=$2; shift 2
  "$GDHOST" shot --root . --scale 2 --script "$script" --out "$OUT/$name.png" "$@" 2>"$TMP/$name.log" || {
    echo "FAIL $name"; cat "$TMP/$name.log"; exit 1; }
  if command -v ffmpeg >/dev/null 2>&1; then
    ffmpeg -loglevel error -y -i "$OUT/$name.png" -vf scale=1280:-1:flags=lanczos "$WEB/$name.png"
  else
    sips -Z 1280 "$OUT/$name.png" --out "$WEB/$name.png" >/dev/null
  fi
  echo "ok   $name"
}

# 1. The Den as it opens: room, board set up, the Professor greets a new face.
ticks 75 > "$TMP/open.jsonl"
shot den-opening "$TMP/open.jsonl"

# 2. First turn, a checker chosen from the keyboard (Tab): dice on the board, the legal
#    destinations highlighted.
head -156 tests/app/play.jsonl > "$TMP/pick.jsonl"
shot den-move-highlight "$TMP/pick.jsonl"

# 3. Mid-game, several turns in, both sides have moved.
head -1010 tests/app/play.jsonl > "$TMP/mid.jsonl"
shot den-midgame "$TMP/mid.jsonl"

# 4. Conversation: the typed message of tests/app/chat.jsonl and the (fake adapter) reply.
shot den-conversation tests/app/chat.jsonl

# 5. The lobby: rooms, games, opponents.
{ ticks 75; click 619 22; ticks 6; } > "$TMP/lobby.jsonl"
shot lobby "$TMP/lobby.jsonl"

# 6. The Terrace: choose the room in the lobby, press Play.
{ ticks 75; click 619 22; ticks 4; cat site/shots/terrace.jsonl; ticks 110; } > "$TMP/terrace.jsonl"
shot terrace-opening "$TMP/terrace.jsonl"
{ cat "$TMP/terrace.jsonl"; sed -n '151,420p' tests/app/play.jsonl; } > "$TMP/terrace2.jsonl"
shot terrace-midgame "$TMP/terrace2.jsonl"

# 7. Save, end the process, start again: the restored session. The first process plays
#    and talks (chat.jsonl) and stores its snapshot; the second is a new process on the
#    same data directory with only a few ticks of input.
DATA="$TMP/data"; mkdir -p "$DATA"
"$GDHOST" script tests/app/chat.jsonl --root . --data "$DATA" --save-at-end >"$TMP/save.log" 2>&1
ticks 75 > "$TMP/resume.jsonl"
shot den-restored "$TMP/resume.jsonl" --data "$DATA"
"$GDHOST" memory list --data "$DATA" > "$OUT/den-restored-memory.txt" 2>/dev/null || true

# 9. Installing a package without rebuilding the host. A copy of personas/pip with a new
#    id and name is placed in a scratch USER package directory (DATA/packages/personas/),
#    the unchanged gdhost binary is started on it, and the new character is chosen in the
#    lobby (seventh opponent card) and played against.
INST="$TMP/inst"; mkdir -p "$INST/packages/personas"
cp -R personas/pip "$INST/packages/personas/courier"
sed -i.bak 's/^id = "pip"/id = "courier"/; s/^name = "Pip"/name = "Pip the Second"/' "$INST/packages/personas/courier/manifest.toml"
sed -i.bak 's|/id /pip  /name (Pip)|/id /courier  /name (Pip the Second)|' "$INST/packages/personas/courier/persona.ps"
rm -f "$INST"/packages/personas/courier/*.bak
"$GDHOST" catalog --root . --data "$INST" > "$OUT/installed-catalog.txt"
grep -q '^courier' "$OUT/installed-catalog.txt" || { echo "FAIL installed persona not in the catalog"; exit 1; }
{ ticks 75; click 619 22; ticks 4; click 509 239; ticks 3; } > "$TMP/inst1.jsonl"
shot installed-lobby "$TMP/inst1.jsonl" --data "$INST"
{ cat "$TMP/inst1.jsonl"; click 184 128; ticks 110; } > "$TMP/inst2.jsonl"
shot installed-match "$TMP/inst2.jsonl" --data "$INST"
grep -q 'match-start.*opponent=courier' "$TMP/installed-match.log" || { echo "FAIL the installed persona did not start a match"; exit 1; }

# 10. The second and third games through the same application shell: chosen in the lobby
#     (game cards at x 337 and 509, y 413), then a few turns from the keyboard (Tab picks
#     something playable, Space plays it) with time for the other seats to answer.
key() { printf '{"Name": "Key", "Key": "%s"}\n' "$1"; }
game() { # card-x turns
  ticks 75; click 619 22; ticks 4; click "$1" 413; ticks 3; click 184 128; ticks 200
  n=0; while [ "$n" -lt "$2" ]; do key Tab; ticks 1; key Space; ticks 70; n=$((n+1)); done
}
game 337 6 > "$TMP/checkers.jsonl"
shot app-checkers "$TMP/checkers.jsonl"
grep -q 'match-start.*game=checkers' "$TMP/app-checkers.log" || { echo "FAIL checkers did not start"; exit 1; }
game 509 5 > "$TMP/dominoes.jsonl"
shot app-dominoes "$TMP/dominoes.jsonl"
grep -q 'match-start.*game=dominoes.*seats=4' "$TMP/app-dominoes.log" || { echo "FAIL dominoes did not start with four seats"; exit 1; }

# 8. Portraits of the cast for the Characters page: each avatar package drawn by its own
#    code (the command of scripts/gallery-characters.sh), 360 px, transparent ground.
PSCAT="${PSCAT:-.tools/bin/pscat}"
mkdir -p site/assets/cast
for pair in professor:professor sophia:sophia pekoe:pekoe pip:companion vesper:concierge orbit:machine; do
  persona=${pair%%:*}; avatar=${pair##*:}
  printf '<< /PageSize [360 360] >> setpagedevice (cast/%s/load.ps) run
Avatar begin 0 0 360 360 /%s /auto << /expression /happy /intensity .55 /gx -.25 /transparent true >> draw end showpage\n' "$avatar" "$avatar" |
    "$PSCAT" --read-root . --transparent --png "site/assets/cast/$persona.png" - 2>&1 | { grep -v '^pscat: wrote' || true; }
done
echo "ok   portraits"

ls -l "$OUT"
