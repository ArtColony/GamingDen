#!/bin/sh
# tests/actor/run.sh: run the actor tests headless. Exit 0 when every test prints
# RESULT: PASS and no FAIL line or PostScript error.
cd "$(dirname "$0")/../.." || exit 2
PSCAT="${PSCAT:-.tools/bin/pscat}"
status=0
for t in determinism idle cues speech quartet personas; do
  out=$("$PSCAT" --read-root . --headless "tests/actor/$t.ps" 2>&1); code=$?
  if [ $code -eq 0 ] && printf '%s\n' "$out" | grep -q '^RESULT: PASS$' \
     && ! printf '%s\n' "$out" | grep -q -e '^FAIL ' -e 'Error:'; then
    printf 'ok    %s (%s checks)\n' "$t" "$(printf '%s\n' "$out" | grep -c '^PASS ')"
  else
    status=1
    printf 'FAIL  %s (exit %s)\n' "$t" "$code"
    printf '%s\n' "$out" | grep -v '^PASS ' | sed 's/^/      /'
  fi
done
if [ "$1" = "--bench" ]; then "$PSCAT" --read-root . --headless tests/actor/bench.ps; fi
[ $status -eq 0 ] && echo "RESULT: PASS" || echo "RESULT: FAIL"
exit $status
