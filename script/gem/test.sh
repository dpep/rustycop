#!/bin/sh
# Installs a gem and runs it. One that is built for a platform has to do without Rust.
#
# usage: script/gem/test.sh GEM, with RUSTYCOP_CRATE=DIR for the source gem
set -eu
gem=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

[ -n "${RUSTYCOP_CRATE:-}" ] || export CARGO=/no/cargo
export GEM_HOME="$work/gems" GEM_PATH="$work/gems"
gem install --local --no-document "$gem"
PATH="$work/gems/bin:$PATH"

rustycop --version
echo 'x = "a"' > a.rb
status=0
rustycop --no-fallback --disable-pending-cops --only Style/StringLiterals -f emacs a.rb > out || status=$?
cat out
[ "$status" = 1 ]
grep -q 'a.rb:1:5: C: \[Correctable\] Style/StringLiterals' out
du -h "$gem" "$work"/gems/gems/rustycop-*/libexec/bin/rustycop
