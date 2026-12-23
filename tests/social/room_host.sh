#!/usr/bin/env bash
# tests/social/room_host.sh: sdk/room.ps on gdhost and its SQLite store, one process after
# another. Run by tests/social/run.sh. Needs gdhost (bash scripts/setup.sh) and python3.
set -u
. "$(dirname "$0")/../lib.sh"
[ -x "$G" ] || { echo "FAIL  room_host: $G not found; run bash scripts/setup.sh"; exit 2; }
W="$TMP/room-host"; rm -rf "$W"; mkdir -p "$W/root"
# The host reads files under its root only, so the test application gets a root of its own.
cp tests/social/roomhost/app.ps tests/social/roomhost/manifest.toml "$W/root/"
cp -R sdk rooms personas "$W/root/"
ticks 40 > "$W/ticks.jsonl"

run() { # OUT DATA ARGS...
  local out="$W/$1" data="$W/$2"; shift 2
  "$G" script "$W/ticks.jsonl" --root "$W/root" --data "$data" --save-at-end "$@" > "$out.out" 2> "$out.err"; rc=$?
}
db() { # DATA PYTHON-EXPRESSION     c: the database; inst(room), seqs(room): what is stored
  python3 - "$W/$1/gamingden.db" "$2" <<'PY'
import sqlite3, json, sys
c = sqlite3.connect(sys.argv[1])
def raw(room): return c.execute("select json from kv where ns='rooms' and key=?", (f"room-{room}-1",)).fetchone()[0]
def inst(room): return json.loads(raw(room))
def log(room): return [json.loads(r[0]) for r in c.execute("select json from logs where log=? order by seq", (f"room:room-{room}-1",))]
def seqs(room): return [r["seq"] for r in log(room)]
print(eval(sys.argv[2]))
PY
}
store() { # DATA TEXT     put this text where the Den is stored
  python3 - "$W/$1/gamingden.db" "$2" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1])
assert c.execute("update kv set json=? where ns='rooms' and key='room-den-1'", (sys.argv[2],)).rowcount == 1
c.commit()
PY
}
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "want: $3 | got: $2 | $(why "$W/$last")"; fi; }
line() { grep -E '^(app: )?room |^room ' "$W/$1.out" | head -1; }

last=a; run a data --set play=yes
is "host: a new room" "$(line a)" "room room-den-1 status=new reason=none visits=1 seat=nobody match=none residents=2 matches=0"
clean "$W/a"; verdict "host: the first process ends without an error" $? "$(why "$W/a")"
is "host: a burst of 100 events in one dispatch, and one logged at the quit, are stored in order" "$(db data 'seqs("den") == list(range(1, 103))')" True
is "host: the instance is saved at the quit with the end of the log" "$(db data 'inst("den")["last-seq"]')" 102

last=b; run b data
is "host: a second process finds the room, its seat, its match and its resident" "$(line b)" "room room-den-1 status=loaded reason=none visits=2 seat=user-jerome match=0.5 residents=2 matches=1"
is "host: /seq goes on in the second process" "$(db data 'seqs("den") == list(range(1, 105))')" True

last=t; run t data --set room=terrace
is "host: the Terrace is another room with the same Sophia" "$(line t)" "room room-terrace-1 status=new reason=none visits=1 seat=nobody match=none residents=1 matches=0"
is "host: and a log of its own" "$(db data 'seqs("terrace")')" "[1, 2]"

last=q; run q quit --set burst=yes; run q quit; run q quit
is "host: 101 events logged in the quit itself: the next session stores what was left" \
  "$(db quit '[r["type"]["$n"] for r in log("den")] == ["entered"] + ["late"]*100 + ["said","entered","said","entered","said"] and seqs("den") == list(range(1, 107))')" True
last=l; run l limits --set limits=yes
is "host: the deepest and the largest event are stored, a deeper one is refused, nothing is held up" \
  "$(db limits '[r["type"]["$n"] for r in log("den")]')" "['entered', 'deep', 'large', 'said']"

n=104
refuse() { # NAME TEXT STATUS REASON-REGEX
  store data "$2"; last=r; run r data
  has "$W/r.out" "^room room-den-1 status=$3 reason=$4 visits=1 " && has "$W/r.out" '^alive at' && [ $rc -eq 0 ]
  verdict "host: $1: refused, and the application goes on" $? "$(line r) | $(why "$W/r")"
  is "host: $1: the record is left as it was" "$(db data 'raw("den")')" "$2"
  n=$((n+2)); is "host: $1: /seq goes on" "$(db data "seqs('den') == list(range(1, $n + 1))")" True
}
refuse "a newer schema" '{"schema":2,"id":"room-den-1","new":true}' refused schema
refuse "a malformed instance" '{"schema":1,"id":"room-den-1","members":7}' refused malformed
refuse "a stored string" '"den"' refused malformed
refuse "text that is not JSON" '{"schema":1,' unavailable "[a-z]*"

last=d; run d denied --deny storage
is "host: storage denied: a room for the session" "$(line d | cut -d' ' -f3-5) $(grep -c 'alive at' "$W/d.out") $rc" "status=unavailable reason=denied visits=1 1 0"
summary room_host
