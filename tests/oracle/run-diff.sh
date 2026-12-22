#!/bin/sh
# Differential test: PostScript backgammon rules vs. the Python oracle.
#
# Runs the PostScript dump (games/backgammon/tests/dump.sh, or failing that
# pscat --call bkgdump on dump.ps; see games/backgammon/tests/DIFF-FORMAT.md) over
# tests/oracle/positions.ps and compares it, by position id, with
# tests/oracle/expected.txt. Prints the number of positions compared and the
# first 10 mismatching ids with both outputs. Exits nonzero on any mismatch,
# on a missing or extra id, or when the interpreter fails.
#
# Usage: tests/oracle/run-diff.sh [positions.ps [expected.txt]]
#   PS_OUT=file   keep the PostScript output there (default: a temp file)

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root" || exit 2

positions=${1:-tests/oracle/positions.ps}
expected=${2:-tests/oracle/expected.txt}
dump=games/backgammon/tests/dump.ps

for f in "$positions" "$expected" "$dump" .tools/bin/pscat; do
  if [ ! -e "$f" ]; then
    echo "run-diff: missing $f" >&2
    exit 2
  fi
done

tmp=$(mktemp -d "${TMPDIR:-/tmp}/bkg-diff.XXXXXX") || exit 2
trap 'rm -rf "$tmp"' EXIT
out=${PS_OUT:-$tmp/out-ps.txt}

# dump.sh is the documented entry point (it knows the --call name); the direct
# pscat invocation is the fallback if the wrapper is absent.
if [ -x games/backgammon/tests/dump.sh ]; then
  games/backgammon/tests/dump.sh "$positions" > "$out" 2> "$tmp/err.txt"
else
  .tools/bin/pscat --read-root . --headless \
    --call bkgdump --define positions="$positions" \
    "$dump" > "$out" 2> "$tmp/err.txt"
fi
status=$?
if [ $status -ne 0 ] || [ -s "$tmp/err.txt" ]; then
  echo "run-diff: pscat exit status $status; stderr (first 20 lines):"
  head -20 "$tmp/err.txt"
fi

python3 "$here/compare.py" "$expected" "$out"
cmp_status=$?

if [ $status -ne 0 ]; then
  echo "run-diff: FAIL (interpreter exit status $status)"
  exit 1
fi
exit $cmp_status
