#!/bin/sh
# Linux: builds the tools when they are not built or are out of date, then runs `sb4` from this
# checkout with what it is given. `sh sb4.sh build` builds everything from extracted/; see README.md.
set -e
cd "$(dirname "$0")"
cargo build --release --quiet -p sb4
exec target/release/sb4 "$@"
