#!/bin/sh
# Stands in for a RuboCop that was recorded: next to it are its `hello` and a block for each part and file.
here=${0%/*}
dir=${2%/*}
echo start >> "$here/log"
root=$(pwd -P)
cp "$here/hello" "$dir/part"
mv "$dir/part" "$dir/hello"
round=1
while :; do
  while [ ! -e "$dir/work$round" ]; do sleep 0.01; done
  [ -s "$dir/work$round" ] || exit 0
  while IFS='	' read -r part path _; do
    cat "$here/$part $(echo "${path#"$root"/}" | tr / %)" || exit 1
  done < "$dir/work$round" >> "$dir/results"
  echo done >> "$dir/results"
  round=$((round + 1))
done
