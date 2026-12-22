#!/bin/sh
# Build the host if needed and open GamingDen. Extra arguments go to `gdhost run`.
set -eu
cd "$(dirname "$0")/.."

cargo build --release --locked --manifest-path host/Cargo.toml
exec host/target/release/gdhost run --root . "$@"
