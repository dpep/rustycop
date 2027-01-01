#!/bin/sh
# RuboCop, for rustycop to start. Keeps what the two told each other in $RECORD.
bundle exec rubocop "$@"
status=$?
dir=${2%/*}
cp "$dir"/hello "$dir"/results "$dir"/work* "$RECORD"
exit $status
