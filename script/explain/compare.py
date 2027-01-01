#!/usr/bin/env python3
"""Compares --explain and --show-docs-url with RuboCop's, for every cop.

usage: script/explain/compare.py <rustycop> [<directory> ...]

Each directory's config decides which gems' cops there are. $RUBOCOP is the
command to compare with, `bundle exec rubocop` by default. rustycop's own
sections, which come after RuboCop's, are left out. Exits with 1 on differences.
"""
import os
import re
import subprocess
import sys

OURS = re.compile(r"\n(In this project|What to type)\n\n(  .*\n)+")


def output(command, directory):
    run = subprocess.run(command, cwd=directory, capture_output=True, text=True)
    return run.stdout, run.stderr


def main():
    rustycop, *directories = sys.argv[1:]
    rustycop = os.path.abspath(rustycop)
    rubocop = os.environ.get("RUBOCOP", "bundle exec rubocop").split()
    failed = False
    for directory in directories or ["."]:
        shown, errors = output([*rubocop, "--show-cops"], directory)
        cops = re.findall(r"^([A-Z]\w*(?:/\w+)+):$", shown, re.M)
        if not cops:
            sys.exit(f"{directory}: RuboCop shows no cops\n{errors}")
        names = ",".join(cops)
        different = 0
        for option in ["--explain", "--show-docs-url"]:
            theirs, _ = output([*rubocop, option, names], directory)
            ours, errors = output([rustycop, option, names], directory)
            if errors:
                print(errors, end="")
            ours = OURS.sub("", ours)
            split = re.compile(r"\n(?=[A-Z]\w*(?:/\w+)+\n)") if option == "--explain" else re.compile("\n")
            theirs, ours = split.split(theirs), split.split(ours)
            if len(theirs) != len(ours):
                print(f"{option}: RuboCop explains {len(theirs)}, rustycop {len(ours)}")
                different += 1
            for a, b in zip(theirs, ours):
                if a.strip("\n") != b.strip("\n"):
                    different += 1
                    lines = zip(a.split("\n") + [""], b.split("\n") + [""])
                    line = next((pair for pair in lines if pair[0] != pair[1]), ("?", "?"))
                    print(f"{a.splitlines()[0]}\n  - {line[0]}\n  + {line[1]}")
        print(f"{directory}: {len(cops)} cops, {different} different")
        failed |= different > 0
    sys.exit(failed)


main()
