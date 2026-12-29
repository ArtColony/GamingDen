#!/bin/sh
# Open GamingDen on a Chromebook (Linux development environment), also from a USB drive.
# Extra arguments go to `gdhost run`, for example --fresh.
#   GAMINGDEN_DATA  where matches and memories are kept (default data/ in this checkout,
#                   which git ignores, so they travel with the drive)
#   GAMINGDEN_USER  your name in the room (default Jerome)
#   GAMINGDEN_BUILD where build files go (default ~/.cache/gamingden/target; safe to delete)
#   GAMINGDEN_LLM   who writes the replies: claude-cli (default here if the `claude` command
#                   is installed: Claude Haiku on your own account; the conversation, the
#                   game and saved notes are sent to Anthropic) or none (ready-made lines); others in scripts/run.sh
# Voices need flite: sudo apt install flite
set -eu
cd "$(dirname "$0")/.."
# Not target/release: a Mac may build there when the drive is plugged into it.
bin="host/target/chromebook-$(uname -m)/gdhost"

if [ ! -x "$bin" ] || [ -n "$(find host/src host/Cargo.toml host/Cargo.lock -newer "$bin" | head -n 1)" ]; then
  # Compiling on a removable drive takes many times longer, so the build files (about 1 GB,
  # kept to make the next build quick) go to the internal disk and the program to the checkout.
  command -v cargo >/dev/null 2>&1 || { echo "chromebook: cargo not found. Install Rust (https://rustup.rs)." >&2; exit 1; }
  build="${GAMINGDEN_BUILD:-${XDG_CACHE_HOME:-$HOME/.cache}/gamingden/target}"
  echo "chromebook: building the host in $build (a few minutes the first time)"
  mkdir -p "$(dirname "$bin")"
  : > "$bin.started"
  CARGO_TARGET_DIR="$build" cargo build --release --locked --manifest-path host/Cargo.toml
  cp "$build/release/gdhost" "$bin.new"
  # Dated from the start of the build, so a source edited during it is built next time.
  touch -r "$bin.started" "$bin.new"
  mv -f "$bin.new" "$bin"
fi

GAMINGDEN_DATA="${GAMINGDEN_DATA:-$PWD/data}"; export GAMINGDEN_DATA
if [ -z "${GAMINGDEN_LLM+set}" ] && [ -z "${GAMINGDEN_LLM_URL:-}" ] && command -v claude >/dev/null 2>&1; then
  GAMINGDEN_LLM=claude-cli; export GAMINGDEN_LLM
fi
case "$(printf %s "${GAMINGDEN_LLM:-}" | tr '[:upper:]' '[:lower:]')" in
  claude-cli|anthropic|auto)
    echo "chromebook: characters may answer through Claude (GAMINGDEN_LLM=$GAMINGDEN_LLM). What you type, the state of the"
    echo "  game and the characters' saved notes about you are sent to Anthropic. GAMINGDEN_LLM=none turns this off." ;;
esac
command -v flite >/dev/null 2>&1 || echo "chromebook: no voices; for them, sudo apt install flite"

# Under X11: clicks were checked there on a Chromebook, and not under its Wayland.
unset WAYLAND_DISPLAY
exec "$bin" run --root . --set "user=${GAMINGDEN_USER:-Jerome}" "$@"
