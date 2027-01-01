"""Writes tests/fixtures/pattern/recorded.json: every pattern that matched
something in Ruby, a small set of sources where they do, and what Ruby found.

    script/pattern/record.py patterns.json sources.jsonl THEIRS...

Only examples that are RuboCop's or ours are recorded, never a project's code.
"""

import collections
import json
import pathlib
import sys
import zlib

OUT = pathlib.Path(__file__).resolve().parents[2] / "tests/fixtures/pattern/recorded.json"
LONGEST = 500

patterns = json.load(open(sys.argv[1]))
sources = [json.loads(line) for line in open(sys.argv[2])]
# A project's files have a directory in their path, and RuboCop's specs a line.
ours = {i for i, source in enumerate(sources) if "/" not in source["path"] or ".rb:" in source["path"]}
odd = {i for i, source in enumerate(sources) if source["path"] == "odd.rb"}

found = collections.defaultdict(lambda: collections.defaultdict(list))
raises = set()
for path in sys.argv[3:]:
    for line in open(path):
        first, second, *rest = line.split()
        if first == "F":
            file = int(second)
        elif first != "X" and rest == ["!"]:
            raises.add(int(first))
        elif first != "X":
            found[int(first)][file].append((int(second), rest[0]))

chosen = set(odd)
for i in sorted(found, key=lambda i: len(found[i])):
    places = [f for f in found[i] if f in ours and len(sources[f]["source"]) <= LONGEST]
    if places and not chosen.intersection(places):
        chosen.add(min(places, key=lambda f: len(sources[f]["source"])))
chosen = sorted(chosen)

recorded, left_out = [], 0
for i, pattern in enumerate(patterns):
    lines = [
        f"{place} {node} {captures}\n"
        for place, file in enumerate(chosen)
        for node, captures in found[i].get(file, [])
    ]
    if not lines or i in raises:
        left_out += bool(found[i])
        continue
    recorded.append({
        "text": pattern["text"],
        "from": pattern["file"],
        "consts": pattern["consts"],
        "matches": len(lines),
        "crc": zlib.crc32("".join(lines).encode()),
    })

OUT.write_text(
    '{"sources": [\n'
    + ",\n".join(json.dumps(sources[file]["source"]) for file in chosen)
    + '\n], "patterns": [\n'
    + ",\n".join(json.dumps(pattern) for pattern in recorded)
    + "\n]}\n"
)
print(f"{len(recorded)} patterns, {left_out} that matched left out, {len(chosen)} sources")
