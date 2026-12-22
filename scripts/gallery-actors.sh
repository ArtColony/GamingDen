#!/bin/sh
# scripts/gallery-actors.sh: real renders of sdk/actor.ps for every avatar under cast/.
#   gallery/actors/strip-<id>.png   12 poses from a scripted 6 s performance
#                                   (idle, listening, surprised, speaking visemes, chuckle)
#   gallery/actors/quartet.png      four actors mid-performance on one page
# Needs python3 (reads the motion block of cast/<id>/avatar.json). Run from anywhere.
set -e
cd "$(dirname "$0")/.."
PSCAT="${PSCAT:-.tools/bin/pscat}"
OUT=gallery/actors
TMP=$(mktemp -d "${TMPDIR:-/tmp}/gd-actors.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

# personas.ps: one inline persona per avatar package, motion from its avatar.json
python3 - "$TMP/personas.ps" <<'PY'
import json, glob, os, sys
ids = []
with open(sys.argv[1], "w") as f:
    f.write("/GalleryPersonas <<\n")
    for load in sorted(glob.glob("cast/*/load.ps")):
        d = os.path.dirname(load); i = os.path.basename(d)
        meta = {}
        try: meta = json.load(open(os.path.join(d, "avatar.json")))
        except Exception: pass
        m = meta.get("motion") or {}
        name = str(meta.get("name", i)).replace("(", "").replace(")", "").replace("\\", "")
        f.write("  /%s << /id /%s /avatar /%s /name (%s) /motion << /amplitude %s /speed %s /smile %s /period %s /lid %s >> >>\n"
                % (i, i, i, name, m.get("amplitude", 1), m.get("speed", 1), m.get("smile", 0), m.get("period", 4), m.get("lid", 0)))
        ids.append(i)
    f.write(">> def\n/GalleryIds [ %s ] def\n" % " ".join("/" + i for i in ids))
print(" ".join(ids))
PY
IDS=$(sed -n 's/^\/GalleryIds \[ \(.*\) \] def$/\1/p' "$TMP/personas.ps" | tr -d '/')

cat > "$TMP/common.ps" <<'PS'
(lib/oop.ps) run (lib/canvas.ps) run (sdk/base.ps) run (sdk/actor.ps) run
/Line [ [0 /mid] [90 /AA] [240 /MBP] [330 /O] [520 /EE] [680 /FV] [770 /AA] [930 /mid]
        [1040 /O] [1220 /MBP] [1300 /EE] [1480 /AA] [1650 /mid] [1760 /rest] ] def
/label { % string x y --
  moveto /Helvetica findfont 11 scalefont setfont 0.25 0.22 0.3 setrgbcolor show
} def
PS

for id in $IDS; do
  cat > "$TMP/strip.ps" <<PS
($TMP/common.ps) run ($TMP/personas.ps) run
/Cell 220 def /Cols 6 def /Gap 8 def /LabelH 22 def
/PageW Cols Cell Gap add mul Gap add def /PageH 2 Cell LabelH add Gap add mul Gap add def
<< /PageSize [PageW PageH] >> setpagedevice
0.93 0.90 0.84 setrgbcolor 0 0 PageW PageH rectfill
/host << /w PageW /h PageH >> /new Surface send def
/a << /persona GalleryPersonas /$id get /canvas-parent null /box [0 0 Cell Cell] /seed 20261222 >> /new Actor send def
% the script: tick -> what happens
/script <<
  30 { /state /listening 1 10 /cue a send  900 400 /look-at a send }
  62 { /expression /surprised 1 28 /cue a send  /gesture /lean 0.8 24 /cue a send }
  94 { /state /speaking 1 6 /cue a send  /look-idle a send
       << /text (Well, that was a bold move.) /duration 1900 /visemes Line /envelope [ ] /started 0 >> /speak a send }
  154 { /state /idle 1 10 /cue a send  /chuckle /perform a send }
>> def
/frames [ [14 (idle)] [36 (listening)] [52 (listening)] [68 (surprised)] [76 (surprised)] [99 (speaking AA)]
          [103 (speaking MBP)] [106 (speaking O)] [118 (speaking AA)] [133 (speaking EE)] [162 (chuckle)] [172 (chuckle)] ] def
/fi 0 def
1 1 180 {
  /t exch def
  1 /tick a send
  script t known { script t get exec } if
  fi frames length lt { frames fi get 0 get t eq {
    /cx fi Cols mod Cell Gap add mul Gap add def
    /cy PageH 1 fi Cols idiv add Cell LabelH add Gap add mul sub LabelH add def
    0.99 0.97 0.93 setrgbcolor cx cy Cell Cell rectfill
    gsave cx cy translate /paint /canvas a send send grestore
    frames fi get 1 get ( t=) gd-concat t gd-str gd-concat cx 4 add cy 15 sub label
    /fi fi 1 add def
  } if } if
} for
showpage
PS
  "$PSCAT" --read-root . --read-root "$TMP" --png "$OUT/strip-$id.png" "$TMP/strip.ps"
done

cat > "$TMP/quartet.ps" <<PS
($TMP/common.ps) run ($TMP/personas.ps) run
<< /PageSize [1280 420] >> setpagedevice
/host << /w 1280 /h 420
   /draw { 0.16 0.14 0.24 setrgbcolor 0 0 w h rectfill
           0.22 0.19 0.31 setrgbcolor 0 0 w 120 rectfill
           0.30 0.25 0.36 setrgbcolor 0 118 w 3 rectfill } >> /new Surface send def
/pick-id { GalleryIds exch GalleryIds length mod get } def
/styles-of { Avatar begin describe /styles get end } def
/seat { % index -- actor
  4 dict begin /i exch def /id i pick-id def
  << /persona GalleryPersonas id get /canvas-parent host /box [ 40 i 310 mul add 50 290 290 ] /seed 100 i 37 mul add
     % a repeated avatar gets another style so the four differ
     i GalleryIds length ge { /style /print } if >> /new Actor send
  end
} def
/q [ 0 seat 1 seat 2 seat 3 seat ] def
/each { q exch forall } def
90 { { 1 exch /tick exch send } each } repeat
% 0 speaks; 1 listens to 0; 2 is surprised and looks at the board; 3 chuckles
/state /speaking 1 6 /cue q 0 get send
<< /text (Double!) /duration 1900 /visemes Line >> /speak q 0 get send
/state /listening 1 8 /cue q 1 get send  185 200 /look-at q 1 get send
/expression /surprised 0.9 40 /cue q 2 get send  /gesture /look-board 1 40 /cue q 2 get send
<< /board [640 -200] >> /set-targets q 2 get send
/chuckle /perform q 3 get send  /state /thinking 0.6 8 /cue q 3 get send
13 { { 1 exch /tick exch send } each } repeat
/paint host send
showpage
PS
"$PSCAT" --read-root . --read-root "$TMP" --png "$OUT/quartet.png" "$TMP/quartet.ps"
ls -l "$OUT"
