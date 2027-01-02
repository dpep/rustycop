#!/usr/bin/env python3
"""Compare rustycop with RuboCop 1.93.0 on a directory, offense by offense.

usage: script/corpus.py DIR [--only COP[,COP]] [--config YAML] [--binary PATH] [--ruby 3.4] [--examples 3]
                        [--gem GEM]

Runs every core cop we have (those with a file under src/cops), or those named
by --only, with every cop enabled and default options. DIR's own .rubocop.yml
is not used; its directives are. Corrections are compared, but never applied.

--config names a file with options for the cops in --only, to compare styles
that are not the default. RuboCop then runs only those cops.

--gem compares the cops of a gem instead, as rubocop-rspec's. The bundle needs it.

RuboCop is the command in $RUBOCOP (default `rubocop`), which may hold
arguments. Its report is kept under target/corpus, keyed on the content of DIR,
the config and the gems, and covers every cop, so later runs need no Ruby.

Files that don't parse are compared too: both sides report Lint/Syntax for them.

Exit status: 0 all match, 1 something differs, 2 the comparison could not be
made, 3 RuboCop has no offense for these cops here, so a match proves nothing.
"""

import argparse
import collections
import hashlib
import json
import os
import pathlib
import shlex
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
REFERENCE = "1.93.0"
# RuboCop refuses it with --only, because it judges every other cop's offenses.
WHOLE_RUN = "Lint/RedundantCopDisableDirective"
# Both report it whatever --only says: no cop runs on a file that doesn't parse.
SYNTAX = "Lint/Syntax"


class Broken(Exception):
    """The comparison cannot be made, so it must not look like a match."""


def main(argv):
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("dir", type=pathlib.Path)
    parser.add_argument("--only", default="", metavar="COP[,COP]")
    parser.add_argument("--config", type=pathlib.Path, metavar="YAML", help="options for the cops in --only")
    parser.add_argument("--binary", default=ROOT / "target/release/rustycop", type=pathlib.Path)
    parser.add_argument("--ruby", default="3.4", help="TargetRubyVersion")
    parser.add_argument("--examples", default=3, type=int, help="differences to show per cop")
    parser.add_argument("--gem", help="compare its cops instead of RuboCop's own")
    parser.add_argument("--cache", default=ROOT / "target/corpus", type=pathlib.Path)
    args = parser.parse_args(argv)
    try:
        return compare(args)
    except Broken as error:
        print(f"corpus: {error}", file=sys.stderr)
        return 2


def compare(args):
    if not args.dir.is_dir():
        raise Broken(f"{args.dir} is not a directory")
    if not os.access(args.binary, os.X_OK):
        raise Broken(f"no binary at {args.binary}; build it with `cargo build --release`")
    cops = selected(args.only, args.gem or "rubocop")

    config = f"AllCops:\n  EnabledByDefault: true\n  SuggestExtensions: false\n  TargetRubyVersion: {args.ruby}\n"
    if args.gem:
        config = f"plugins: [{args.gem}]\n{config}"
    narrow = []
    if args.config:
        if not args.only:
            raise Broken("--config needs --only")
        narrow = ["--only", ",".join(cops)]
        config += args.config.read_text()
    with tempfile.TemporaryDirectory() as work:
        config_file = pathlib.Path(work, "rubocop.yml")
        config_file.write_text(config)
        reference = rubocop_report(args, config, config_file, work, narrow)
        # Offenses from the fallback would be RuboCop compared with itself.
        command = [args.binary.resolve(), "--no-fallback", "--cache", "false", "--only", ",".join(cops)]
        ours = report(command, args.dir, config_file, "rustycop")

    return show(reference, ours, set(cops), args.examples)


def selected(only, gem):
    index = ROOT / f"tests/fixtures/{gem}/index.tsv"
    if not index.exists():
        raise Broken(f"no cops are recorded for {gem}")
    names = [row.split("\t")[0] for row in index.read_text().splitlines()]
    if only:
        cops = only.split(",")
        unknown = set(cops) - set(names)
        if unknown:
            raise Broken(f"no such cop: {', '.join(sorted(unknown))}")
        if WHOLE_RUN in cops:
            raise Broken(f"{WHOLE_RUN} cannot run alone; its fixtures test it")
        return cops
    key = lambda name: name.replace("_", "").lower()
    files = {key(f"{f.parent.name}/{f.stem}") for f in (ROOT / "src/cops").glob("*/*.rs")}
    cops = [name for name in names if key(name) in files and name != WHOLE_RUN]
    if not cops:
        raise Broken("no cop is ported yet: src/cops has no cop files")
    return cops


def rubocop_report(args, config, config_file, work, narrow):
    key = digest(args.dir, config + "\0".join(narrow))
    cached = args.cache / f"{key}.json"
    if cached.exists():
        return json.loads(cached.read_text())
    # A cold cache of its own: without a cache RuboCop does not run in parallel.
    command = [*shlex.split(os.environ.get("RUBOCOP", "rubocop")), "--parallel", "--cache-root", f"{work}/cache", *narrow]
    result = report(command, args.dir, config_file, "RuboCop")
    version = result.get("metadata", {}).get("rubocop_version")
    if version != REFERENCE:
        raise Broken(f"$RUBOCOP is version {version}, not {REFERENCE}")
    args.cache.mkdir(parents=True, exist_ok=True)
    partial = cached.with_suffix(f".{os.getpid()}")
    partial.write_text(json.dumps(result))
    partial.rename(cached)
    return result


def digest(directory, config):
    """What RuboCop's report depends on. Gems count through the lockfile."""
    key = hashlib.sha256(f"{REFERENCE}\0{config}\0{os.environ.get('RUBOCOP')}\0".encode())
    gemfile = os.environ.get("BUNDLE_GEMFILE")
    if gemfile and os.path.exists(gemfile + ".lock"):
        key.update(pathlib.Path(gemfile + ".lock").read_bytes())
    for root, dirs, files in os.walk(directory):
        dirs[:] = sorted(d for d in dirs if d != ".git")
        for name in sorted(files):
            path = pathlib.Path(root, name)
            mode = "x" if os.access(path, os.X_OK) else "-"
            key.update(f"{path.relative_to(directory)}\0{mode}\0".encode("utf-8", "surrogateescape"))
            if path.is_file():
                key.update(hashlib.sha256(path.read_bytes()).digest())
    return key.hexdigest()


def report(command, directory, config_file, name):
    command = [*command, "--config", config_file, "--format", "json", "."]
    done = subprocess.run(command, cwd=directory, capture_output=True)
    stderr = done.stderr.decode(errors="replace").strip()[-2000:]
    if done.returncode not in (0, 1):
        raise Broken(f"{name} exited with {done.returncode}: {stderr}")
    try:
        result = json.loads(done.stdout)
    except ValueError:
        raise Broken(f"{name} did not print JSON: {done.stdout[:200]!r} {stderr}") from None
    if not result.get("files"):
        raise Broken(f"{name} reported no files")
    return result


def records(result, cops=None):
    """One hashable record per offense, and how often each occurs."""
    counts = collections.Counter()
    for file in result["files"]:
        for offense in file["offenses"]:
            if cops is None or offense["cop_name"] in cops:
                at = offense["location"]
                correction = offense.get("correction")
                counts[
                    offense["cop_name"],
                    file["path"],
                    tuple(at[k] for k in ("start_line", "start_column", "last_line", "last_column", "length")),
                    offense["severity"],
                    offense["message"],
                    offense["correctable"],
                    correction and (correction["safe"], tuple(edit(e) for e in correction["edits"])),
                ] += 1
    return counts


def edit(e):
    text = e["replacement"]
    # RuboCop prints an array where a cop passed its corrector one.
    return e["begin_pos"], e["end_pos"], "".join(text) if isinstance(text, list) else text


def show(reference, ours, cops, examples):
    # Ours is not filtered: an offense nobody asked for is extra.
    theirs, mine = records(reference, cops | {SYNTAX}), records(ours)
    missing, extra = theirs - mine, mine - theirs
    total = by_cop(theirs)
    lacking, surplus = by_cop(missing), by_cop(extra)
    wrong = sorted(lacking.keys() | surplus.keys(), key=lambda cop: (-lacking[cop] - surplus[cop], cop))

    problems = []
    seen_by = [{file["path"] for file in side["files"]} for side in (reference, ours)]
    for name, paths in (("RuboCop", seen_by[0] - seen_by[1]), ("rustycop", seen_by[1] - seen_by[0])):
        if paths:
            problems.append(f"{len(paths)} files only {name} inspected, such as {sorted(paths)[0]}")
    broken = [f"{file['path']}: {error}" for file in ours["files"] for error in file.get("errors", [])]
    if broken:
        problems.append(f"{len(broken)} errors from rustycop, such as {broken[0]}")

    if wrong:
        print(f"{'cop':<45} {'rubocop':>8} {'missing':>8} {'extra':>8}")
    for cop in wrong:
        print(f"{cop:<45} {total[cop]:>8} {lacking[cop]:>8} {surplus[cop]:>8}")
        for side, records_ in (("missing", missing), ("extra", extra)):
            for record in sorted((r for r in records_ if r[0] == cop), key=repr)[:examples]:
                print(f"  {side:<7} {describe(record)}")
    for problem in problems:
        print(problem)

    silent = sorted(cop for cop in cops if not total[cop] and not surplus[cop])
    if silent:
        print(f"unexercised here, so not shown to match: {', '.join(silent)}")
    matched = len([cop for cop in total if cop not in wrong])
    print(
        f"corpus: {len(seen_by[0])} files, {sum(theirs.values())} offenses, "
        f"{sum(missing.values())} missing, {sum(extra.values())} extra; "
        f"{matched} cops match, {len(wrong)} differ, {len(silent)} unexercised"
    )
    if wrong or problems:
        return 1
    return 0 if any(total[cop] for cop in cops) else 3


def by_cop(counts):
    total = collections.Counter()
    for record, count in counts.items():
        total[record[0]] += count
    return total


def describe(record):
    _, path, at, severity, message, correctable, correction = record
    text = f"{path}:{at[0]}:{at[1]}-{at[2]}:{at[3]} ({at[4]} chars) {severity}: {message!r} correctable={correctable}"
    if correction:
        safe, edits = correction
        text += f" safe={safe} edits: " + " ".join(f"{b}..{e}={r!r}" for b, e, r in edits[:5])
        if len(edits) > 5:
            text += f" and {len(edits) - 5} more"
    return text


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
