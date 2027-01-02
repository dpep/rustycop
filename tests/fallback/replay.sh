#!/bin/sh
# Stands in for a RuboCop that was recorded: next to it is a directory for each start, with its `hello` and a
# block for each part and file.
dir=${2%/*}
echo start >> "${0%/*}/log"
here=${0%/*}/$(grep -c start "${0%/*}/log")
root=$(pwd -P)
cp "$here/hello" "$dir/part" || exit 1 # Not recorded, or the whole command.
mv "$dir/part" "$dir/hello"
round=1
while :; do
  while [ ! -e "$dir/work$round" ]; do sleep 0.01; done
  [ -s "$dir/work$round" ] || exit 0
  while IFS='	' read -r part path _; do
    [ "$part" = serial ] && continue
    cat "$here/$part $(echo "${path#"$root"/}" | tr / %)" || exit 1
  done < "$dir/work$round" >> "$dir/results"
  echo done >> "$dir/results"
  round=$((round + 1))
done
