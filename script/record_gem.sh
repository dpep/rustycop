#!/usr/bin/env bash
# Records the answers of a gem's cops to its own specs into tests/fixtures/GEM, and to our examples in
# tests/fixtures/ours-GEM, as script/record.sh does for RuboCop's. What its cops say of themselves goes to
# src/gems/GEM.tsv.
#
# usage: script/record_gem.sh rubocop-rspec <checkout at the tag that src/versions.rs names> [--ours]
#
# Needs Ruby 3.4 and, the first time, rubygems.org. Gems go to BUNDLE_PATH, by default target/record/gems.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
usage="usage: script/record_gem.sh GEM <checkout> [--ours]"
export RECORD_GEM=${1:?$usage}
export RUBOCOP_SRC=${2:?$usage}
RUBOCOP_SRC=$(cd "$RUBOCOP_SRC" && pwd)
rubocop=$(sed -n 's/.*REFERENCE: &str = "\(.*\)";/\1/p' "$root/src/versions.rs")
tag=v$(sed -n "/name: \"$RECORD_GEM\"/,/reference:/s/.*reference: \"\(.*\)\",/\1/p" "$root/src/versions.rs")
work=$root/target/record/$RECORD_GEM
mkdir -p "$work"
if [[ $(git -C "$RUBOCOP_SRC" describe --tags --exact-match 2>/dev/null) != "$tag" ]]; then
  echo "record: $RUBOCOP_SRC is not at $RECORD_GEM $tag" >&2
  exit 2
fi

export BUNDLE_GEMFILE=$work/Gemfile
export BUNDLE_PATH=${BUNDLE_PATH:-$root/target/record/gems}
export BUNDLE_APP_CONFIG=$work/.bundle
export RECORD_TO=$work/raw.jsonl
export TZ=UTC LANG=en_US.UTF-8 NO_COVERAGE=1
unset PARSER_ENGINE RUBYOPT
{
  cat "$root/script/record/Gemfile"
  echo "gem \"rubocop\", \"$rubocop\""
  echo "gem \"$RECORD_GEM\", path: \"$RUBOCOP_SRC\""
} >"$BUNDLE_GEMFILE"
bundle check >/dev/null || bundle install --quiet

ours=$root/tests/fixtures/ours-$RECORD_GEM
out=$root/tests/fixtures/$RECORD_GEM
mkdir -p "$ours" "$out"
cd "$RUBOCOP_SRC"
if [[ ${3-} != --ours ]]; then
  if ! bundle exec rspec -r "$root/script/record/hook.rb" spec/rubocop/cop --order defined --format progress \
    >"$work/rspec.log" 2>&1; then
    tail -50 "$work/rspec.log" >&2
    echo "record: the specs of $RECORD_GEM failed, nothing recorded; see $work/rspec.log" >&2
    exit 1
  fi
  cp ./*LICENSE* "$out/LICENSE.md"
  cp config/default.yml "$out/"
  bundle exec ruby -I "$root/script/record" "$root/tests/config/cops.rb" >"$root/src/gems/$RECORD_GEM.tsv"
  bundle exec ruby "$root/script/record/build.rb" "$RECORD_TO" "$out"
fi
exec bundle exec ruby "$root/script/record/ours.rb" "$ours"
