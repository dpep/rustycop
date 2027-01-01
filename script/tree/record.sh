#!/usr/bin/env bash
# Records RuboCop's trees, and what its node methods answer, for the snippets in
# tests/tree. The `tree` test compares ours with them. Needs Bundler to find RuboCop 1.93.0 (BUNDLE_GEMFILE).
set -euo pipefail
cd "$(dirname "$0")/../.."
for file in tests/tree/*.rb; do
  bundle exec ruby script/tree/dump.rb 4.0 "$file" | tail -n +2 > "${file%.rb}.tree"
  bundle exec ruby script/tree/views.rb 4.0 "$file" > "${file%.rb}.views"
done
