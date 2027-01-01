#!/usr/bin/env bash
# Compares the variables we find with the ones RuboCop's VariableForce finds, over the files named on
# stdin, and prints the paths that differ.
#
#   git -C some/project ls-files '*.rb' | script/scopes/compare.sh 3.4
#
# Paths are relative to the current directory. Needs Bundler to find RuboCop
# 1.93.0 (BUNDLE_GEMFILE).
set -euo pipefail
version=${1:?usage: compare.sh RUBY_VERSION < paths}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cargo build --quiet --release --example scopes_dump --manifest-path "$here/../../Cargo.toml"
cat > "$work/paths"
bundle exec ruby "$here/dump.rb" --digest "$version" - < "$work/paths" > "$work/theirs"
"$here/../../target/release/examples/scopes_dump" --digest "$version" - < "$work/paths" > "$work/ours"
# An empty run must not pass for agreement.
test -s "$work/theirs"
status=0
diff "$work/theirs" "$work/ours" > "$work/diff" || status=1
sed -n 's/^< [0-9]* [0-9]* //p' "$work/diff"
echo "$(wc -l < "$work/paths") files, $(grep -c '^<' "$work/diff" || true) differ" >&2
exit $status
