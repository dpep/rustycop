#!/usr/bin/env python3
"""Records what RuboCop's `-A` makes of sources of the cops' fixtures, for
tests/correct.rs: a line with the cops, and then one per source, [before, after].

usage: script/correct/rounds.py STEP COP,... > tests/correct/rounds.jsonl

It takes every STEP-th source, and leaves out those that rustycop wouldn't correct alone. RUSTYCOP_RUBOCOP is
the command for RuboCop.
"""

import json
import os
import pathlib
import re
import shlex
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUBOCOP = shlex.split(os.environ.get("RUSTYCOP_RUBOCOP", "rubocop"))
CONFIG = "AllCops: {SuggestExtensions: false, NewCops: enable, TargetRubyVersion: 3.4}\n"
LEFT_TO_RUBOCOP = re.compile(r"rubocop|\r|\A#!|coding:")


def sources():
    for path in sorted((ROOT / "tests/fixtures").rglob("*.json")):
        fixture = json.loads(path.read_text())
        for example in fixture.get("examples", []) if isinstance(fixture, dict) else []:
            lines = example.get("source")
            if isinstance(lines, list) and all(isinstance(line, str) for line in lines):
                yield "\n".join(lines)


def main():
    step, cops = int(sys.argv[1]), sys.argv[2].split(",")
    known = [s for s in dict.fromkeys(sources()) if s.strip() and not LEFT_TO_RUBOCOP.search(s)]
    chosen = known[::step]
    with tempfile.TemporaryDirectory() as dir:
        dir = pathlib.Path(dir)
        (dir / ".rubocop.yml").write_text(CONFIG)
        for i, source in enumerate(chosen):
            (dir / f"a{i}.rb").write_text(source)
        args = ["-A", "--only", ",".join(cops), "--cache", "false", "-f", "json"]
        report = subprocess.run([*RUBOCOP, *args], cwd=dir, stdout=subprocess.PIPE).stdout
        broken = {
            file["path"]
            for file in json.loads(report)["files"]
            if file.get("errors") or any(o["cop_name"] == "Lint/Syntax" for o in file["offenses"])
        }
        print(json.dumps(cops))
        for i, source in enumerate(chosen):
            after = (dir / f"a{i}.rb").read_text()
            if f"a{i}.rb" not in broken and after != source:
                print(json.dumps([source, after], ensure_ascii=False))


main()
