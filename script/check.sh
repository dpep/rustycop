#!/usr/bin/env bash
# The gate: CI and humans run the same command. Checks the tree it lives in.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
./script/cops.py --check
cargo fmt --check
cargo clippy --all-targets --quiet -- -D warnings
# One run tells of all that fails.
cargo test --quiet --no-fail-fast
