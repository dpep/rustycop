#!/usr/bin/env bash
# Records RuboCop's answers to its own cop specs into tests/fixtures/rubocop and
# to our examples in tests/fixtures/ours, and the planning table beside the
# research.
#
# usage: script/record.sh <rubocop checkout at v1.93.0> [--ours]
#
# --ours records only our examples, which takes seconds.
#
# Needs Ruby 3.4 and, the first time, rubygems.org. Gems go to BUNDLE_PATH, by
# default target/record/gems. Running it twice gives identical files; CI can
# re-record and fail on a diff.
set -euo pipefail
export RUBOCOP_SRC=${1:?usage: script/record.sh <rubocop checkout at v1.93.0> [--ours]}
RUBOCOP_SRC=$(cd "$RUBOCOP_SRC" && pwd)
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
work=$root/target/record
mkdir -p "$work"

export BUNDLE_GEMFILE=$root/script/record/Gemfile
export BUNDLE_PATH=${BUNDLE_PATH:-$work/gems}
export BUNDLE_APP_CONFIG=$work/.bundle
export RECORD_TO=$work/raw.jsonl
export TZ=UTC LANG=en_US.UTF-8
unset PARSER_ENGINE RUBYOPT

if [[ $(git -C "$RUBOCOP_SRC" describe --tags --exact-match 2>/dev/null) != v1.93.0 ]]; then
  echo "record: $RUBOCOP_SRC is not at v1.93.0" >&2
  exit 2
fi
bundle check >/dev/null || bundle install --quiet

if [[ ${2-} == --ours ]]; then
  cd "$RUBOCOP_SRC"
  exec bundle exec ruby -I lib "$root/script/record/ours.rb" "$root/tests/fixtures/ours"
fi

# The suite must pass: a failing example would be recorded half way.
cd "$RUBOCOP_SRC"
if ! bundle exec rspec -r "$root/script/record/hook.rb" spec/rubocop/cop \
  --exclude-pattern '**/internal_affairs/**' --order defined --format progress \
  >"$work/rspec.log" 2>&1; then
  tail -50 "$work/rspec.log" >&2
  echo "record: RuboCop's own specs failed, nothing recorded; see $work/rspec.log" >&2
  exit 1
fi

cp "$RUBOCOP_SRC/LICENSE.txt" "$root/tests/fixtures/rubocop/LICENSE.txt"
bundle exec ruby -I lib "$root/script/record/build.rb" "$RECORD_TO" "$root/tests/fixtures/rubocop" \
  "$root/docs/internal/research/cop-inventory.tsv"
bundle exec ruby -I lib "$root/script/record/ours.rb" "$root/tests/fixtures/ours"
exec bundle exec ruby -I lib "$root/script/record/todo.rb" "$root/tests/fixtures/rubocop" "$root/tests/fixtures/todo.json"
