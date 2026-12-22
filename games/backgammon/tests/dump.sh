#!/usr/bin/env bash
# Print the canonical maximal-turn results for a position file (DIFF-FORMAT.md).
# Usage, from anywhere: games/backgammon/tests/dump.sh PATH/TO/positions.ps
# The path is relative to the repository root (or absolute inside it).
set -euo pipefail
root="$(cd "$(dirname "$0")/../../.." && pwd)"
[ $# -eq 1 ] || { echo "usage: $0 positions.ps" >&2; exit 2; }
cd "$root"
exec "${PSCAT:-.tools/bin/pscat}" --read-root . --headless \
  --call bkgdump --define "positions=$1" games/backgammon/tests/dump.ps
