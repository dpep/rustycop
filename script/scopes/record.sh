#!/usr/bin/env bash
# Records the variables RuboCop finds in the snippets in tests/scopes. The `scopes`
# test compares ours with them. Needs Bundler to find RuboCop 1.93.0 (BUNDLE_GEMFILE).
set -euo pipefail
cd "$(dirname "$0")/../.."
for file in tests/scopes/*.rb; do
  bundle exec ruby script/scopes/dump.rb 4.0 "$file" | tail -n +2 > "${file%.rb}.scopes"
done
# An invalid snippet tests nothing.
! grep -l '^!' tests/scopes/*.scopes
