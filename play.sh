#!/bin/sh
# Builds Two-up when needed and starts it.
cd "$(dirname "$0")" || exit 1
cargo build --release --quiet && exec ./target/release/two-up "$@"
