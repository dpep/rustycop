"""Compares what match.rb and the pattern_match example print.

    script/pattern/compare.py patterns.json OURS THEIRS...
"""

import collections
import heapq
import json
import sys


def blocks(path, rejected):
    """Each file's number, size and `{(pattern, node): captures}`, in order."""
    file = size = None
    matches = {}
    for line in open(path, encoding="utf-8", errors="replace"):
        first, second, *rest = line.rstrip("\n").split(" ", 2)
        if first == "X":
            rejected[int(second)] = rest[0]
        elif first == "F":
            if file is not None:
                yield file, size, matches
            file, size, matches = int(second), rest[0], {}
        else:
            matches[first, second] = rest[0]
    yield file, size, matches


patterns = json.load(open(sys.argv[1]))
our_rejected, their_rejected = {}, {}
theirs = heapq.merge(
    *(blocks(path, their_rejected) for path in sys.argv[3:]), key=lambda block: block[0]
)
compared = nodes = skipped = agreements = 0
unlike = []
matched, raised = set(), collections.Counter()
wrong = collections.defaultdict(list)
for (file, size, mine), (_, their_size, his) in zip(
    blocks(sys.argv[2], our_rejected), theirs, strict=True
):
    if size != their_size:
        unlike.append(file)
    if size != their_size or size == "-":
        skipped += 1
        continue
    compared += 1
    nodes += int(size)
    for key in mine.keys() | his.keys():
        a, b, i = mine.get(key), his.get(key), int(key[0])
        if b == "!":
            raised[i] += 1
        elif a == b:
            agreements += 1
            matched.add(i)
        elif i not in our_rejected and i not in their_rejected:
            wrong[i].append((file, key[1], a, b))

for i in sorted(our_rejected.keys() ^ their_rejected.keys()):
    why = our_rejected.get(i) or their_rejected.get(i)
    side = "us" if i in our_rejected else "Ruby"
    print(f"rejected only by {side}: {patterns[i]['text']!r}: {why}")

both = len(patterns) - len(our_rejected.keys() | their_rejected.keys())
print(f"{compared} sources, {nodes} nodes; {skipped} sources skipped, "
      f"{len(unlike)} of them because the trees differ or only one side parses: {unlike[:20]}")
print(f"{len(patterns)} patterns, {both} valid on both sides, {len(our_rejected)} rejected by us, "
      f"{len(their_rejected)} by Ruby")
print(f"{agreements} matches agree, captures included; {len(matched)} patterns matched at least once, "
      f"{both - len(matched | wrong.keys())} never did on either side")
print(f"{len(raised)} patterns raise in Ruby on {sum(raised.values())} nodes, not compared")
print(f"{len(wrong)} patterns disagree, on {sum(map(len, wrong.values()))} nodes")
for i, cases in sorted(wrong.items())[:60]:
    print(f"  {i} {patterns[i]['file']} {patterns[i]['text']!r}: {len(cases)}, such as {cases[0]}")
sys.exit(bool(wrong))
