#!/usr/bin/env bash
# What RuboCop says of tests/rubycop/project, a project with its own cops, a todo
# file and a config in a subdirectory:
#
#     bundle exec script/rubycop/project.sh > tests/rubycop/project.json
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../tests/rubycop/project"
(rubocop --cache false --only Acme --format json || test $? = 1) | ruby -rjson -e '
  files = JSON.parse($stdin.read)["files"].map do |file|
    offenses = file["offenses"].map { |o| [o["cop_name"], o["location"]["start_line"], o["message"]] }
    "  #{file["path"].to_json}: #{offenses.to_json}"
  end
  puts "{", files.join(",\n"), "}"'
