#!/bin/sh
# Builds the program for a gem that needs no Rust where it is installed, and puts it into libexec.
#
# usage: script/gem/build.sh PLATFORM, then RUSTYCOP_PLATFORM=PLATFORM gem build rustycop.gemspec
#
# A Linux platform is built in a container of this machine's architecture: gnu with a glibc of 2018, as the program
# needs at least the one that it was built with, and musl as a static program.
set -eu
cd "$(dirname "$0")/../.."
root=$(pwd)
export CARGO_PROFILE_RELEASE_STRIP=symbols

case $1 in
arm64-darwin) target=aarch64-apple-darwin ;;
x86_64-darwin) target=x86_64-apple-darwin ;;
*-linux-gnu)
  image=quay.io/pypa/manylinux_2_28_${1%%-*}
  # shellcheck disable=SC2016 # For the container's shell.
  setup='curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null && . "$HOME/.cargo/env"'
  ;;
*-linux-musl)
  image=rust:alpine
  setup='apk add --no-cache musl-dev >/dev/null'
  ;;
*) echo "no such platform: $1" >&2; exit 2 ;;
esac

rm -rf libexec
mkdir -p libexec/bin
if [ -n "${target:-}" ]; then
  MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release --locked --target "$target"
  cp "${CARGO_TARGET_DIR:-target}/$target/release/rustycop" libexec/bin/
else
  docker run --rm -v "$root:/src:ro" -v "$root/libexec:/out" -w /src -e CARGO_PROFILE_RELEASE_STRIP \
    -e CARGO_TARGET_DIR=/tmp/target "$image" \
    sh -c "$setup && cargo build --release --locked && cp /tmp/target/release/rustycop /out/bin/"
fi
