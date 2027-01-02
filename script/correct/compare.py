#!/usr/bin/env python3
"""Corrects copies of a project with RuboCop and with rustycop, and compares the
files and the reports.

usage: script/correct/compare.py [--warm] PROJECT [ARG...]

ARGs are for both, `-a` unless given. --warm lints with rustycop first, twice, as in a
project that it has seen before. Each difference is listed, with the cops that
RuboCop corrected there, and the exit status is 1 if there is any.

RUSTYCOP names the binary, or else target/release/rustycop. RUSTYCOP_RUBOCOP is the command for
RuboCop, as for rustycop itself. The copies are kept in $KEEP, if that is set.
"""

import collections
import difflib
import json
import os
import pathlib
import shlex
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUSTYCOP = os.environ.get("RUSTYCOP", str(ROOT / "target/release/rustycop"))
RUBOCOP = shlex.split(os.environ.get("RUSTYCOP_RUBOCOP", "rubocop"))


def run(command, args, cwd):
    result = subprocess.run([*command, *args], cwd=cwd, capture_output=True, stdin=subprocess.DEVNULL)
    return result.returncode, result.stdout.decode(), result.stderr.decode()


def contents(root):
    """Bytes and mode of every file."""
    files = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            files[str(path.relative_to(root))] = path.read_bytes(), path.stat().st_mode
    return files


def offenses(out):
    report = json.loads(out)
    return {file["path"]: file["offenses"] for file in report["files"]}, report["summary"]


def diff(a, b):
    lines = difflib.unified_diff(a.splitlines(), b.splitlines(), "rubocop", "rustycop", lineterm="", n=1)
    return "\n".join(list(lines)[:40])


def main():
    args = sys.argv[1:]
    warm = args[:1] == ["--warm"]
    project, *args = args[warm:]
    args = args or ["-a"]
    keep = os.environ.get("KEEP")
    work = pathlib.Path(keep or tempfile.mkdtemp(prefix="rustycop-correct-"))
    theirs, ours = work / "theirs", work / "ours"
    for copy in (theirs, ours):
        shutil.rmtree(copy, ignore_errors=True)
        shutil.copytree(project, copy, symlinks=True)
    before = contents(theirs)

    if warm:
        for _ in range(2):
            run([RUSTYCOP], ["-f", "files"], ours)
    expected = run(RUBOCOP, [*args, "--cache", "false"], theirs)
    actual = run([RUSTYCOP], [*args, "--profile"], ours)

    count = 0
    is_json = expected[1].startswith("{")
    cops = collections.defaultdict(set)
    if is_json:
        reports = [offenses(out)[0] for out in (expected[1], actual[1])]
        for path, found in reports[0].items():
            cops[path] = {o["cop_name"] for o in found if o["corrected"]}
    left, right = contents(theirs), contents(ours)
    for path in sorted(left.keys() | right.keys()):
        if left.get(path) != right.get(path):
            count += 1
            a, b = left.get(path, (b"", 0)), right.get(path, (b"", 0))
            print(f"== {path}: mode {a[1]:o} and {b[1]:o}; {', '.join(sorted(cops[path]))}")
            print(diff(a[0].decode(errors="replace"), b[0].decode(errors="replace")))
    if is_json:
        for path in sorted(reports[0].keys() | reports[1].keys()):
            a, b = (report.get(path) for report in reports)
            if a != b:
                count += 1
                print(f"== report on {path}")
                print(diff(*(
                    "\n".join(json.dumps(o, sort_keys=True) for o in found or []) for found in (a, b)
                )))
        summaries = [offenses(out)[1] for out in (expected[1], actual[1])]
        if summaries[0] != summaries[1]:
            count += 1
            print("== summaries", *summaries)
    else:
        texts = [out.replace(str(root.resolve()), "@") for (_, out, _), root in ((expected, theirs), (actual, ours))]
        if texts[0] != texts[1]:
            count += 1
            print("== output\n" + diff(*texts))
    if expected[0] != actual[0]:
        count += 1
        print(f"== exit status {expected[0]} and {actual[0]}")
        print(expected[2][-2000:], actual[2][-2000:], sep="\n--\n")

    changed = sum(before[path] != left[path] for path in before)
    print(actual[2])
    print(f"{count} differences; RuboCop changed {changed} of {len(before)} files")
    if not keep:
        shutil.rmtree(work)
    sys.exit(count > 0)


main()
