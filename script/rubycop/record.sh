#!/usr/bin/env bash
# Records RuboCop's answers to rubocop-discourse's own specs into tests/rubycop/discourse,
# with its cops beside them.
#
# usage: script/rubycop/record.sh <rubocop-discourse checkout at v4.6.0>
#
# Needs a bundle (BUNDLE_GEMFILE) with that gem, rspec, and the versions that
# script/record/Gemfile names.
set -euo pipefail
src=$(cd "${1:?usage: script/rubycop/record.sh <rubocop-discourse checkout>}" && pwd)
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
out=$root/tests/rubycop/discourse
mkdir -p "$root/target/record" "$out"
export RECORD_TO=$root/target/record/discourse.jsonl

(cd "$src" && bundle exec rspec -r "$root/script/record/hook.rb" --order defined)
cp -R "$src/lib/rubocop/cop/discourse/." "$out"
cp "$src/LICENSE" "$out/LICENSE"
cd "$src"
exec bundle exec ruby -r rubocop-discourse "$root/script/rubycop/record.rb" "$RECORD_TO" "$out/expected.json"
