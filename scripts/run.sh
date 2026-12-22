#!/bin/sh
# Build the host if needed and open GamingDen. Extra arguments go to `gdhost run`.
#   GAMINGDEN_LLM   none (default) | auto | claude-cli | anthropic | openai | fake
#                   Nothing leaves this machine unless you choose a provider here.
#   GAMINGDEN_USER  your name in the room (default Jerome)
set -eu
cd "$(dirname "$0")/.."
if [ -z "${GAMINGDEN_PSAVATAR:-}" ] && [ -d ../psavatar/target ]; then
  GAMINGDEN_PSAVATAR="$(cd ../psavatar && pwd)"; export GAMINGDEN_PSAVATAR
fi
cargo build --release --locked --manifest-path host/Cargo.toml
exec host/target/release/gdhost run --root . --set "user=${GAMINGDEN_USER:-Jerome}" "$@"
