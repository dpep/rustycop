#!/usr/bin/env python3
"""Compares what script/rubycop/lint.rb and examples/ruby_cops.rs print.

    script/rubycop/compare.py RUBOCOP.jsonl OURS.jsonl

A line per cop: the files and offenses that are the same, the files that we would
hand to Ruby, and the files that differ, which should be none.
"""

import collections
import json
import sys


def read(path):
    answers = {}
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            entry = json.loads(line)
            answers[entry.pop("cop"), entry.pop("path")] = entry
    return answers


def main():
    theirs, ours = map(read, sys.argv[1:3])
    counts = collections.defaultdict(collections.Counter)
    differing = []
    for key in sorted(theirs.keys() | ours.keys()):
        cop, path = key
        count = counts[cop]
        expected, actual = theirs.get(key, {}), ours.get(key, {})
        if "ruby" in actual:
            count["handed over"] += 1
        elif expected == actual:
            count["files"] += 1
            count["offenses"] += len(expected["offenses"])
            count["fixes"] += sum("edits" in offense for offense in expected["offenses"])
        else:
            count["DIFFERENT"] += 1
            differing.append((cop, path, expected, actual))
    for cop, count in sorted(counts.items()):
        print(f"{cop}: " + ", ".join(f"{number} {what}" for what, number in count.items()))
    for cop, path, expected, actual in differing[:8]:
        print(f"\n{cop} {path}\n  RuboCop {json.dumps(expected)[:400]}\n  ours    {json.dumps(actual)[:400]}")
    sys.exit(bool(differing))


if __name__ == "__main__":
    main()
