#!/usr/bin/env bash
# tests/run-all.sh: every test suite of the repository, one after another, with a summary
# table. Exit status 0 only when every selected suite passed.
#
#   bash tests/run-all.sh                 everything
#   bash tests/run-all.sh --quick         skip the slow ones (host cargo tests, oracle differential)
#   bash tests/run-all.sh rules social    only the named suites (names: the first column of the table)
#
# A suite whose entry point is not in the tree is reported as ABSENT and fails the run, and an
# unknown suite name is an error: CI depends on both, or a lost suite would read as passing.
# Full output of each suite is kept in $GD_TEST_TMP/run-all/<name>.log (default: a temp dir,
# printed at the end). Needs `bash scripts/setup.sh` to have been run (pscat in .tools/, gdhost built).
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT" || exit 2
PSCAT="${PSCAT:-$ROOT/.tools/bin/pscat}"; G="${GDHOST:-$ROOT/host/target/release/gdhost}"
LOGS="${GD_TEST_TMP:-$(mktemp -d "${TMPDIR:-/tmp}/gd-run-all.XXXXXX")}/run-all"; mkdir -p "$LOGS"
quick=0; only=()
for a in "$@"; do case "$a" in --quick) quick=1;; *) only+=("$a");; esac; done
known=" rules oracle kernel ui actor social personas rooms host integration security contracts "
for s in ${only[@]+"${only[@]}"}; do case "$s" in *[!a-z]*|"") ok=0;; *) case "$known" in *" $s "*) ok=1;; *) ok=0;; esac;; esac
  [ $ok -eq 1 ] || { echo "run-all: unknown suite '$s' (known:$known)" >&2; exit 2; }; done
selected() { [ ${#only[@]} -eq 0 ] && return 0; local s; for s in "${only[@]}"; do [ "$s" = "$1" ] && return 0; done; return 1; }

names=(); results=(); details=(); times=(); failed=0
record() { names+=("$1"); results+=("$2"); details+=("$3"); times+=("$4"); case "$2" in FAIL|ABSENT) failed=1;; esac; printf '%-6s %-12s %s (%ss)\n' "$2" "$1" "$3" "$4"; }
# suite NAME ENTRY-FILE SLOW? COMMAND...     runs COMMAND from the root; passes on exit 0
suite() {
  local name="$1" entry="$2" slow="$3"; shift 3
  selected "$name" || return 0
  if [ ! -e "$entry" ]; then record "$name" ABSENT "$entry is not in the tree" 0; return 0; fi
  if [ "$slow" = slow ] && [ $quick -eq 1 ]; then record "$name" SKIPPED "--quick" 0; return 0; fi
  local t0=$SECONDS; "$@" > "$LOGS/$name.log" 2>&1; local st=$?
  local detail; detail="$(grep -E '^(RESULT|test result:)' "$LOGS/$name.log" | tail -3 | tr '\n' ' ' | cut -c1-150)"
  [ -z "$detail" ] && detail="$(tail -1 "$LOGS/$name.log" | cut -c1-150)"
  if [ $st -eq 0 ]; then record "$name" PASS "$detail" $((SECONDS - t0)); else record "$name" FAIL "exit $st; $detail" $((SECONDS - t0)); fi
}
# a bare pscat test: passes when it ends with a PASS / RESULT: PASS line, prints no FAIL line and no PostScript error
ps_suite() { # FILE
  local out; out="$("$PSCAT" --read-root "$ROOT" --headless "$1" 2>&1)"; local st=$?
  printf '%s\n' "$out"
  local n; n=$(printf '%s\n' "$out" | grep -c '^PASS')
  if [ $st -eq 0 ] && printf '%s\n' "$out" | tail -1 | grep -Eq '^(RESULT:? ?PASS|PASS)' && ! printf '%s\n' "$out" | grep -Eq '^FAIL|%%\[ Error'; then
    echo "RESULT: PASS ($n checks)"; return 0
  fi
  echo "RESULT: FAIL"; return 1
}
ui_suite() { # the widget demo prints PASS lines and renders a picture
  local out; out="$("$PSCAT" --read-root "$ROOT" --png "$LOGS/ui-demo.png" tests/ui/ui_demo.ps 2>&1)"; local st=$?
  printf '%s\n' "$out"
  if [ $st -eq 0 ] && printf '%s\n' "$out" | grep -q '^PASS' && ! printf '%s\n' "$out" | grep -Eq '^FAIL|%%\[ Error' && [ -s "$LOGS/ui-demo.png" ]; then
    echo "RESULT: PASS ($(printf '%s\n' "$out" | grep -c '^PASS') checks, picture in $LOGS/ui-demo.png)"; return 0
  fi
  echo "RESULT: FAIL"; return 1
}
room_suite() { # every rooms/<id>/tests/*.ps renders without a PostScript error (they are demos, not assertions)
  local f st=0 n=0 out
  for f in rooms/*/tests/*.ps; do
    [ -e "$f" ] || continue; n=$((n+1))
    out="$("$PSCAT" --read-root "$ROOT" --headless "$f" 2>&1)" || { echo "FAIL $f (exit status)"; st=1; }
    printf '%s\n' "$out"; printf '%s\n' "$out" | grep -Eq '^FAIL|%%\[ Error' && { echo "FAIL $f"; st=1; }
  done
  [ $st -eq 0 ] && echo "RESULT: PASS ($n room demo file(s) ran without error)" || echo "RESULT: FAIL"; return $st
}
have_tools() { [ -x "$PSCAT" ] && [ -x "$G" ]; }
if ! have_tools; then echo "run-all: pscat or gdhost is missing; run bash scripts/setup.sh first"; exit 2; fi

suite rules       tests/run-rules.sh              fast bash tests/run-rules.sh
suite oracle      tests/oracle/run-diff.sh        slow bash tests/oracle/run-diff.sh
suite kernel      tests/sdk/kernel_test.ps        fast ps_suite tests/sdk/kernel_test.ps
suite ui          tests/ui/ui_demo.ps             fast ui_suite
suite actor       tests/actor/run.sh              fast bash tests/actor/run.sh
suite social      tests/social/run.sh             fast bash tests/social/run.sh
suite personas    tests/personas/check.ps         fast ps_suite tests/personas/check.ps
suite rooms       rooms                           fast room_suite
suite host        host/Cargo.toml                 slow cargo test --release --manifest-path host/Cargo.toml
suite integration tests/integration.sh            fast env GD_TEST_TMP="$LOGS/integration" bash tests/integration.sh match save cuts rooms chat lobby games packages
suite security    tests/security/run.sh           fast env GD_TEST_TMP="$LOGS/security" bash tests/security/run.sh
suite contracts   tests/contracts.py              fast python3 tests/contracts.py

echo
echo "| Suite | Result | Seconds | Detail |"
echo "|---|---|---|---|"
for i in "${!names[@]}"; do printf '| %s | %s | %s | %s |\n' "${names[$i]}" "${results[$i]}" "${times[$i]}" "${details[$i]}"; done
echo
echo "logs: $LOGS"
[ ${#names[@]} -gt 0 ] || { echo "run-all: no suite ran"; failed=1; }
if [ $failed -eq 0 ]; then echo "RESULT run-all: PASS"; else echo "RESULT run-all: FAIL"; fi
exit $failed
