#!/usr/bin/env bash
# Says what a release would push to rubygems.org, and pushes it if told to. Skips what is there, so that a release that
# stopped halfway can be run again. The source gem goes last: until then, nobody compiles for want of a gem on its way.
#
# usage: script/gem/push.sh DIR [--push], where DIR has the gems of .github/workflows/gems.yml
set -euo pipefail

dir=$1
mode=${2:-}
case $mode in
"" | --push) ;;
*) echo "no such option: $mode" >&2; exit 2 ;;
esac
version=$("$(dirname "$0")/version.sh")

platforms=(arm64-darwin x86_64-darwin x86_64-linux-gnu x86_64-linux-musl aarch64-linux-gnu aarch64-linux-musl ruby)
file() {
  case $1 in
  ruby) echo "$dir/rustycop-$version.gem" ;;
  *) echo "$dir/rustycop-$version-$1.gem" ;;
  esac
}

# All of them or none.
for platform in "${platforms[@]}"; do
  [ -f "$(file "$platform")" ] || { echo "missing: $(file "$platform")" >&2; exit 1; }
done
found=$(find "$dir" -name '*.gem' | wc -l)
[ "$found" -eq "${#platforms[@]}" ] || { echo "$found gems in $dir, and ${#platforms[@]} are known here" >&2; exit 1; }

# The source gem compiles the crate of its version.
if ! curl -sSf --retry 3 https://index.crates.io/ru/st/rustycop |
  jq -se --arg version "$version" 'any(.[]; .vers == $version and (.yanked | not))' >/dev/null; then
  echo "crates.io has no rustycop $version: run \`cargo publish\` first" >&2
  [ "$mode" != --push ] || exit 1
fi

for platform in "${platforms[@]}"; do
  gem=$(file "$platform")
  url="https://rubygems.org/api/v2/rubygems/rustycop/versions/$version.json?platform=$platform"
  status=$(curl -sS --retry 3 -o /dev/null -w '%{http_code}' "$url")
  case $status in
  200) echo "there already: ${gem##*/}" ;;
  404)
    if [ "$mode" = --push ]; then
      gem push "$gem"
    else
      echo "would push: ${gem##*/}"
    fi
    ;;
  *) echo "rubygems.org answers $status for $url" >&2; exit 1 ;;
  esac
done
