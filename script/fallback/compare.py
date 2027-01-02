#!/usr/bin/env python3
"""Compare rustycop, fallback included, with RuboCop on whole projects.

usage: script/fallback/compare.py [DIR ...] [--name NAME] [--rubocop VERSION] [--install] [--record]

With directories, runs each project as it is, under its own config. Without, the small projects in
tests/fallback/projects.yml, with each of their command lines and in all formats.

Each is run with RuboCop, with an empty cache, and with a full one. Output, exit status, and for JSON each field of
each offense must be the same, and the warm run must inspect no file in Ruby.

--rubocop is for the small projects with another RuboCop than the reference, see script/versions.py. It leaves out runs
that write a todo file, which are not ours there.

--install is for where a small project may lack a gem, as on a fresh machine: some have older releases of plugins.

--record writes tests/fallback/recorded.json instead, for tests/fallback.rs: what RuboCop reports for the projects
marked `recorded`, and what it told rustycop as its child.

RuboCop is `bundle exec rubocop` in the bundle of $BUNDLE_GEMFILE, which rustycop then uses as well.

Exit status: 0 all match, 1 something differs, 2 a comparison could not be made.
"""

import argparse
import json
import os
import pathlib
import re
import resource
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
BINARY = ROOT / "target/release/rustycop"
UNRECORDED = ["ruby", "gem", "code", "fixed", "depends", "source", "class", "module", "extended", "method", "function",
              "added", "constant"]
# For each run, whether cops of ours had a part in it.
SHARED = []
FORMATS = ["progress", "simple", "clang", "json", "emacs", "quiet", "files", "offenses", "github"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("dirs", nargs="*", type=pathlib.Path)
    parser.add_argument("--name", help="only this small project")
    parser.add_argument("--rubocop", metavar="VERSION", help="the RuboCop of $BUNDLE_GEMFILE")
    parser.add_argument("--install", action="store_true", help="install the gems that small projects lack")
    parser.add_argument("--record", action="store_true", help="write tests/fallback/recorded.json")
    args = parser.parse_args()
    if "BUNDLE_GEMFILE" not in os.environ:
        sys.exit("compare: set BUNDLE_GEMFILE to a bundle with rubocop 1.93.0")
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work).resolve()
        if args.record:
            (ROOT / "tests/fallback/recorded.json").write_text(json.dumps(record(work), indent=1) + "\n")
            return
        if args.dirs:
            good = [compare(dir.resolve(), ["-f", "json"], work / str(i)) for i, dir in enumerate(args.dirs)]
        else:
            good = small_projects(work, args.name, args.rubocop, args.install)
    sys.exit(0 if good and all(good) else 1)


def small_projects(work, only, other, install):
    results = []
    SHARED.clear()
    for name, project in load_projects().items():
        if only and name != only:
            continue
        dir, cache = work / name, work / f"{name}.cache"
        write(dir, project["files"])
        if "Gemfile" in project["files"]:
            if other:
                gemfile = re.sub(r"(gem '[\w-]+'), '[\d.]+'", r"\1", project["files"]["Gemfile"])
                write(dir, {"Gemfile": gemfile.replace("gem 'rubocop'\n", f"gem 'rubocop', '{other}'\n")})
            bundle(dir, install)
        for run, edit in runs(project):
            args = arguments(run)
            if not other or "-f" in args:
                results.append(compare(dir, args, cache, edit=edit))
            # Nothing is interpreted for other versions.
            for cop in [] if other else project.pop("run_here", []):
                results.append(runs_here(dir, cop, cache / "ours", "interpreted from"))
            # --explain speaks for the reference.
            for cop in [] if other else project.pop("native", []):
                results.append(runs_here(dir, cop, cache / "ours", "Run by: RustyCop"))
        for format in FORMATS:
            results.append(compare(dir, ["-f", format], cache))
        if path := project.get("stdin"):
            source = project["files"][path]
            results.append(compare(dir, ["-f", "json", "--stdin", path], cache, source))
            results.append(compare(dir, ["-A", "-f", "clang", "--stdin", path], cache, source))
    # The results are right without them too. One project may have none that the version shares.
    if not only and not any(SHARED):
        print("FAIL none of our cops ran")
        results.append(False)
    return results


def runs_here(dir, cop, cache, how):
    said = run([str(BINARY)], dir, ["--explain", cop], cache)["out"]
    by = next((line for line in said.splitlines() if "Run by" in line), said)
    by = " ".join(by.split())
    good = by == how if how.startswith("Run by") else how in by
    print("ok  " if good else "FAIL", f"{dir.name} {cop}: {by}")
    return good


def runs(project):
    for run in project.get("runs", [[]]):
        yield (run.get("args", []), run["edit"]) if isinstance(run, dict) else (run, {})


def arguments(run, format="json"):
    # The text matters when a todo file is generated.
    return run if set(run) & {"--auto-gen-config", "--regenerate-todo", "-f"} else ["-f", format, *run]


def corrects(args):
    return bool(set(args) & {"-a", "-A", "-x"})


def record(work):
    recorded = []
    for name, project in load_projects().items():
        if not project.get("recorded"):
            continue
        dir = work / name
        write(dir, project["files"])
        if "Gemfile" in project["files"]:
            bundle(dir, install=False)
        entry = {"name": name, "files": read(dir), "registry": None, "runs": []}
        for i, (args, edit) in enumerate(runs(project)):
            said = work / f"{name}.{i}"
            said.mkdir()
            write(dir, edit)
            cache = work / f"{i}.cache" / "none"
            args = arguments(args)
            theirs = run(["bundle", "exec", "rubocop"], dir, args, cache)
            after = {path: text for path, text in read(dir).items() if entry["files"].get(path) != text}
            restore(dir, entry["files"])
            write(dir, edit)
            os.environ.update(RECORD=str(said), RUSTYCOP_RUBOCOP=str(ROOT / "script/fallback/record.sh"))
            run([str(BINARY)], dir, args, cache)
            restore(dir, entry["files"])
            if not (said / "1").exists():
                continue  # RuboCop ran the whole command.
            plain = lambda text: text.replace(str(dir), "@")
            starts = []
            for start in sorted(said.iterdir()):
                hello = plain((start / "hello").read_text()).splitlines(keepends=True)
                # Of no use without the files that they name.
                hello = [line for line in hello if line.split("\t")[0] not in UNRECORDED]
                entry["registry"] = hello.pop()
                blocks = {}
                for n, round in enumerate(plain((start / "results").read_text()).split("done\n")[:-1], 1):
                    work_lines = plain((start / f"work{n}").read_text()).splitlines()
                    part_of = {line.split("\t")[1]: line.split("\t")[0] for line in work_lines if line != "serial"}
                    for block in re.findall(r"file\t.*?\nend\n", round, re.DOTALL):
                        path = block.split("\t")[1]
                        blocks[f"{part_of[path]} {path}"] = block
                starts.append({"hello": "".join(hello), "blocks": dict(sorted(blocks.items()))})
            entry["runs"].append({
                "args": args, "edit": edit, "status": theirs["status"], "out": theirs["out"], "after": after,
                "starts": starts,
            })
        recorded.append(entry)
    return recorded


def load_projects():
    load = "require 'yaml'; require 'json'; puts JSON.dump(YAML.load_file(ARGV[0], aliases: true))"
    file = ROOT / "tests/fallback/projects.yml"
    loaded = subprocess.run(["ruby", "-e", load, str(file)], capture_output=True, text=True, check=True)
    return json.loads(loaded.stdout)


def write(dir, files):
    for path, text in files.items():
        (dir / path).parent.mkdir(parents=True, exist_ok=True)
        (dir / path).write_text(text)


def read(dir):
    return {str(f.relative_to(dir)): timeless(f.read_text()) for f in sorted(dir.rglob("*")) if f.is_file()}


def timeless(text):
    return re.sub(r"(?m)^# on \S+ \S+ UTC using", "# on TIME using", text)


def restore(dir, files):
    for path, text in read(dir).items():
        if path not in files:
            (dir / path).unlink()
        elif files[path] != text:
            write(dir, {path: files[path]})


def bundle(dir, install):
    env = {**os.environ, "BUNDLE_GEMFILE": str(dir / "Gemfile")}
    command = ["bundle", "install", "--prefer-local"] if install else ["bundle", "lock", "--local"]
    result = subprocess.run(command, cwd=dir, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if result.returncode:
        print(f"compare: `{' '.join(command)}` for {dir.name}: exit {result.returncode}\n{result.stdout}", flush=True)
        sys.exit(2)


def in_order(text):
    """A todo file with the limits of each cop sorted. RuboCop has them as the disk lists their files."""
    limits = re.compile(r"(?:^  Max\w*: \d+\n){2,}", re.MULTILINE)
    return text and limits.sub(lambda found: "".join(sorted(found[0].splitlines(keepends=True))), text)


def compare(dir, args, cache, source=None, edit=None):
    label = f"{dir.name} {' '.join(args)}" + (f" after editing {', '.join(edit)}" if edit else "")
    original = read(dir) if cache.name.endswith(".cache") else None

    def once(command, cache):
        # RuboCop's cache would bring back messages in the wording of another format.
        shutil.rmtree(cache / "rubocop_cache", ignore_errors=True)
        write(dir, edit or {})
        result = run(command, dir, args, cache, source)
        result["files"] = None
        if original is not None:
            result["files"] = read(dir)
            restore(dir, original)
        return result

    theirs = once(["bundle", "exec", "rubocop"], cache / "theirs")
    ours = [str(BINARY), "--profile"]
    cold = once(ours, cache / "ours")
    warm = once(ours, cache / "ours")
    problems = []
    for name, result in [("cold", cold), ("warm", warm)]:
        if result["status"] != theirs["status"]:
            problems.append(f"{name}: exit {result['status']}, not {theirs['status']}\n{result['err']}")
        problems += [f"{name}: {problem}" for problem in differences(theirs["out"], result["out"], args)]
        if result["files"] != theirs["files"]:
            changed = [p for p, text in theirs["files"].items() if in_order(result["files"].get(p)) != in_order(text)]
            problems += [f"{name}: {p} is\n{result['files'].get(p)}\nnot\n{theirs['files'][p]}" for p in changed]
    inspected = re.search(r"RuboCop inspected (\d+) of (\d+) files", warm["err"])
    handed_over = "; running `" in warm["err"]
    # Results of a file are not kept if a cop complained or failed there, as some do in some versions.
    complains = re.search(r"^[A-Z]\w+/\w+: .*config|^An error occurred while", theirs["err"], re.MULTILINE)
    # Nor are corrections.
    if not handed_over and not complains and not corrects(args) and "false" not in args and (inspected is None or inspected[1] != "0"):
        problems.append(f"warm: {inspected and inspected[0]}")
    if other_ending := re.search("and here it ends with .*", cold["err"]):
        if theirs["status"] != 2:
            problems.append(f"cold: {other_ending[0]}")
    alone = sum(map(int, re.findall(r"(\d+) files? (?:is|are) RuboCop's alone", cold["err"])))
    SHARED.append(alone < int((re.search(r"RuboCop inspected \d+ of (\d+) files", cold["err"]) or [0, 0])[1]))
    problems += sorted({line.strip() for line in cold["err"].splitlines() if "the two disagree" in line})
    times = ", ".join(f"{n} {r['seconds']:.1f} ({r['cpu']:.1f} CPU)" for n, r in [("RuboCop", theirs), ("cold", cold), ("warm", warm)])
    note = " (handed over)" if handed_over else ""
    print(f"{'FAIL' if problems else 'ok  '} {label}{note}: exit {theirs['status']}, seconds: {times}", flush=True)
    for problem in problems[:10]:
        print("    " + problem.replace("\n", "\n    "))
    return not problems


def differences(theirs, ours, args):
    if "json" not in args:
        return [] if theirs == ours else [f"output differs\n--- RuboCop\n{theirs}\n--- rustycop\n{ours}"]
    if theirs == ours and not theirs.startswith("{"):
        return []
    theirs, ours = offenses(theirs), offenses(ours)
    only = lambda a, b: [o for o in a if o not in b]
    sets = [set(theirs), set(ours)]
    return [f"missing: {o}" for o in only(theirs, sets[1])] + [f"extra: {o}" for o in only(ours, sets[0])]


def offenses(text):
    try:
        report = json.loads(text)
    except ValueError:
        return [f"no report: {text}"]
    found = [f"summary {json.dumps(report['summary'], sort_keys=True)}"]
    for file in report["files"]:
        found.append(f"file {file['path']}")
        found += [f"{file['path']} {json.dumps(o, sort_keys=True)}" for o in file["offenses"] + file.get("errors", [])]
    return found


def run(command, dir, args, cache, source=None):
    env = {**os.environ, "RUBOCOP_CACHE_ROOT": str(cache), "CI": "1"}
    if (dir / "Gemfile").exists() and cache.parent.name.endswith(".cache"):
        env["BUNDLE_GEMFILE"] = str(dir / "Gemfile")
    started, cpu = time.monotonic(), cpu_seconds()
    result = subprocess.run([*command, *args], cwd=dir, env=env, input=source or "", capture_output=True, text=True)
    seconds = time.monotonic() - started
    return {"status": result.returncode, "out": result.stdout, "err": result.stderr, "seconds": seconds, "cpu": cpu_seconds() - cpu}


def cpu_seconds():
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


if __name__ == "__main__":
    main()
