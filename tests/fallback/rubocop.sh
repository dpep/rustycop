#!/bin/sh
# Stands in for a project's RuboCop: says what shim.rb would say, or fails as $FAKE asks.
# Notes each start, and each file it is given, in `log` next to itself.
log=${0%/*}/log
echo start >> "$log"
case $FAKE in
crash) echo "boom: LoadError" >&2; exit 1 ;;
absent) echo "rbenv: rubocop: command not found" >&2; exit 127 ;;
hang) sleep 60 ;;
silent) echo "no offenses here"; exit 0 ;;
esac

is_alone=
case "$*" in *"--cache false"*--out*) is_alone=yes ;; esac
if [ -n "$is_alone" ] && [ -e "${0%/*}/report" ]; then
  # As `--verify` runs it, without us.
  while [ "$1" != --out ]; do shift; done
  cp "${0%/*}/report" "$2"
  exit 1
fi
[ "$1 $2 $3" = "exec rubocop --require" ] && shift 2
[ "$1" = --require ] || { echo "args: $*"; exit 7; }
dir=${2%/*}
read -r _
echo "chatter on stdout"
version=1.93.0
[ -e "${0%/*}/version" ] && version=$(cat "${0%/*}/version")
[ "$FAKE" = old ] && version=1.50.0
cat "$dir/job" > "${0%/*}/job"
cat "$dir/known" > "${0%/*}/known" 2>/dev/null
{
  printf 'version\t%s\n' "$version"
  printf 'config\t%s\n' "$(cat "${0%/*}/enabled")"
  printf 'code\t%s\n' "$(pwd -P)/cops/house.rb"
  [ -e "${0%/*}/facts" ] && cat "${0%/*}/facts"
  printf 'registry\t%s\n' "$(cat "${0%/*}/registry")"
} > "$dir/part"
mv "$dir/part" "$dir/hello"

round=1
while :; do
  while [ ! -e "$dir/work$round" ]; do sleep 0.01; done
  [ -s "$dir/work$round" ] || break
  while IFS='	' read -r part path cops; do
    echo "$part${path:+ }${path##*/}${cops:+ $cops}" >> "$log"
    [ "$part" = serial ] && continue
    [ "$FAKE" = garbage ] && printf 'what\tis this\nend\n'
    [ "$FAKE" = midway ] && [ "${path##*/}" = b.rb ] && { echo "boom: midway" >&2; exit 1; }
    printf 'file\t%s\tinspected\n' "$path"
    grep -n HOUSE "$path" | while IFS=: read -r line _; do
      disabled=false
      sed -n "${line}p" "$path" | grep -q 'rubocop:disable' && disabled=true
      printf 'offense\tHouse/Rule\tconvention\tfalse\t%s\ttrue\t%s\t1\t%s\t5\t0\t5\tNo houses.\n' \
        $disabled "$line" "$line"
    done
    [ "$part" = whole ] && printf 'source\t%s\n' "$(head -1 "$path")"
    [ "$FAKE" = cop_error ] && printf 'error\tAn error occurred while House/Rule cop was inspecting %s.\n' "$path"
    [ "$FAKE" = unsure ] && printf 'allows\tHouse/Rule\tunknown\n'
    [ "$FAKE" = late ] && echo '# Later.' >> "$path"
    [ "$FAKE" = edit ] && echo '# Edited.' >> .rubocop.yml
    printf 'end\n'
  done < "$dir/work$round" >> "$dir/results"
  echo done >> "$dir/results"
  round=$((round + 1))
done
[ "$FAKE" = nonzero ] && { echo "deprecated: something" >&2; exit 3; }
exit 0
