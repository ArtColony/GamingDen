# tests/lib.sh: helpers shared by tests/integration.sh and tests/security/run.sh.
# Source it; it sets ROOT, G (gdhost), PSCAT, TMP and the counters, and cds to ROOT.
#   ok NAME                PASS line
#   bad NAME DETAIL        FAIL line (counts; the suite exits nonzero)
#   known NAME DETAIL      KNOWN line: a limitation that is measured and reported, not a failure
#   ticks N | click X Y | key NAME | typed "text"      event lines on stdout
#   gd OUT MODE ARGS...    run gdhost; stdout in OUT.out, stderr in OUT.err, status in $rc
#   has FILE REGEX / hasnt FILE REGEX / count FILE REGEX
#   clean OUT              true when the run shows no error of any kind (see below)
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 2
G="${GDHOST:-$ROOT/host/target/release/gdhost}"
PSCAT="${PSCAT:-$ROOT/.tools/bin/pscat}"
if [ -z "${GD_TEST_TMP:-}" ]; then
  GD_TEST_TMP="$(mktemp -d "${TMPDIR:-/tmp}/gd-tests.XXXXXX")"; GD_TEST_TMP_OWNED=1
fi
TMP="$GD_TEST_TMP"; mkdir -p "$TMP"
pass=0; fail=0; nknown=0
ok()    { pass=$((pass+1)); printf 'PASS  %s\n' "$1"; }
bad()   { fail=$((fail+1)); printf 'FAIL  %s\n' "$1"; [ -n "${2:-}" ] && printf '      %s\n' "$2"; return 0; }
known() { nknown=$((nknown+1)); printf 'KNOWN %s\n' "$1"; [ -n "${2:-}" ] && printf '      %s\n' "$2"; return 0; }
# verdict NAME STATUS [DETAIL]: PASS when STATUS is 0
verdict() { if [ "$2" -eq 0 ]; then ok "$1"; else bad "$1" "${3:-}"; fi; }

ticks() { yes '{"Name":"Tick","ticks":1}' | head -n "$1"; }
click() { printf '{"Name":"Down","X":%s,"Y":%s,"Button":0}\n{"Name":"Up","X":%s,"Y":%s,"Button":0}\n' "$1" "$2" "$1" "$2"; }
key()   { printf '{"Name":"Key","Key":"%s"}\n' "$1"; }
typed() { # one Key event per byte (ASCII letters, digits, spaces and simple punctuation)
  local s="$1" i c
  for ((i=0; i<${#s}; i++)); do
    c="${s:$i:1}"
    if [ "$c" = " " ]; then key Space; else printf '{"Name":"Key","Key":"Char","Char":"%s"}\n' "$c"; fi
  done
}
ask()   { click 1000 30; typed "$1"; key Return; ticks "$2"; }   # say TEXT in the text box, then wait
gd() { # OUT MODE ARGS...
  local out="$1"; shift
  "$G" "$@" --root "$ROOT" >"$out.out" 2>"$out.err"; rc=$?
  return 0
}
has()   { grep -Eq -- "$2" "$1"; }
hasnt() { ! grep -Eq -- "$2" "$1"; }
count() { grep -Ec -- "$2" "$1"; }
# No error escaped (host line), none was contained and logged (kernel, events, strategy,
# memory, characters), and the app never had to recover from a cut dispatch.
ERRSIGNS='[^-]failed|\[ps\] events:|handler-error|unfinished-dispatch|match-abandoned|start-failed|game-unavailable|kernel:|a strategy failed|Error:|poisoned|panicked'
clean() { [ "$rc" -eq 0 ] && hasnt "$1.out" "$ERRSIGNS" && hasnt "$1.err" "$ERRSIGNS"; }
why()   { { grep -Eh -- "$ERRSIGNS" "$1.out" "$1.err" | head -3 | cut -c1-200; echo "exit status $rc"; } | tr '\n' ' '; }
summary() { # NAME
  printf 'RESULT %s: %d passed, %d failed, %d known limitation(s)\n' "$1" "$pass" "$fail" "$nknown"
  [ "${GD_TEST_TMP_OWNED:-0}" = 1 ] && [ "$fail" -eq 0 ] && rm -rf "$TMP"
  [ "$fail" -eq 0 ]
}
