#!/bin/sh
# Set up a checkout: the pinned pscat CLI (for tests and tools) and the host.
set -eu
cd "$(dirname "$0")/.."

PSCAT_VERSION=0.8.0

if ! command -v cargo >/dev/null 2>&1; then
  echo "setup: cargo not found. Install Rust (https://rustup.rs) and run this again." >&2
  exit 1
fi

if [ -x .tools/bin/pscat ] && .tools/bin/pscat --version 2>/dev/null | grep -q "$PSCAT_VERSION"; then
  echo "setup: pscat $PSCAT_VERSION already in .tools/bin"
else
  echo "setup: installing pscat $PSCAT_VERSION into .tools/"
  cargo install pscat --version "$PSCAT_VERSION" --locked --root .tools
fi

echo "setup: building gdhost (release)"
cargo build --release --locked --manifest-path host/Cargo.toml

echo "setup: done. Run the app with scripts/run.sh"
