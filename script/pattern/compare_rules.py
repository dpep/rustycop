"""Compares a rule file's offenses with those of the Ruby cops it replaces.

    script/pattern/compare_rules.py OURS RUBOCOP_JSON

OURS is what the `rules` example prints, and the other what `rubocop -f json
--ignore-disable-comments` does for the same files.
"""

import collections
import json
import sys

ours = {tuple(map(str, json.loads(line))) for line in open(sys.argv[1])}
theirs = set()
for file in json.load(open(sys.argv[2]))["files"]:
    for offense in file["offenses"]:
        at = offense["location"]
        place = [at["start_line"], at["start_column"], at["last_line"], at["last_column"]]
        message = offense["message"].removeprefix(offense["cop_name"] + ": ")
        theirs.add(tuple(map(str, [
            file["path"], offense["cop_name"], place, at["length"], message, offense["correctable"]
        ])))

counts = collections.Counter(offense[1] for offense in ours & theirs)
for cop, count in sorted(counts.items()):
    print(f"{count:6} {cop}")
print(f"{len(ours & theirs)} agree, {len(ours - theirs)} only ours, {len(theirs - ours)} only RuboCop's")
for side, rest in (("ours", ours - theirs), ("RuboCop's", theirs - ours)):
    for offense in sorted(rest)[:20]:
        print(f"only {side}: {offense}")
