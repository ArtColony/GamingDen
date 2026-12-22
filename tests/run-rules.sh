#!/usr/bin/env bash
# tests/run-rules.sh: run every headless rules and SDK test.
#   sdk/tests/test-*.ps and games/*/tests/test-*.ps, each with
#   .tools/bin/pscat --read-root . --headless FILE
# A file passes when pscat exits 0 and its last line starts with `PASS`.
# Also checks the differential-test hook against its recorded sample output.
# Usage: tests/run-rules.sh [-v] [FILE...]      (-v prints every test line)
# Exit status: 0 when everything passed, 1 otherwise.
set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 1
pscat="${PSCAT:-.tools/bin/pscat}"
verbose=0
if [ "${1:-}" = "-v" ]; then verbose=1; shift; fi

shopt -s nullglob
if [ $# -gt 0 ]; then files=("$@"); else files=(sdk/tests/test-*.ps games/*/tests/test-*.ps); fi
if [ ${#files[@]} -eq 0 ]; then echo "run-rules: no test files found"; exit 1; fi

fail=0; total=0
for f in "${files[@]}"; do
  total=$((total + 1))
  out="$("$pscat" --read-root . --headless --max-time 300 "$f" 2>&1)"; status=$?
  last="$(printf '%s\n' "$out" | grep -E '^(PASS|FAIL) ' | tail -1)"
  if [ $status -eq 0 ] && [[ "$last" == PASS* ]] && ! printf '%s\n' "$out" | grep -q '^RESULT: FAIL'; then
    printf 'ok    %-46s %s\n' "$f" "$last"
    [ $verbose -eq 1 ] && printf '%s\n' "$out" | sed 's/^/      /'
  else
    fail=$((fail + 1))
    printf 'FAIL  %-46s %s (exit %d)\n' "$f" "${last:-no summary line}" "$status"
    printf '%s\n' "$out" | grep -v '^  ok ' | sed 's/^/      /'
  fi
done

# The differential hook must still print its recorded sample output.
for sample in games/*/tests/data/*.expected.txt; do
  src="${sample%.expected.txt}.ps"
  dump="$(dirname "$(dirname "$sample")")/dump.sh"
  [ -x "$dump" ] && [ -f "$src" ] || continue
  total=$((total + 1))
  if "$dump" "$src" 2>&1 | cmp -s - "$sample"; then
    printf 'ok    %-46s %s\n' "$src" "dump matches the recorded output"
  else
    fail=$((fail + 1))
    printf 'FAIL  %-46s %s\n' "$src" "dump differs from $sample"
  fi
done

if [ $fail -eq 0 ]; then
  echo "RESULT: PASS ($total of $total)"
else
  echo "RESULT: FAIL ($fail of $total failed)"
  exit 1
fi
