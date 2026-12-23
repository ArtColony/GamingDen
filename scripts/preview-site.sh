#!/bin/sh
# scripts/preview-site.sh: serve site/ on this machine and print the address.
#
#   scripts/preview-site.sh          build, then serve on http://127.0.0.1:8640/
#   PORT=9000 scripts/preview-site.sh
#   scripts/preview-site.sh --no-build
#
# Nothing is published: the server listens on the loopback address only. Stop it with
# Ctrl-C. The pages also open straight from disk (site/index.html); a server is only
# needed for browsers that refuse to play a local video.
set -eu
cd "$(dirname "$0")/.."
PORT="${PORT:-8640}"
[ "${1:-}" = "--no-build" ] || sh scripts/build-site.sh
echo "GamingDen site: http://127.0.0.1:$PORT/   (Ctrl-C to stop)"
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory site
