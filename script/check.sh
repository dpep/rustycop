#!/usr/bin/env bash
# The gate: CI and humans run the same command. Checks the tree it lives in.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
./script/cops.py --check
cargo fmt --check
cargo clippy --all-targets --quiet -- -D warnings
# CI would be the first to see code that is only for Linux. Lint needs no C library, so `true` stands in for the compiler.
if [[ $(uname) == Darwin ]]; then
  linux=x86_64-unknown-linux-gnu
  if toolchain=$(rustup which cargo) && rustup target list --installed | grep -qx "$linux"; then
    PATH="$(dirname "$toolchain"):$PATH" CC_x86_64_unknown_linux_gnu=true AR_x86_64_unknown_linux_gnu=true \
      cargo clippy --target "$linux" --all-targets --quiet -- -D warnings
  else
    echo "check: code for Linux isn't linted; \`rustup target add $linux\` has it done here too" >&2
  fi
fi
# One run tells of all that fails.
cargo test --quiet --no-fail-fast
