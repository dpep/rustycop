#!/bin/sh
# RuboCop, for rustycop to start. Keeps what the two told each other in a directory of $RECORD for each start.
bundle exec rubocop "$@"
status=$?
dir=${2%/*}
[ -e "$dir/hello" ] || exit $status # It ran the whole command.
start=1
while ! mkdir "$RECORD/$start"; do start=$((start + 1)); done 2> /dev/null
cp "$dir"/hello "$dir"/results "$dir"/work* "$RECORD/$start"
exit $status
