#!/bin/sh
# Regenerate the character proofs: gallery/characters/<id>-sheet.png, cast/<id>/preview.png
# and gallery/characters/lineup.png. Run from anywhere; needs .tools/bin/pscat (0.8.0).
#   scripts/gallery-characters.sh            all GamingDen characters
#   scripts/gallery-characters.sh professor  one or more ids (lineup is always redrawn)
set -eu
cd "$(dirname "$0")/.."
PSCAT="${PSCAT:-.tools/bin/pscat}"
OUT=gallery/characters
mkdir -p "$OUT"
OURS="professor sophia pekoe"
IDS="${*:-$OURS}"

for id in $IDS; do
  [ -f "cast/$id/load.ps" ] || { echo "skip $id: no cast/$id/load.ps" >&2; continue; }
  # proof sheet
  printf '/SheetActor /%s def (cast/%s/load.ps) run (scripts/character-sheet.ps) run\n' "$id" "$id" |
    "$PSCAT" --read-root . --png "$OUT/$id-sheet.png" -
  # catalog preview: 192 square, view 1, smile .52, asym .32, gx -.5, preferred style
  printf '<< /PageSize [192 192] >> setpagedevice (cast/%s/load.ps) run
Avatar begin 0 0 192 192 /%s /auto << /view 1 /smile .52 /asym .32 /gx -.5 >> draw end showpage\n' "$id" "$id" |
    "$PSCAT" --read-root . --png "cast/$id/preview.png" -
  # 300 px transparent portrait, for compositing checks
  printf '<< /PageSize [300 300] >> setpagedevice (cast/%s/load.ps) run
Avatar begin 0 0 300 300 /%s /auto << /expression /happy /intensity .7 /gx -.3 /transparent true >> draw end showpage\n' "$id" "$id" |
    "$PSCAT" --read-root . --transparent --png "$OUT/$id-transparent.png" -
done

# lineup: every catalog character in one interpreter, 300 px each, transparent over a mid-tone
"$PSCAT" --read-root . --png "$OUT/lineup.png" - <<'PS'
<< /PageSize [900 600] >> setpagedevice
(cast/professor/load.ps) run (cast/sophia/load.ps) run (cast/pekoe/load.ps) run
(cast/companion/load.ps) run (cast/concierge/load.ps) run (cast/machine/load.ps) run
.47 .5 .52 setrgbcolor 0 0 900 600 rectfill
.4 .43 .46 setrgbcolor 0 0 900 300 rectfill
Avatar begin
  0 300 300 300 /professor /auto << /expression /dry /gx .5 /transparent true >> draw
300 300 300 300 /sophia    /auto << /expression /skeptical /gx -.4 /transparent true >> draw
600 300 300 300 /pekoe     /auto << /expression /happy /gx -.5 /transparent true >> draw
  0   0 300 300 /companion /auto << /expression /happy /intensity .6 /gx .5 /transparent true >> draw
300   0 300 300 /concierge /auto << /expression /dry /transparent true >> draw
600   0 300 300 /machine   /auto << /expression /surprised /intensity .5 /gx -.5 /transparent true >> draw
end showpage
PS

# avatar.json against the schema's structural rules (no external validator needed)
python3 - $IDS <<'PY'
import json, re, sys
schema = json.load(open("docs/schemas/avatar.schema.json"))
ok = True
for i in sys.argv[1:]:
    try:
        a = json.load(open(f"cast/{i}/avatar.json"))
    except FileNotFoundError:
        continue
    errs = []
    errs += [f"missing {k}" for k in schema["required"] if k not in a]
    errs += [f"unknown {k}" for k in a if k not in schema["properties"]]
    if a.get("id") != i: errs.append("id differs from directory")
    if a.get("views") != [0, 1]: errs.append("views")
    if a.get("bounds") != [-160, -160, 160, 160]: errs.append("bounds")
    deps = a.get("dependencies", [])
    if deps[:3] != ["core", "expressions", "features/face"]: errs.append("dependency prefix")
    if [d[7:] for d in deps[3:]] != a.get("styles"): errs.append("styles differ from style dependencies")
    if a.get("preferred") not in a.get("styles", []): errs.append("preferred not in styles")
    need = schema["properties"]["controls"]["required"]
    errs += [f"control {k}" for k in need if k not in a.get("controls", {})]
    for k, v in a.get("controls", {}).items():
        want = [0, 1] if k in ("view", "jaw", "roundness", "blink", "tongue") else [-1, 1]
        if v != want: errs.append(f"range {k}")
    if sorted(a.get("anchors", {})) != ["gaze", "leftEye", "neck", "prop", "rightEye"]: errs.append("anchors")
    loader = [m for m in re.findall(r"\((.*?)\) run", open(f"cast/{i}/load.ps").read())]
    want = [f"lib/{d}.ps" for d in deps] + [f"cast/{i}/model.ps"]
    if loader != want: errs.append(f"load.ps order {loader} != {want}")
    print(f"avatar.json {i}: " + ("ok" if not errs else "FAIL " + "; ".join(errs)))
    ok = ok and not errs
sys.exit(0 if ok else 1)
PY
echo "wrote $OUT/"
