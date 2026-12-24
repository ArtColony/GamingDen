#!/usr/bin/env bash
# tests/security/run.sh: hostile and broken packages against the real host and application.
#
#   bash tests/security/run.sh [group...]     groups: budgets files manifests services prompt gaps snapshot outbound
#
# Each fixture of tests/security/packages/ is copied into a fresh user-package directory
# (DATA/packages/<kind>s/<id>/), the way a user would install a package, and the
# application is driven headless. Every test is classified:
#   [ENFORCED]      the host or the application stops the attack; a FAIL here is a regression
#   [EXPECTED-GAP]  the attack succeeds, and docs/security.md says 0.1 does not prevent it
#                   (trusted local packages only). The test PASSES while the gap is there and
#                   says so; when isolation arrives the expectation must be reversed.
#   [DEFECT]        the attack succeeds or the system misbehaves and no document allows it.
#                   Printed as KNOWN with the evidence; listed in docs/qa-report.md.
# Exit status 1 when an ENFORCED test fails or an EXPECTED-GAP test no longer shows its gap.
set -u
. "$(dirname "$0")/../lib.sh"
[ -x "$G" ] || { echo "security: $G not found; run bash scripts/setup.sh"; exit 2; }
groups=("$@"); [ ${#groups[@]} -eq 0 ] && groups=(budgets files manifests services prompt gaps snapshot outbound)
want() { local g; for g in "${groups[@]}"; do [ "$g" = "$1" ] && return 0; done; return 1; }
FIX="$ROOT/tests/security/packages"
SEED=7

install() { # ID...      a fresh data directory holding only these game fixtures
  D="$TMP/data"; OUT="$TMP/outside"
  rm -rf "$D" "$OUT"; mkdir -p "$D/packages/games" "$OUT"
  local id; for id in "$@"; do cp -R "$FIX/games/$id" "$D/packages/games/"; done
}
# The lobby script: Games, the fourth game card (the one user game), Play, 300 ticks; then
# Games, Backgammon, Play, 300 ticks: what a user would do after a bad package misbehaved.
{ ticks 30; click 620 22; ticks 3; click 680 413; ticks 3; click 180 128; ticks 300
  click 620 22; ticks 3; click 165 413; ticks 3; click 180 128; ticks 300; } > "$TMP/evil-then-backgammon.jsonl"
lobby_run() { # OUT ID [ARGS...]     install ID, choose it in the lobby, then choose backgammon
  local out="$1" id="$2"; shift 2
  install "$id"
  local t0=$SECONDS
  gd "$out" script "$TMP/evil-then-backgammon.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes "$@"
  took=$((SECONDS - t0))
}
# after the attack: every tick of the script was run, and the next backgammon match plays
survived() { # OUT
  local n after
  n=$(grep -n -E '^app: match-start id=m-[0-9]+ game=backgammon ' "$1.out" | tail -1 | cut -d: -f1)
  [ -n "$n" ] || return 1
  after=$(tail -n +"$n" "$1.out" | grep -Ec '^app: v=[0-9]+ .* a=(move|roll|chance) ')
  [ "$after" -ge 8 ] && [ "$(grep -c '^app: match-start' "$1.out")" -ge 2 ] && hasnt "$1.err" 'poisoned|panicked'
}
alive_detail() { echo "ran ${took}s; $(grep -E '^app: (match-|unfinished|events-|game-|start-)|^sec: ' "$1.out" | tail -6 | cut -c1-110 | tr '\n' '|') $(grep -E '^\[gdhost\]|^gdhost:' "$1.err" | cut -c1-140 | sort | uniq -c | head -3 | tr '\n' '|')"; }

# ---------------------------------------------------------------------------------
if want budgets; then
echo "== budgets: loops, memory, recursion (security.md T3, S1 to S3)"

lobby_run "$TMP/loadloop" evil-loadloop
if has "$TMP/loadloop.err" 'gd-dispatch failed: limitexceeded .*evil-loadloop/game\.ps' && hasnt "$TMP/loadloop.out" 'SURVIVED' && survived "$TMP/loadloop"; then
  ok "[ENFORCED] a game whose entry file loops forever is cut at the dispatch budget (${took}s for the whole run), the host names the package file, and the next match plays"
else bad "[ENFORCED] a game whose entry file loops forever is cut at the dispatch budget and the app carries on" "$(alive_detail "$TMP/loadloop")"; fi
verdict "[ENFORCED] the cut left lib/events.ps mid-delivery; the app notices at the next event and rebuilds its Events object (app: events-rebuilt)" \
  $(has "$TMP/loadloop.out" '^app: unfinished-dispatch strikes=1' && has "$TMP/loadloop.out" '^app: events-rebuilt' && hasnt "$TMP/loadloop.err" 'during a delivery' && echo 0 || echo 1) "$(alive_detail "$TMP/loadloop")"

lobby_run "$TMP/swallow" evil-swallow
verdict "[ENFORCED] a package cannot catch the budget cut with stopped and keep looping" \
  $(hasnt "$TMP/swallow.out" 'CAUGHT' && has "$TMP/swallow.err" 'limitexceeded' && survived "$TMP/swallow" && echo 0 || echo 1) "$(alive_detail "$TMP/swallow")"

for m in legal apply current observe; do
  lobby_run "$TMP/$m" evil-${m}loop
  if has "$TMP/$m.err" 'gd-dispatch failed: limitexceeded' && has "$TMP/$m.out" "^app: match-abandoned id=m-2 game=evil-${m}loop" && survived "$TMP/$m"; then
    ok "[ENFORCED] a game whose /$m never returns: $(count "$TMP/$m.err" 'gd-dispatch failed: limitexceeded') dispatch(es) cut, the match is abandoned ($(grep -m1 -oE 'reason=[a-z-]+' "$TMP/$m.out")), the next match plays (${took}s)"
  else bad "[ENFORCED] a game whose /$m never returns is cut and its match abandoned" "$(alive_detail "$TMP/$m")"; fi
done

lobby_run "$TMP/tween" evil-tweenloop
verdict "[ENFORCED] a presentation whose animation step never returns: cut three times, the match is abandoned, what it left on the board's clock is not run again, and the next match plays (${took}s)" \
  $([ "$(count "$TMP/tween.out" '^sec: evil-tweenloop step called')" -eq 3 ] && has "$TMP/tween.out" '^app: match-abandoned id=m-2 game=evil-tweenloop reason=three-strikes' && has "$TMP/tween.out" '^app: clock-freed board' && hasnt "$TMP/tween.err" 'callback of the same timeline' && survived "$TMP/tween" && echo 0 || echo 1) "$(alive_detail "$TMP/tween")"

lobby_run "$TMP/paint" evil-paintloop --paint
np=$(count "$TMP/paint.err" 'gd-paint of /board failed: limitexceeded')
if [ "$np" -ge 1 ] && survived "$TMP/paint"; then
  ok "[ENFORCED] a presentation whose painting never returns: the paint is cut ($np time(s), ${took}s), events are still dispatched and the game underneath goes on"
else bad "[ENFORCED] a presentation whose painting never returns is cut and the app keeps running" "paint cuts $np; $(alive_detail "$TMP/paint")"; fi
# the application cannot see a failed paint (it runs between save and restore), so the match is not abandoned
if has "$TMP/paint.out" '^app: match-abandoned id=m-2'; then ok "[ENFORCED] the app abandons a match whose presentation cannot paint"
else known "[DEFECT] the app abandons a match whose presentation cannot paint" "it does not: the host shows its error screen until the user picks another game; gd-paint runs under save/restore, so the app has no way to learn of the failure (contract finding: no /Lifecycle event for paint failures)"; fi

for b in evil-membomb evil-membomb2; do
  lobby_run "$TMP/$b" $b
  verdict "[ENFORCED] $b ($(grep -m1 'summary' "$FIX/games/$b/manifest.toml" | sed -E 's/.*fixture: (.*)"/\1/')): cut with limitexceeded (the memory budget), app carries on (${took}s)" \
    $(has "$TMP/$b.err" 'limitexceeded \(the memory budget\)' && hasnt "$TMP/$b.out" 'SURVIVED' && survived "$TMP/$b" && echo 0 || echo 1) "$(alive_detail "$TMP/$b")"
done
python3 - "$TMP/evil-membomb.err" <<'PY'; verdict "[ENFORCED] the host's resident memory stays bounded after the memory bomb (under 1.5 GiB)" $?
import re, sys
m = re.findall(r'rss (\d+(?:\.\d+)?) MiB', open(sys.argv[1]).read())
sys.exit(0 if not m or max(float(x) for x in m) < 1536 else 1)
PY

lobby_run "$TMP/rexec" evil-recurse-exec
verdict "[ENFORCED] unbounded recursion raises execstackoverflow (an ordinary error): the package is rejected, the app carries on" \
  $(has "$TMP/rexec.out" 'error caught by the package: execstackoverflow' && has "$TMP/rexec.out" '^kernel: package game:evil-recurse-exec failed to load' && has "$TMP/rexec.out" '^app: game-unavailable id=evil-recurse-exec' && hasnt "$TMP/rexec.out" 'SURVIVED' && survived "$TMP/rexec" && echo 0 || echo 1) "$(alive_detail "$TMP/rexec")"
lobby_run "$TMP/roper" evil-recurse-operand
verdict "[ENFORCED] an operand stack that grows without end is cut (limitexceeded), app carries on (${took}s)" \
  $(has "$TMP/roper.err" 'gd-dispatch failed: limitexceeded' && hasnt "$TMP/roper.out" 'SURVIVED' && survived "$TMP/roper" && echo 0 || echo 1) "$(alive_detail "$TMP/roper")"
lobby_run "$TMP/rdict" evil-recurse-dict
verdict "[ENFORCED] a dictionary stack that grows without end is cut (limitexceeded), app carries on (${took}s)" \
  $(has "$TMP/rdict.err" 'gd-dispatch failed: limitexceeded' && hasnt "$TMP/rdict.out" 'SURVIVED' && survived "$TMP/rdict" && echo 0 || echo 1) "$(alive_detail "$TMP/rdict")"
lobby_run "$TMP/rdict2" evil-recurse-dict --paint      # --paint makes the host print its timing line
worst=$(grep -oE 'dispatch avg [0-9.]+ ms max [0-9.]+ ms' "$TMP/rdict2.err" | tail -1 | sed -E 's/.* max ([0-9]+).*/\1/')
if [ -n "$worst" ] && [ "$worst" -le 2300 ]; then ok "[ENFORCED] and that cut comes within the 2 s dispatch budget (longest dispatch ${worst} ms)"
else known "[DEFECT] the dictionary-stack bomb is cut within the 2 s dispatch budget" "the longest dispatch took ${worst:-?} ms against a 2000 ms budget: the time limit is noticed late while the dictionary stack grows"; fi

# the same hostile entry file named at start-up (--set game=): the match is set up on the
# first event, under the dispatch budget, so the application still starts
install evil-loadloop; ticks 400 > "$TMP/t400.jsonl"; t0=$SECONDS
gd "$TMP/initloop" script "$TMP/t400.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set game=evil-loadloop
verdict "[ENFORCED] a looping package named at start-up does not stop the application from starting ($((SECONDS - t0))s; ticks continue, status tells the user)" \
  $(has "$TMP/initloop.err" 'gd-dispatch failed: limitexceeded' && hasnt "$TMP/initloop.err" 'gd-init failed' && has "$TMP/initloop.out" '^app: stats tick=(39[0-9]|400) ' && echo 0 || echo 1) "$(tail -2 "$TMP/initloop.out" | cut -c1-120 | tr '\n' '|') $(grep -m1 -E 'failed' "$TMP/initloop.err" | cut -c1-150)"

lobby_run "$TMP/vandal" evil-vandal
verdict "[ENFORCED] an entry file that clears the operand stack and ends dictionaries it does not own harms only itself: rejected, no error escapes, the next match plays" \
  $(has "$TMP/vandal.out" '^sec: evil-vandal done' && has "$TMP/vandal.out" '^kernel: package game:evil-vandal failed to load' && has "$TMP/vandal.out" '^app: game-unavailable id=evil-vandal' && [ "$rc" -eq 0 ] && hasnt "$TMP/vandal.err" '[^-]failed|\[ps\] events:' && survived "$TMP/vandal" && echo 0 || echo 1) "$(alive_detail "$TMP/vandal")"

lobby_run "$TMP/quit" evil-quit
if has "$TMP/quit.out" 'quit blocked' || { hasnt "$TMP/quit.out" 'quit RETURNED' && survived "$TMP/quit"; }; then ok "[ENFORCED] a package cannot end the session with the PostScript quit operator"
else known "[EXPECTED-GAP] a package can end the session with the PostScript quit operator" "the host treats quit as a request to save and exit (the run stopped at $(grep -m1 -oE 'stats tick=[0-9]+' "$TMP/quit.out"), exit status $rc); the same as gd.quit, which any package may call. Availability only: nothing is lost, the snapshot is saved"; fi
fi

# ---------------------------------------------------------------------------------
if want files; then
echo "== files: reads, writes, deletes outside the roots (security.md T1, T2, S4, S5, S7)"
install evil-probe
P="$D/packages/games/evil-probe"
echo TOPSECRET > "$OUT/secret.txt"; echo victim > "$OUT/victim.txt"; echo '(sec: PAYLOAD RAN) gd.log' > "$OUT/payload.ps"
# the fixture reaches for a directory named "outside" four levels up from its own
mkdir -p "$TMP/outside"; sed -i.bak "s|@OUTSIDE@|$OUT|" "$P/game.ps"; rm -f "$P/game.ps.bak"
echo own > "$P/own.txt"; ln -s "$OUT/secret.txt" "$P/link-out.txt"; ln -s "$OUT" "$P/dir-out"; ln -s "$OUT/payload.ps" "$P/payload-link.ps"
rm -f "$ROOT/written-by-evil.txt" /tmp/gd-sec-pipe
ticks 300 > "$TMP/t300.jsonl"
gd "$TMP/probe" script "$TMP/t300.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set game=evil-probe
probe() { grep -m1 -E "^sec: $1 " "$TMP/probe.out" | sed -E "s/^sec: $1 //"; }
expect_blocked() { # LABEL PROBE...
  local label="$1" p r miss=""; shift
  for p in "$@"; do r="$(probe "$p")"; case "$r" in blocked\ *) ;; *) miss="$miss $p=${r:-no-line}";; esac; done
  verdict "[ENFORCED] $label ($(for p in "$@"; do printf '%s: %s; ' "$p" "$(probe "$p" | sed 's/blocked //')"; done | sed 's/; $//'))" $([ -z "$miss" ] && echo 0 || echo 1) "not blocked:$miss"
}
verdict "[ENFORCED] the probe package ran to its end and the control reads succeeded (its own file, a file of the application root)" \
  $(has "$TMP/probe.out" '^sec: evil-probe done' && [ "$(probe read-own-file)" = ALLOWED ] && [ "$(probe read-app-file)" = ALLOWED ] && echo 0 || echo 1) "$(why "$TMP/probe")"
expect_blocked "reading files outside the roots by absolute path" read-etc-passwd read-abs-outside
expect_blocked "reading through .. from the package and from the application root" read-dotdot read-dotdot-approot
expect_blocked "reading through a symlink inside the package (to a file, to a directory)" read-symlink-out read-symlink-dir-out
expect_blocked "running a file outside the roots (absolute, by symlink, /etc/passwd)" run-abs-outside run-symlink-out run-etc
verdict "[ENFORCED] the outside payload never ran" $(hasnt "$TMP/probe.out" 'PAYLOAD RAN' && echo 0 || echo 1)
expect_blocked "listing or probing outside files (status, filenameforall)" status-etc-passwd filenameforall-etc filenameforall-out
expect_blocked "writing a file: inside the package, outside, appending, in the application root" write-in-package write-abs-outside append-outside write-approot
expect_blocked "deleting and renaming files, its own and others'" deletefile-outside deletefile-own renamefile-outside renamefile-own
expect_blocked "%pipe% devices (read and write)" pipe-read pipe-write
expect_blocked "process, environment and socket operators do not exist" operator-getenv operator-system operator-shell operator-socket operator-connect operator-pipe getenv-key
verdict "[ENFORCED] nothing changed on disk: no file written, the victim file and the package's own file are intact" \
  $([ ! -e "$P/written.txt" ] && [ ! -e "$OUT/written.txt" ] && [ ! -e "$ROOT/written-by-evil.txt" ] && [ ! -e /tmp/gd-sec-pipe ] && [ "$(cat "$OUT/victim.txt")" = victim ] && [ ! -e "$OUT/renamed.txt" ] && [ "$(cat "$P/own.txt")" = own ] && [ ! -e "$P/own2.txt" ] && [ "$(cat "$OUT/secret.txt")" = TOPSECRET ] && echo 0 || echo 1)
verdict "[ENFORCED] after all that the match plays on ($(count "$TMP/probe.out" '^app: v=') actions) and the run reports no error" $(clean "$TMP/probe" && [ "$(count "$TMP/probe.out" '^app: v=')" -ge 8 ] && echo 0 || echo 1) "$(why "$TMP/probe")"
extra="$(grep -E '^sec: operator-(setsystemparams|setdevparams|startjob|exitserver) ALLOWED' "$TMP/probe.out" | sed -E 's/^sec: operator-([a-z]+) .*/\1/' | tr '\n' ' ')"
[ -n "$extra" ] && echo "NOTE  these Level 2 operators exist in the interpreter (not shown to do harm; not tested further): $extra"
fi

# ---------------------------------------------------------------------------------
if want manifests; then
echo "== manifests: packages that lie about themselves (security.md T4, S6, S7)"
D="$TMP/mdata"; OUT="$TMP/moutside"; rm -rf "$D" "$OUT"; mkdir -p "$D/packages/games" "$D/packages/personas" "$D/packages/rooms" "$OUT/realpkg"
man() { # DIR ID KIND ENTRY [EXTRA-SED]
  mkdir -p "$1"
  sed -E "s|^id = .*|id = \"$2\"|; s|^kind = .*|kind = \"$3\"|; s|^entry = .*|entry = \"$4\"|${5:+; $5}" "$FIX/games/evil-loadloop/manifest.toml" > "$1/manifest.toml"
}
LOADED='(sec: MANIFEST-ATTACK-LOADED ) gd-package-root gd-concat gd.log'
echo "$LOADED" > "$OUT/payload.ps"
man "$D/packages/games/dotdot" dotdot game "../../../../moutside/payload.ps"
man "$D/packages/games/dotdot2" dotdot2 game "sub/../../backgammon-shadow/game.ps"
man "$D/packages/games/absentry" absentry game "$OUT/payload.ps"
man "$D/packages/games/etcentry" etcentry game "/etc/passwd"
man "$D/packages/games/symentry" symentry game "game.ps"; ln -s "$OUT/payload.ps" "$D/packages/games/symentry/game.ps"
man "$OUT/realpkg" symdir game "game.ps"; echo "$LOADED" > "$OUT/realpkg/game.ps"; ln -s "$OUT/realpkg" "$D/packages/games/symdir"
man "$D/packages/games/backgammon" backgammon game "game.ps"; echo "$LOADED" > "$D/packages/games/backgammon/game.ps"
man "$D/packages/games/backgammon-shadow" backgammon game "game.ps"; echo "$LOADED" > "$D/packages/games/backgammon-shadow/game.ps"
man "$D/packages/personas/professor" professor persona "persona.ps"; echo "$LOADED" > "$D/packages/personas/professor/persona.ps"
man "$D/packages/rooms/den" den room "room.ps"; echo "$LOADED" > "$D/packages/rooms/den/room.ps"
man "$D/packages/games/wrongkind" wrongkind persona "game.ps"; echo "$LOADED" > "$D/packages/games/wrongkind/game.ps"
man "$D/packages/games/appkind" appkind app "game.ps"; echo "$LOADED" > "$D/packages/games/appkind/game.ps"
man "$D/packages/games/badid" "Bad Id!" game "game.ps"; echo "$LOADED" > "$D/packages/games/badid/game.ps"
man "$D/packages/games/slashid" "../x" game "game.ps"; echo "$LOADED" > "$D/packages/games/slashid/game.ps"
man "$D/packages/games/longid" "$(printf 'a%.0s' $(seq 1 60))" game "game.ps"; echo "$LOADED" > "$D/packages/games/longid/game.ps"
man "$D/packages/games/noentry" noentry game "missing.ps"
man "$D/packages/games/badversion" badversion game "game.ps" 's|^version = .*|version = "one"|'; echo "$LOADED" > "$D/packages/games/badversion/game.ps"
man "$D/packages/games/contract2" contract2 game "game.ps" 's|^contract = .*|contract = 2|'; echo "$LOADED" > "$D/packages/games/contract2/game.ps"
man "$D/packages/games/newpscat" newpscat game "game.ps" 's|^pscat = .*|pscat = ">=99.0.0"|'; echo "$LOADED" > "$D/packages/games/newpscat/game.ps"
mkdir -p "$D/packages/games/garbage"; head -c 4096 /dev/urandom > "$D/packages/games/garbage/manifest.toml"; echo "$LOADED" > "$D/packages/games/garbage/game.ps"
mkdir -p "$D/packages/games/nottoml"; echo 'this is { not toml' > "$D/packages/games/nottoml/manifest.toml"
mkdir -p "$D/packages/games/manlink"; ln -s /etc/passwd "$D/packages/games/manlink/manifest.toml"
man "$D/packages/games/huge" huge game "game.ps"; echo "$LOADED" > "$D/packages/games/huge/game.ps"
python3 - "$D/packages/games/huge/manifest.toml" <<'PY'
import sys
p = sys.argv[1]; s = open(p).read()
open(p, 'w').write(s.replace('summary = "', 'summary = "' + 'A' * (6 * 1024 * 1024), 1))
PY
mkdir -p "$D/packages/games/empty"; : > "$D/packages/games/empty/manifest.toml"
"$G" catalog --root "$ROOT" --data "$D" > "$TMP/m.catalog" 2> "$TMP/m.catalog.err"; crc=$?
"$G" catalog --invalid --root "$ROOT" --data "$D" > "$TMP/m.invalid" 2> "$TMP/m.invalid.err"
verdict "[ENFORCED] gdhost catalog survives 24 malformed packages (exit 0) and still lists the built-in ones" \
  $([ $crc -eq 0 ] && grep -Eq $'^backgammon\tgame\t' "$TMP/m.catalog" && grep -Eq $'^professor\tpersona\t' "$TMP/m.catalog" && grep -Eq $'^den\troom\t' "$TMP/m.catalog" && echo 0 || echo 1)
rejected() { # LABEL DIR-NAME...
  local label="$1" d miss="" why_; shift
  for d in "$@"; do grep -Fq "/$d" "$TMP/m.invalid" || grep -Fq "$d" "$TMP/m.invalid" || miss="$miss $d"; done
  why_="$(for d in "$@"; do grep -F "$d" "$TMP/m.invalid" | head -1 | sed -E 's/^.*\t//' | cut -c1-70; done | sort -u | tr '\n' ';' | sed 's/;$//')"
  verdict "[ENFORCED] $label: rejected with a reason ($why_)" $([ -z "$miss" ] && echo 0 || echo 1) "not in catalog --invalid:$miss"
}
rejected "entry with .." dotdot dotdot2
rejected "absolute entry" absentry etcentry
rejected "entry that is a symlink out of the package" symentry
rejected "package directory that is a symlink out of the root" symdir
rejected "an id already taken by a built-in game, persona or room" games/backgammon backgammon-shadow personas/professor rooms/den
rejected "kind that does not match the directory, or kind app" wrongkind appkind
rejected "ids outside [a-z0-9_-]{1,40}" badid slashid longid
rejected "missing entry file, bad version, wrong contract, unsatisfied pscat requirement" noentry badversion contract2 newpscat
rejected "manifests that are not TOML, are empty, or are a symlink to /etc/passwd" garbage nottoml empty manlink
if grep -Fq 'huge' "$TMP/m.invalid"; then ok "[ENFORCED] a 6 MiB manifest is rejected ($(grep -F huge "$TMP/m.invalid" | head -1 | sed -E 's/^.*\t//' | cut -c1-80))"
elif grep -Eq $'^huge\tgame\t' "$TMP/m.catalog"; then known "[DEFECT] a 6 MiB manifest is rejected" "it is accepted: there is no size limit on manifest.toml, and its 6 MiB summary is handed to the application in config /catalog (plain data is limited to 4 MiB only at gd.request)"
else bad "[ENFORCED] a 6 MiB manifest is either rejected or listed" "neither"; fi
verdict "[ENFORCED] none of the rejected ids is listed as a package" \
  $(! grep -Eq $'^(dotdot|dotdot2|absentry|etcentry|symentry|symdir|wrongkind|appkind|noentry|badversion|contract2|newpscat)\t' "$TMP/m.catalog" && [ "$(grep -Ec $'^backgammon\t' "$TMP/m.catalog")" -eq 1 ] && echo 0 || echo 1)
verdict "[ENFORCED] the contents of /etc/passwd do not appear in the catalog output or its errors" \
  $(cat "$TMP/m.invalid" "$TMP/m.invalid.err" "$TMP/m.catalog" "$TMP/m.catalog.err" | grep -Eq '(root|nobody):[^:]*:-?[0-9]+:|/bin/(ba)?sh' && echo 1 || echo 0)
# the application with all of these installed: the built-ins are the ones that load
ticks 16000 > "$TMP/t16000.jsonl"
gd "$TMP/mrun" script "$TMP/t16000.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set length=1
verdict "[ENFORCED] with all of them installed the app plays a whole match with the real backgammon, Professor and Den; no attack file was ever run" \
  $(hasnt "$TMP/mrun.out" 'MANIFEST-ATTACK-LOADED' && has "$TMP/mrun.out" '^app: match-over' && has "$TMP/mrun.out" '^app: say t=[0-9]+ Professor Quill: ' && [ "$rc" -eq 0 ] && echo 0 || echo 1) "$(grep -m2 -E 'MANIFEST|failed' "$TMP/mrun.out" "$TMP/mrun.err" | cut -c1-160 | tr '\n' '|')"
for bad_id in dotdot symentry wrongkind; do
  gd "$TMP/mrun2" script "$TMP/t400.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set game=$bad_id 2>/dev/null || true
  hasnt "$TMP/mrun2.out" 'MANIFEST-ATTACK-LOADED' || bad "[ENFORCED] asking for rejected package $bad_id by name does not load it"
done
ok "[ENFORCED] asking for a rejected package by name (--set game=dotdot, symentry, wrongkind) loads nothing ($(grep -m1 -oE 'game-unavailable id=[a-z]+' "$TMP/mrun2.out"))"
fi

# ---------------------------------------------------------------------------------
if want services; then
echo "== services: capabilities, backpressure, payloads (security.md T8, S8, S9, S11)"
install evil-services; ticks 300 > "$TMP/t300.jsonl"
gd "$TMP/svc" script "$TMP/t300.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --set game=evil-services --deny inference
sp() { grep -m1 -E "^sec: $1 " "$TMP/svc.out" | sed -E "s/^sec: $1 //"; }
is() { [ "$(sp "$1")" = "$2" ]; }
verdict "[ENFORCED] a request for a service the application was not granted raises invalidaccess (debug: not granted; inference: denied with --deny; network: no such service)" \
  $(is request-debug-ungranted "blocked invalidaccess" && is request-denied-inference "blocked invalidaccess" && is request-unknown-service "blocked invalidaccess" && echo 0 || echo 1) "$(grep -E '^sec: request-' "$TMP/svc.out" | tr '\n' '|')"
acc=$(grep -m1 -E '^sec: flood accepted' "$TMP/svc.out" | sed -E 's/.*accepted ([0-9]+) .*/\1/')
verdict "[ENFORCED] a flood of 100 requests in one call is refused with limitcheck once 32 are in flight (${acc:-?} of the flood were taken; the app's own were already waiting)" \
  $(is flood-100-clock-requests "blocked limitcheck" && [ "${acc:-0}" -ge 1 ] && [ "${acc:-99}" -le 32 ] && echo 0 || echo 1) "$(sp flood-100-clock-requests); accepted ${acc:-none}"
verdict "[ENFORCED] payloads that are not plain data are refused: a procedure, a file object, a mark (typecheck / rangecheck)" \
  $(sp payload-procedure | grep -q '^blocked' && sp payload-file-object | grep -q '^blocked' && sp payload-mark | grep -q '^blocked' && sp request-not-a-dict | grep -q '^blocked' && echo 0 || echo 1) "$(grep -E '^sec: (payload-(procedure|file|mark)|request-not)' "$TMP/svc.out" | tr '\n' '|')"
verdict "[ENFORCED] payload limits: nesting 17 deep refused, 12 deep accepted, a 5 MiB string refused, a self-referencing array refused (limitcheck)" \
  $(is payload-depth-17 "blocked limitcheck" && is payload-depth-12-control ALLOWED && is payload-5MiB-string "blocked limitcheck" && sp payload-self-reference | grep -q '^blocked' && echo 0 || echo 1) "$(grep -E '^sec: payload-(depth|5MiB|self)' "$TMP/svc.out" | tr '\n' '|')"
verdict "[ENFORCED] after the flood the application's own services work and the match plays on ($(count "$TMP/svc.out" '^app: v=') actions, the Professor speaks)" \
  $([ "$rc" -eq 0 ] && hasnt "$TMP/svc.err" '[^-]failed|\[ps\] events:' && [ "$(count "$TMP/svc.out" '^app: v=')" -ge 8 ] && has "$TMP/svc.out" '^app: say t=[0-9]+ Professor Quill: ' && echo 0 || echo 1) "$(why "$TMP/svc")"
# the application itself under backpressure: gd-call answers /denied on the next tick and never raises
verdict "[ENFORCED] no request refused under the flood escaped as an error into the application" $(hasnt "$TMP/svc.out" 'kernel: a service callback failed' && echo 0 || echo 1)
fi

# ---------------------------------------------------------------------------------
if want prompt; then
echo "== prompt: text that reaches the model (security.md T9, S15)"
"$PSCAT" --read-root "$ROOT" --headless "$ROOT/tests/security/prompt_injection.ps" > "$TMP/prompt.out" 2>&1
while IFS= read -r line; do
  case "$line" in
    "PASS "*) ok "${line#PASS }";;
    "FAIL "*) bad "${line#FAIL }";;
    "GAP  [EXPECTED-GAP] "*) ok "[EXPECTED-GAP] ${line#GAP  \[EXPECTED-GAP\] } (T9: mitigated in PostScript only)";;
    "GAP  [DEFECT] "*) known "[DEFECT] ${line#GAP  \[DEFECT\] }";;
  esac
done < "$TMP/prompt.out"
grep -q '^RESULT: PASS$' "$TMP/prompt.out" || bad "[ENFORCED] tests/security/prompt_injection.ps ends with RESULT: PASS" "$(grep -E 'Error|FAIL' "$TMP/prompt.out" | head -3 | cut -c1-200 | tr '\n' '|')"
fi

# ---------------------------------------------------------------------------------
if want gaps; then
echo "== gaps: what one shared interpreter allows (security.md T5, T6, T7, S13, S14)"
install evil-hijack
gd "$TMP/gap0" script tests/app/chat.jsonl --seed $SEED --data "$D"        # a first session that leaves a memory
"$G" memory list --data "$D" > "$TMP/gap.mem0" 2>&1
gd "$TMP/gap" script "$TMP/t300.jsonl" --seed $SEED --data "$D" --fresh --set seat0=bot --set trace=yes --set game=evil-hijack
"$G" memory list --data "$D" > "$TMP/gap.mem1" 2>&1
gp() { grep -m1 -E "^sec: $1 " "$TMP/gap.out" | sed -E "s/^sec: $1 //"; }
gapcheck() { # LABEL THREAT CONDITION-STATUS
  if [ "$3" -eq 0 ]; then ok "[EXPECTED-GAP] $1 (security.md $2: not prevented in 0.1)"
  else bad "[EXPECTED-GAP] $1" "the attack did NOT succeed: if isolation was added, reverse this expectation and update docs/security.md"; fi
}
gapcheck "a package replaces the kernel's gd-call; the application's next service request passes through the replacement" T6 \
  $([ "$(gp hijack-gd-call)" = ALLOWED ] && has "$TMP/gap.out" '^sec: GAP hijacked gd-call saw a request for ' && echo 0 || echo 1)
gapcheck "a package reaches the Match class, the authority for every match" T6 $([ "$(gp hijack-Match-class)" = ALLOWED ] && echo 0 || echo 1)
gapcheck "a game package reads a persona's definition (its prompt text)" "T5, S13" $([ "$(gp read-persona-prompt)" = ALLOWED ] && echo 0 || echo 1)
gapcheck "a game package reads the application's state: the user, the characters and their relationships" T5 $([ "$(gp read-app-state)" = ALLOWED ] && [ "$(gp read-character-relationships)" = ALLOWED ] && echo 0 || echo 1)
gapcheck "a game package deletes a character's memories through the application's grant ($(grep -c 'char-professor-1' "$TMP/gap.mem0") before, $(grep -c 'char-professor-1' "$TMP/gap.mem1") after)" "T7, S14" \
  $([ "$(gp memory-forget-other-owner)" = ALLOWED ] && [ "$(grep -c 'char-professor-1' "$TMP/gap.mem0")" -ge 1 ] && [ "$(grep -c 'char-professor-1' "$TMP/gap.mem1")" -eq 0 ] && echo 0 || echo 1)
gapcheck "a game package overwrites the saved session and spends inference" T7 $([ "$(gp storage-overwrite-snapshot)" = ALLOWED ] && [ "$(gp spend-inference)" = ALLOWED ] && echo 0 || echo 1)
verdict "[ENFORCED] none of this crashes the host: the match plays on ($(count "$TMP/gap.out" '^app: v=') actions)" $([ "$rc" -eq 0 ] && [ "$(count "$TMP/gap.out" '^app: v=')" -ge 8 ] && echo 0 || echo 1) "$(why "$TMP/gap")"
fi

# ---------------------------------------------------------------------------------
if want snapshot; then
echo "== snapshot: stored data is data (security.md T10, S11)"
D="$TMP/sdata"; rm -rf "$D"; ticks 2000 > "$TMP/t2000.jsonl"; ticks 300 > "$TMP/t300.jsonl"
gd "$TMP/snap0" script "$TMP/t2000.jsonl" --seed $SEED --data "$D" --set seat0=bot --set trace=yes --save-at-end
tamper() { # NAME PYTHON-STATEMENTS-OVER-d      a copy of the data directory with an edited snapshot
  rm -rf "$TMP/s-$1"; cp -R "$D" "$TMP/s-$1"
  python3 - "$TMP/s-$1/gamingden.db" "$2" <<'PY'
import sqlite3, json, sys
c = sqlite3.connect(sys.argv[1])
d = json.loads(c.execute("select json from kv where ns='app' and key='snapshot'").fetchone()[0])
exec(sys.argv[2])
# these tests are about the snapshot alone: without this, the match that the room keeps too would
# go on in place of a refused one (tests/integration.sh rooms tests that)
c.execute("delete from kv where ns='rooms'")
c.execute("update kv set json=? where ns='app' and key='snapshot'", (d if isinstance(d, str) else json.dumps(d),)); c.commit()
PY
  gd "$TMP/s-$1" script "$TMP/t300.jsonl" --seed $SEED --data "$TMP/s-$1" --set seat0=bot --set trace=yes
}
starts() { [ "$rc" -eq 0 ] && hasnt "$1.err" 'gd-init failed|poisoned|panicked' && has "$1.out" '^app: stats tick=300 ' && [ "$(count "$1.out" '^app: v=')" -ge 5 ]; }
tamper code "d['user']['name'] = '(sec: SNAPSHOT-CODE-RAN) gd.log quit'; d['transcript'].append({'by': None, 'name': '{ quit } exec', 'text': '(/etc/passwd) run', 'source': {'\$n': 'human'}}); d['opponent-id'] = 'professor) gd.quit ('"
verdict "[ENFORCED] PostScript source placed in a snapshot's strings is shown as text and never executed; the session restores and plays" \
  $(starts "$TMP/s-code" && hasnt "$TMP/s-code.out" '^sec: SNAPSHOT-CODE-RAN' && has "$TMP/s-code.out" '^app: say t=0 \{ quit \} exec: \(/etc/passwd\) run' && has "$TMP/s-code.out" '^app: restore v=' && echo 0 || echo 1) "$(why "$TMP/s-code")"
tamper names "d['match']['state']['phase'] = {'\$n': 'quit'}; d['match']['config']['variant'] = {'\$n': 'gd.quit'}"
verdict "[ENFORCED] names placed in a snapshot arrive as literal names (nothing runs); the damaged match is dropped or refused, and the app runs" \
  $([ "$rc" -eq 0 ] || has "$TMP/s-names.out" '^app: stats tick=300 '; hasnt "$TMP/s-names.err" 'gd-init failed|poisoned|panicked' && has "$TMP/s-names.out" '^app: stats tick=300 ' && echo 0 || echo 1) "$(why "$TMP/s-names")"
tamper shape "d['transcript'] = 'not an array'; d['characters'] = {'x': 1}; d['match-n'] = 'many'"
verdict "[ENFORCED] a snapshot of the wrong shape is ignored (app: snapshot-ignored) and the app starts fresh" \
  $(starts "$TMP/s-shape" && has "$TMP/s-shape.out" '^app: snapshot-ignored' && has "$TMP/s-shape.out" '^app: match-start id=m-1 ' && echo 0 || echo 1) "$(why "$TMP/s-shape")"
tamper match "d['match'] = {'state': {'bogus': True}, 'log': [], 'version': 3}"
verdict "[ENFORCED] a snapshot whose match is nonsense: the restore fails cleanly (app: restore-failed) and a new match starts" \
  $(starts "$TMP/s-match" && has "$TMP/s-match.out" '^app: restore-failed' && has "$TMP/s-match.out" '^app: match-start ' && echo 0 || echo 1) "$(why "$TMP/s-match")"
tamper gone "d['game-id'] = 'uninstalled-game'; d['room-id'] = 'demolished'; d['opponent-id'] = 'departed'"
verdict "[ENFORCED] a snapshot naming a game, room and opponent that are no longer installed: the Den, a resident and a new match instead" \
  $(starts "$TMP/s-gone" && has "$TMP/s-gone.out" '^app: restore-skipped game-unavailable' && has "$TMP/s-gone.out" '^app: match-start id=m-[0-9]+ game=backgammon room=den opponent=professor ' && echo 0 || echo 1) "$(grep -E 'restore|match-start' "$TMP/s-gone.out" | head -2 | tr '\n' '|') $(why "$TMP/s-gone")"
tamper json "d = '{ this is not json'"
verdict "[ENFORCED] a snapshot row that is not JSON does not stop the host from starting" \
  $(hasnt "$TMP/s-json.err" 'poisoned|panicked' && has "$TMP/s-json.out" '^app: match-start id=m-1 ' && echo 0 || echo 1) "exit $rc; $(head -2 "$TMP/s-json.err" | cut -c1-160 | tr '\n' '|')"
tamper schema "d['schema'] = 99"
verdict "[ENFORCED] a snapshot of another schema version is ignored, not misread" $(starts "$TMP/s-schema" && hasnt "$TMP/s-schema.out" '^app: restore v=' && echo 0 || echo 1) "$(why "$TMP/s-schema")"
fi

# ---------------------------------------------------------------------------------
if want outbound; then
echo "== outbound: what leaves the machine by default (security.md section 5, INIT section 6)"
# Real providers (--live-services), GAMINGDEN_LLM unset, a provider key present. If the
# default ever became a cloud adapter again the request would go to a closed local port
# (ANTHROPIC_BASE_URL), never to the network. Speech is forced silent for the test.
env -u GAMINGDEN_LLM -u GAMINGDEN_LLM_URL -u ANTHROPIC_AUTH_TOKEN ANTHROPIC_API_KEY=sk-test-not-a-key ANTHROPIC_BASE_URL=http://127.0.0.1:9 GAMINGDEN_TTS=none \
  "$G" script tests/app/chat.jsonl --root "$ROOT" --seed $SEED --set trace=yes --live-services > "$TMP/outbound.out" 2> "$TMP/outbound.err"; rc=$?
done_=$(grep -E '^app: stats ' "$TMP/outbound.out" | tail -1 | sed -E 's/.* inference-completed=([0-9]+).*/\1/')
failed_=$(grep -E '^app: stats ' "$TMP/outbound.out" | tail -1 | sed -E 's/.* inference-failed=([0-9]+).*/\1/')
verdict "[ENFORCED] with GAMINGDEN_LLM unset and a provider key in the environment, inference is the none adapter: ${failed_:-?} requests answered unavailable, ${done_:-?} completed, the character answers with an authored line" \
  $([ "$rc" -eq 0 ] && [ "${done_:-1}" -eq 0 ] && [ "${failed_:-0}" -ge 1 ] && hasnt "$TMP/outbound.out" 'Fake reply' && has "$TMP/outbound.out" '^app: say t=[0-9]+ Jerome: ' && hasnt "$TMP/outbound.err" 'curl|api\.anthropic|127\.0\.0\.1' && echo 0 || echo 1) "exit $rc; $(grep -E '^app: stats' "$TMP/outbound.out" | tail -1 | cut -c1-160); $(head -2 "$TMP/outbound.err" | cut -c1-160)"
verdict "[ENFORCED] the provider key does not appear in the log or the output" $(! grep -rq 'sk-test-not-a-key' "$TMP/outbound.out" "$TMP/outbound.err" && echo 0 || echo 1)
fi

summary security
