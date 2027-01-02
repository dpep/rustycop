#!/usr/bin/env bash
# Prints the version that the gem and the crate have, and fails if they differ.
#
# usage: script/gem/version.sh [TAG], which then has to be that version too
set -euo pipefail
cd "$(dirname "$0")/../.."

gem=$(ruby -r ./lib/rustycop/version -e 'print Rustycop::VERSION')
crate=$(cargo metadata --no-deps --locked --format-version 1 | jq -r '.packages[] | select(.name == "rustycop").version')
[ "$gem" = "$crate" ] || { echo "the gem is $gem, and the crate is $crate" >&2; exit 1; }
[ "${1:-$gem}" = "$gem" ] || { echo "the tag is $1, and the version is $gem" >&2; exit 1; }
echo "$gem"
