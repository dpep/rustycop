#!/bin/sh
# Runs rustycop's hook. If rustycop is missing, or too old to have one, the user hears how to get it: once per session,
# and only after an edit of a Ruby file in a project with .rubocop.yml.

exec 3>&1
error=$(rustycop --claude-hook 2>&1 >&3)
status=$?
case $status in
  127) why="isn't installed" how="gem install rustycop" ;;
  2) why="is too old for its plugin" how="gem update rustycop" ;;
  *)
    [ -z "$error" ] || printf '%s\n' "$error" >&2
    exit $status
    ;;
esac

# Neither the shell nor an old rustycop has read it.
event=$(cat)
field() { printf '%s' "$event" | grep -o "\"$1\": *\"[^\"]*\"" | head -n 1 | cut -d '"' -f 4; }

dir=$(field file_path)
case $dir in
  *.rb | *.rake | *.gemspec | */Gemfile | */Rakefile) ;;
  *) exit 0 ;;
esac
until [ -f "$dir/.rubocop.yml" ]; do
  [ -n "$dir" ] && [ "$dir" != "$CLAUDE_PROJECT_DIR" ] || exit 0
  dir=${dir%/*}
done
mkdir "${TMPDIR:-/tmp}/rustycop-missing-$(field session_id)" 2> /dev/null || exit 0

printf '{"systemMessage": "%s"}\n' "RustyCop $why, so the Ruby that Claude edits isn't checked. To get it, run: $how"
