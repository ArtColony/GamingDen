#!/bin/sh
# tests/social/run.sh: the social layer's tests, headless. Run from anywhere.
# Exit 0 when every file ends with "RESULT: PASS" and prints no FAIL line.
cd "$(dirname "$0")/../.." || exit 2
PSCAT="${PSCAT:-.tools/bin/pscat}"
status=0
for t in characters memory prompt lines greet floor budget services policy integration room room_loss room_random room_standin room_character; do
  out=$("$PSCAT" --read-root . --headless "tests/social/${t}_test.ps" 2>&1); code=$?
  pass=$(printf '%s\n' "$out" | grep -c '^PASS ')
  if [ $code -eq 0 ] && printf '%s\n' "$out" | grep -q '^RESULT: PASS$' && ! printf '%s\n' "$out" | grep -q '^FAIL '; then
    echo "ok    ${t}_test.ps (${pass} checks)"
  else
    echo "FAIL  ${t}_test.ps (exit $code)"
    printf '%s\n' "$out" | grep -v '^PASS ' | sed 's/^/      /'
    status=1
  fi
done
# rooms once more on the real host: SQLite, one process after another
out=$(bash tests/social/room_host.sh 2>&1); code=$?
if [ $code -eq 0 ]; then
  echo "ok    room_host.sh ($(printf '%s\n' "$out" | grep -c '^PASS ') checks)"
else
  echo "FAIL  room_host.sh (exit $code)"
  printf '%s\n' "$out" | grep -v '^PASS ' | sed 's/^/      /'
  status=1
fi
if [ "${1:-}" = "--bench" ]; then
  "$PSCAT" --read-root . --headless tests/social/bench.ps 2>&1 | grep -v '^PASS '
fi
if [ $status -eq 0 ]; then echo "RESULT: PASS"; else echo "RESULT: FAIL"; fi
exit $status
