#!/bin/sh
# scripts/build-site.sh: build the human-facing site in site/ and check it.
#
#   scripts/build-site.sh              regenerate pages and fragments, copy renders, check links
#   scripts/build-site.sh --diagrams   also re-render site/diagrams/*.ps with pscat (SVG)
#   scripts/build-site.sh --shots      also re-capture the application screenshots (gdhost shot)
#   scripts/build-site.sh --films      also re-render the psanim films (several minutes)
#   scripts/build-site.sh --tests      also run the headless test suites and record their summary lines
#   scripts/build-site.sh --all        all of the above
#
# The plain build needs only sh and python3 (standard library). It reads the status
# table, the compatibility matrix and the roadmap from docs/ (STATUS.md,
# audit/compatibility.md, roadmap/ROADMAP.md), measures the language breakdown of the
# repository, and FAILS (exit 1) if any page refers to a file or anchor that does not
# exist or an image has no alt text. The pages it writes (site/*.html) are static:
# open them from disk or serve them with scripts/preview-site.sh.
set -eu
cd "$(dirname "$0")/.."
PSCAT="${PSCAT:-.tools/bin/pscat}"
diagrams=0; shots=0; films=0; tests=0
for arg in "$@"; do
  case "$arg" in
    --diagrams) diagrams=1 ;;
    --shots) shots=1 ;;
    --films) films=1 ;;
    --tests) tests=1 ;;
    --all) diagrams=1; shots=1; films=1; tests=1 ;;
    -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
    *) echo "build-site.sh: unknown option $arg" >&2; exit 2 ;;
  esac
done

mkdir -p site/assets/diagrams site/assets/shots site/assets/films site/assets/gallery

if [ "$diagrams" = 1 ] || [ -z "$(ls site/assets/diagrams/*.svg 2>/dev/null)" ]; then
  for src in site/diagrams/*.ps; do
    name=$(basename "$src" .ps)
    [ "$name" = kit ] && continue
    "$PSCAT" --read-root . --transparent --svg "site/assets/diagrams/$name.svg" "$src" 2>&1 |
      { grep -v '^pscat: wrote' || true; }
    [ -s "site/assets/diagrams/$name.svg" ] || { echo "build-site.sh: $src did not render" >&2; exit 1; }
    echo "diagram $name.svg"
  done
fi

[ "$shots" = 1 ] && sh site/shots/make.sh
[ "$films" = 1 ] && sh scripts/films.sh

# The engineering page shows what the suites printed. Only their summary lines are kept;
# a failing suite is recorded as such (the site build itself still succeeds: it reports).
if [ "$tests" = 1 ]; then
  T=site/data/test-run.txt
  {
    echo "Run $(date '+%Y-%m-%d %H:%M') on the working tree, $(uname -sm), $("$PSCAT" --version)"
    for cmd in "bash tests/run-rules.sh" "bash tests/oracle/run-diff.sh" "bash tests/actor/run.sh" "bash tests/social/run.sh" \
               "$PSCAT --read-root . --headless tests/personas/check.ps" "$PSCAT --read-root . --headless tests/sdk/kernel_test.ps"; do
      echo "\$ $cmd"
      { sh -c "$cmd" 2>&1 || echo "(exit status $?)"; } |
        grep -E '^(ok|FAIL|RESULT|positions compared|mismatching|\(exit)|^PASS [0-9]|test result' | cut -c1-110 || true
    done
    echo "\$ (cd host && cargo test)"
    { (cd host && cargo test 2>&1) || echo "(exit status $?)"; } | grep -E '^test result|FAILED|\(exit' || true
  } > "$T"
  echo "tests: summary written to $T"
fi

# the films and their posters are rendered into gallery/films/; the site serves copies
if [ -d gallery/films ]; then
  for f in gallery/films/*.mp4 gallery/films/*-poster.png gallery/films/*-sheet.png; do
    [ -f "$f" ] && cp "$f" site/assets/films/
  done
fi

python3 site/tools/build.py
