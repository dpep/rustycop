#!/usr/bin/env python3
"""Compare a RuboCop release with the one that rustycop mirrors, cop by cop.

usage: script/versions.py VERSION... [--files LIST]   compare, report, and update src/versions.tsv
       script/versions.py --table                     write src/versions.tsv from what was compared
       script/versions.py --examples                  ask the versions in the table about our own examples only
       script/versions.py --try VERSION...            run rustycop in small projects with that RuboCop
       script/versions.py --gem GEM VERSION... [--files LIST]   the same for a gem's cops, as rubocop-rspec's

Both versions answer the inputs of both versions' cop specs, and our own examples, under the defaults of VERSION. So
this tells what a release changed whether we have the cop or not. The code that a cop runs must be the same as well, in
mixins and other helpers too, because no set of inputs shows every change. Cops we have are marked with `*`: those that
differ need work when VERSION becomes the reference. The table gets the cops and formats that are the same.

--examples is for after a port, which usually brings examples to tests/fixtures/ours that the other versions were not
asked about. A cop that answers one of them differently loses its claim. It can't add claims.

--try checks the rest of a run on VERSION: that its RuboCop works as our child, and that output, exit status and cache
are right. It takes a release build with VERSION in the table.

--files names a file with paths of Ruby files, one per line, to ask all cops about as well, as they are and with some
lines changed at random.

With --gem, a VERSION is that of the gem and that of RuboCop, as in 3.11.0+1.93.0, since a cop rests on both, and the
table is src/versions/GEM.tsv. --table and --examples work there as well. script/record/equivalent.tsv lists code that
does the same although it was written in another way. Such a cop still has to give the same answers.

Needs Ruby 3.4, and github.com and rubygems.org the first time. Everything goes to target/versions, or to
$VERSIONS_WORK. Delete a file there to have that step done again. See docs/internal/rubocop-releases.md.
"""

import argparse
import collections
import functools
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORK = pathlib.Path(os.environ.get("VERSIONS_WORK", ROOT / "target/versions")).resolve()
RECORD = ROOT / "script/record"
TABLE = ROOT / "src/versions.tsv"
EXAMPLES = ROOT / "tests/fixtures/ours"
FIXTURES = ROOT / "tests/fixtures/rubocop"
REFERENCE = re.search(r'REFERENCE: &str = "([\d.]+)"', (ROOT / "src/versions.rs").read_text())[1]
# Gems that decide what cops see of a file. A project may have a RuboCop with those of its day, or has updated them since,
# so a version is asked with both.
SHAPING = ["parser", "prism", "regexp_parser", "rubocop-ast", "unicode-display_width"]
EQUIVALENT = RECORD / "equivalent.tsv"
# The gem whose cops are compared, unless they are RuboCop's own.
GEM = None
# What these say is not the cop's alone, and rustycop leaves it to RuboCop.
LEFT_OUT = {"Lint/RedundantCopDisableDirective", "Lint/Syntax"}
# Options that hand over in other versions, unlike LASTING in src/cli/args.rs.
FOREIGN = re.compile(r"(?:^| )(?:--(?!(?:only|except|lint|config|force-exclusion|fail-level|format|out|stderr|parallel|cache|"
                     r"(?:no-)?color|(?:no-)?display-cop-names|extra-details)\b)|-[SsLF]\b)")
FORMATS = {"c": "clang", "e": "emacs", "fi": "files", "g": "github", "j": "json", "o": "offenses", "p": "progress",
           "q": "quiet", "s": "simple"}
PLAIN_JSON = "json without corrections"
ON_FILES = "on files: "
UPDATED = "with the reference's gems: "
OURS = "in our examples: "
MUTATED = "on changed files: "


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("versions", nargs="*")
    parser.add_argument("--files", type=pathlib.Path)
    parser.add_argument("--table", action="store_true")
    parser.add_argument("--examples", action="store_true")
    parser.add_argument("--try", action="store_true", dest="trial")
    parser.add_argument("--gem", metavar="GEM")
    args = parser.parse_args()
    if args.gem:
        if args.trial:
            parser.error("--try is for RuboCop's versions")
        choose(args.gem)
    if args.examples:
        return ask_examples()
    if not args.versions and not args.table:
        parser.error("name a version, as in 1.94.0")
    if args.trial:
        sys.exit(max([try_out(number) for number in args.versions]))
    reference = at(REFERENCE, "reference")
    for number in args.versions:
        version = at(number)
        for side in (version, reference):
            side.checkout()
        found = compare(version, reference, args.files and args.files.resolve())
        (version.dir / "found.json").write_text(json.dumps(found, indent=1, sort_keys=True) + "\n")
        report(number, found, version, reference)
    write_table()


def choose(gem):
    """Makes this about the cops of a gem."""
    global GEM, REFERENCE, TABLE, EXAMPLES, FIXTURES
    release = re.search(rf'name: "{gem}",.*?reference: "([\d.]+)"', (ROOT / "src/versions.rs").read_text(), re.DOTALL)
    if not release:
        sys.exit(f"versions: src/versions.rs has no gem {gem}")
    GEM, REFERENCE, TABLE = gem, f"{release[1]}+{REFERENCE}", ROOT / f"src/versions/{gem}.tsv"
    EXAMPLES, FIXTURES = ROOT / f"tests/fixtures/ours-{gem}", ROOT / f"tests/fixtures/{gem}"


def at(number, gems="own"):
    return GemVersion(number, gems) if GEM else Version(number, gems)


class Version:
    def __init__(self, number, gems="own"):
        self.number = self.release = number
        self.dir = WORK / number
        self.source = self.dir / "rubocop"
        self.gems = self.dir / f"bundle-{gems}"

    def checkout(self):
        if not self.source.exists():
            self.dir.mkdir(parents=True, exist_ok=True)
            run(["git", "clone", "-q", "--depth", "1", "-c", "advice.detachedHead=false", "--branch", f"v{self.number}",
                 "https://github.com/rubocop/rubocop", str(self.source)])

    @functools.cached_property
    def env(self):
        env = {**os.environ, "BUNDLE_GEMFILE": str(self.gems / "Gemfile"), "BUNDLE_PATH": str(WORK / "gems"),
               "BUNDLE_APP_CONFIG": str(self.gems), "RUBYLIB": str(self.source / "lib"), "TZ": "UTC", "LANG": "en_US.UTF-8",
               "RUBOCOP_SRC": str(self.source), "RUBOCOP_CACHE_ROOT": str(WORK / "cache")}
        for name in ["PARSER_ENGINE", "RUBYOPT"]:
            env.pop(name, None)
        if not (self.gems / "Gemfile.lock").exists():
            text = (RECORD / "Gemfile").read_text()
            if self.gems.name == "bundle-own":
                date = run(["git", "-C", str(self.source), "log", "-1", "--format=%cs"]).strip()
                for gem in SHAPING:
                    text = re.sub(rf'gem "{gem}", ".*"', f'gem "{gem}", "<= {newest_by(date, gem)}"', text)
            self.gems.mkdir(exist_ok=True)
            (self.gems / "Gemfile").write_text(text)
            run(["bundle", "install", "--quiet"], env=env)
        return env

    def output(self, name, script, *args, **options):
        """The file `name` with what the Ruby script prints in this version, made if it isn't there."""
        out = self.dir / name
        if not out.exists():
            part = out.with_name(f"{name}.{os.getpid()}.part")  # Versions may be compared in parallel.
            with part.open("w") as file:
                command = ["bundle", "exec", "ruby", str(script), *map(str, args)]
                subprocess.run(command, env=self.env, stdout=file, check=True, cwd=self.source, **options)
            part.rename(out)
        return out

    def raw(self):
        out, part = self.dir / "raw.jsonl", self.dir / "raw.jsonl.part"
        if not out.exists():
            self.dir.mkdir(parents=True, exist_ok=True)
            log = self.dir / "rspec.log"
            command = ["bundle", "exec", "rspec", "-r", str(RECORD / "hook.rb"), "spec/rubocop/cop", "--exclude-pattern",
                       "**/internal_affairs/**", "--order", "defined", "--format", "progress"]
            with log.open("w") as file:
                done = subprocess.run(command, env={**self.env, "RECORD_TO": str(part)}, cwd=self.source, stdout=file,
                                      stderr=subprocess.STDOUT)
            if done.returncode:
                sys.exit(f"versions: the specs of RuboCop {self.number} don't pass while being recorded; see {log}")
            part.rename(out)
        return out

    def inputs(self):
        source = FIXTURES if self.number == REFERENCE else self.raw()
        return self.output("inputs.jsonl", RECORD / "inputs.rb", source)

    def defaults(self):
        return self.output("defaults.json", RECORD / "answers.rb", "--defaults")

    def code(self):
        """Read with the reference's gems, since each prism has its own trees."""
        script = RECORD / "code.rb"
        file = at(self.number, "reference").output(f"code-{digest(script)}.json", script, *self.code_in())
        found = json.loads(file.read_text())
        if found["prism"] != locked(at(REFERENCE, "reference"), "prism"):
            sys.exit(f"versions: {file} was written with prism {found['prism']}; delete it")
        return found

    def code_in(self):
        return []

    def traits(self):
        script = ROOT / "tests/config/cops.rb"
        lines = self.output(f"cops-{digest(script)}.tsv", script).read_text().splitlines()
        return {line.split("\t")[0]: line for line in lines}

    def runs(self):
        """What the command line prints, by project and arguments."""
        cases = digest(ROOT / "tests/cli/cases.yml")
        projects = self.yaml(self.output(f"cli-{cases}.yml", ROOT / "tests/cli/record.rb"))
        if self.number == REFERENCE and projects != self.yaml(ROOT / "tests/cli/expected.yml"):
            sys.exit("versions: tests/cli/record.rb doesn't give tests/cli/expected.yml, so it would show nothing of others")
        number = f'"rubocop_version":"{self.number}"'
        return {(project, found["args"]): {**found, "out": found["out"].replace(number, "")}
                for project, runs in projects.items() for found in runs}

    def yaml(self, file):
        load = "require 'yaml'; require 'json'; puts JSON.dump(YAML.load_file(ARGV[0], aliases: true))"
        return json.loads(run(["ruby", "-e", load, str(file)], env=self.env))


class GemVersion(Version):
    """A release of `GEM` with one of RuboCop, as `3.11.0+1.93.0`."""

    def __init__(self, number, gems="own"):
        super().__init__(number, gems)
        self.release, self.rubocop = number.split("+")
        # The gem itself is without the specs.
        self.source = WORK / f"{GEM}-{self.release}"

    def checkout(self):
        self.dir.mkdir(parents=True, exist_ok=True)
        if not self.source.exists():
            run(["git", "clone", "-q", "--depth", "1", "-c", "advice.detachedHead=false", "--branch", f"v{self.release}",
                 f"https://github.com/rubocop/{GEM}", str(self.source)])

    @functools.cached_property
    def env(self):
        env = {**os.environ, "BUNDLE_GEMFILE": str(self.gems / "Gemfile"), "BUNDLE_PATH": str(WORK / "gems"),
               "BUNDLE_APP_CONFIG": str(self.gems), "TZ": "UTC", "LANG": "en_US.UTF-8", "NO_COVERAGE": "1",
               "RECORD_GEM": GEM, "RUBOCOP_SRC": str(self.source), "RUBOCOP_CACHE_ROOT": str(WORK / "cache"),
               "RUBYLIB": str(RECORD)}
        for name in ["PARSER_ENGINE", "RUBYOPT"]:
            env.pop(name, None)
        if not (self.gems / "Gemfile.lock").exists():
            text = (RECORD / "Gemfile").read_text()
            if self.gems.name == "bundle-own":
                date = max(day for gem, wanted in [("rubocop", self.rubocop), (GEM, self.release)]
                           for day, number in releases(gem) if number == wanted)
                for gem in SHAPING:
                    text = re.sub(rf'gem "{gem}", ".*"', f'gem "{gem}", "<= {newest_by(date, gem)}"', text)
            text += f'gem "rubocop", "{self.rubocop}"\ngem "{GEM}", path: "{self.source}"\n'
            self.gems.mkdir(parents=True, exist_ok=True)
            (self.gems / "Gemfile").write_text(text)
            run(["bundle", "install", "--quiet"], env=env)
        return env

    def inputs(self):
        # They are those of the gem's release, whatever RuboCop it runs on.
        rubocop = REFERENCE.split("+")[1]
        if self.rubocop != rubocop:
            version = GemVersion(f"{self.release}+{rubocop}")
            version.checkout()
            return version.inputs()
        return super().inputs()

    def code_in(self):
        return [run(["bundle", "show", "rubocop"], env=self.env).strip(), self.source]


@functools.cache
def releases(gem):
    with urllib.request.urlopen(f"https://rubygems.org/api/v1/versions/{gem}.json") as response:
        found = json.load(response)
    return [(v["created_at"][:10], v["number"]) for v in found if not v["prerelease"] and v["platform"] == "ruby"]


def newest_by(date, gem):
    return max((number for day, number in releases(gem) if day <= date), key=numeric)


def digest(file):
    return hashlib.md5(file.read_bytes()).hexdigest()[:8]


def numeric(number):
    return [int(n) for n in re.split(r"[.+]", number)]


def compare(version, reference, files):
    """Kinds of differences by cop, and the formats that are the same."""
    sides = [(version, reference), (reference, version)]
    inputs = [reference.inputs(), version.inputs()]
    defaults = version.defaults()
    answers = [side.output(f"answers.{other.number}.jsonl", RECORD / "answers.rb", defaults, *inputs)
               for side, other in sides]
    differing, asked = collections.defaultdict(dict), collections.Counter()
    compare_answers(*answers, differing, asked)
    updated = at(version.number, "reference").output(
        f"answers-updated.{REFERENCE}.jsonl", RECORD / "answers.rb", defaults, *inputs)
    compare_answers(updated, answers[1], differing, collections.Counter(), UPDATED)
    compare_examples(version, reference, differing, asked)
    count = sum(1 for _ in files.open()) if files else 0
    corpus = RECORD / "corpus.rb"
    changed = f"mutated-{digest(RECORD / 'mutate.rb')}"
    for name, where, options in [("files", ON_FILES, []), (changed, MUTATED, ["--mutate"])] if files else []:
        answers = []
        for side, other in sides:
            with files.open() as paths:
                answers.append(side.output(f"{name}-{digest(files)}.{other.number}.jsonl", corpus, defaults, *options,
                                           stdin=paths))
        compare_answers(*answers, differing, collections.Counter(), where)
    compare_code(version.code(), reference.code(), differing)

    ours, theirs = (json.loads(side.defaults().read_text()) for side in (version, reference))
    traits = [side.traits() for side in (version, reference)]
    for cop in {name for name in ours.keys() & theirs.keys() if "/" in name}:
        if traits[0].get(cop) != traits[1].get(cop):
            differing[cop]["other traits"] = f"{traits[0].get(cop)!r}, {traits[1].get(cop)!r}"
        # `Preview` is for the config loader, and the loader is compared in each run.
        if options := ((ours[cop] or {}).keys() ^ (theirs[cop] or {}).keys()) - {"Preview"}:
            differing[cop]["other options"] = ", ".join(sorted(options))
    return {
        "reference": REFERENCE,
        "inputs": sum(asked.values()),
        "files": count,
        "examples": examples(),
        "gems": {gem: locked(version, gem) for gem in SHAPING},
        "asked": {cop: asked[cop] for cop in sorted(asked)},
        "differing": differing,
        "formats": [] if GEM else same_formats(version, reference),
        "removed": sorted(ours.keys() - theirs.keys()),
        "added": sorted(theirs.keys() - ours.keys()),
    }


def compare_examples(version, reference, differing, asked):
    key = digest(EXAMPLES / "index.tsv")
    inputs = reference.output(f"ours-{key}.jsonl", RECORD / "inputs.rb", EXAMPLES)
    answers = [side.output(f"ours-{key}.{other.number}.jsonl", RECORD / "answers.rb", version.defaults(), inputs)
               for side, other in [(version, reference), (reference, version)]]
    # A file that mentions RuboCop is RuboCop's alone in another version, so no cop of ours sees it there.
    read = map(json.loads, inputs.open())
    never_ours = {example["id"] for example in read if "rubocop" in "\n".join(example["source"])}
    compare_answers(*answers, differing, asked, OURS, skipped=never_ours)


def compare_answers(left, right, differing, asked, where="", skipped=frozenset()):
    sides = [{(a["cop"], a["id"]): (a["spec"], a["answer"]) for a in map(json.loads, file.open())} for file in (left, right)]
    broken = [{key[1] for key, (_, answer) in side.items() if answer == "doesn't parse"} for side in sides]
    for key in sides[0].keys() | sides[1].keys():
        # The child parses each file, and one that only it or only rustycop can parse is RuboCop's alone.
        if key[1] in skipped or key[1] in broken[0] ^ broken[1]:
            continue
        cop = key[0]
        asked[cop] += 1
        spec = (sides[0].get(key) or sides[1].get(key))[0]
        # A file without an answer has no offenses.
        if kind := kind_of(*(side.get(key, (None, []))[1] for side in sides)):
            differing[cop].setdefault(where + kind, spec)


def compare_code(ours, theirs, differing):
    """Notes a part of the code that a cop runs in only one of the two, or that is another there."""
    equivalent = same_code()
    differs = lambda part, one, other: one != other and (part, one or "-", other or "-") not in equivalent
    for cop in ours["cops"].keys() & theirs["cops"].keys():
        left, right = ({part: side["parts"][part] for part in side["cops"][cop]} for side in (ours, theirs))
        if parts := sorted(p for p in left.keys() | right.keys() if differs(p, left.get(p), right.get(p))):
            differing[cop]["other code"] = ", ".join(parts[:3]) + (f" and {len(parts) - 3} more" if parts[3:] else "")


def same_code():
    """Parts of code that do the same, with the digests that they have in the two versions."""
    rows = [line.split("\t") for line in EQUIVALENT.read_text().splitlines() if line and not line.startswith("#")]
    return {(part, one, other) for part, one, other, _reason in rows}


def kind_of(ours, theirs):
    """In which way `theirs` departs from `ours`, or None."""
    if isinstance(ours, str) or isinstance(theirs, str):
        return None if ours == theirs else "crashes"
    plain = lambda side: sorted(({k: v for k, v in o.items() if k != "safe"} for o in side), key=json.dumps)
    ours, theirs = plain(ours), plain(theirs)
    if ours == theirs:
        return None
    if len(ours) != len(theirs):
        return "finds more" if len(theirs) > len(ours) else "finds less"
    visible = lambda side: sorted(json.dumps({k: v for k, v in o.items() if k != "edits"}) for o in side)
    if visible(ours) == visible(theirs):
        return "other correction"
    for key in ["at", "message", "severity"]:
        if sorted(json.dumps(o[key]) for o in ours) != sorted(json.dumps(o[key]) for o in theirs):
            return {"at": "other place"}.get(key, f"other {key}")
    return "correctable or not"


def locked(version, gem):
    version.env  # Writes the lockfile.
    return re.search(rf"^    {gem} \(([\d.]+)\)", (version.gems / "Gemfile.lock").read_text(), re.MULTILINE)[1]


def same_formats(version, reference):
    """Formats that print the same for every command line that uses them."""
    runs, theirs = version.runs(), reference.runs()
    verdicts = collections.defaultdict(list)
    for (project, args), found in runs.items():
        # RuboCop itself prints what it has to say about config and pending cops.
        if project not in ("mixed", "bundle") or FOREIGN.search(args):
            continue
        for name in re.findall(r"(?:-f ?|--format[ =])(\S+)", args) or ["progress"]:
            name, other = FORMATS.get(name, name), theirs[project, args]
            verdicts[name].append(found == other)
            if name == "json":
                verdicts[PLAIN_JSON].append(found == {**other, "out": plain_json(other["out"])})
    if all(verdicts["json"]):
        del verdicts[PLAIN_JSON]
    return sorted(name for name, same in verdicts.items() if all(same) and name in [PLAIN_JSON, *FORMATS.values()])


def plain_json(out):
    """The JSON without what 1.92.0 added."""
    if not out.startswith("{"):
        return out
    report = json.loads(out)
    for file in report["files"]:
        file.pop("errors", None)
        for offense in file["offenses"]:
            offense.pop("correction", None)
    report["summary"].pop("error_count", None)
    return json.dumps(report, separators=(",", ":"), ensure_ascii=False) + out[len(out.rstrip()):]


def try_out(number):
    """The exit status of compare.py with that version's release."""
    gems = WORK / number / "bundle-project"
    gems.mkdir(parents=True, exist_ok=True)
    # With what tests/fallback/projects.yml needs.
    (gems / "Gemfile").write_text(f"""source 'https://rubygems.org'
gem 'rubocop', '{number}'
gem 'rubocop-rails'
gem 'rubocop-rspec'
gem 'rubocop-md'
gem 'rubocop-performance'
""")
    # Both linters list the directory above a project again and again, and the system's temporary one can be huge.
    env = {**os.environ, "BUNDLE_GEMFILE": str(gems / "Gemfile"), "BUNDLE_PATH": str(WORK / "gems"),
           "BUNDLE_APP_CONFIG": str(gems), "TMPDIR": "/tmp"}
    run(["bundle", "install", "--quiet"], env=env)
    print(f"RuboCop {number}", flush=True)
    compare = [sys.executable, str(ROOT / "script/fallback/compare.py"), "--rubocop", number]
    return subprocess.run(compare, env=env).returncode


def ported(cops):
    """Those with a file in src/cops, which is named after the cop."""
    files = {f"{file.parent.name}/{file.stem}".replace("_", "") for file in (ROOT / "src/cops").glob("*/*.rs")}
    return {cop for cop in cops if cop.lower() in files}


def report(number, found, version, reference):
    old, new = sorted([version, reference], key=lambda v: numeric(v.number))
    changes = (new.source / "CHANGELOG.md").read_text() if new.release != old.release else ""
    changes = changes.split(f"\n## {new.release} ", 1)[-1].split(f"\n## {old.release} ", 1)[0]
    named = set(re.findall(r"`([A-Z]\w+/[A-Z]\w+)`", changes))
    differing, cops = found["differing"], found["asked"].keys()
    have = ported(cops)
    print(f"{GEM or 'RuboCop'} {number} against {REFERENCE}: {len(differing)} of {len(cops)} cops differ ({found['inputs']} inputs, "
          f"{found['files']} files)")
    if not GEM:
        print(f"formats that are the same: {', '.join(found['formats']) or 'none'}")
    for key, where in [("removed", number), ("added", REFERENCE)]:
        if found[key]:
            print(f"only in {where}: {', '.join(found[key])}")
    for cop in sorted(differing, key=lambda cop: (cop not in have, cop)):
        print(f"{'*' if cop in have else ' '} {cop}")
        for kind, example in sorted(differing[cop].items()):
            if kind.startswith(UPDATED) and kind.removeprefix(UPDATED) in differing[cop]:
                continue
            print(f"      {kind}: {example}")
    if silent := sorted((named & cops) - differing.keys(), key=lambda cop: (cop not in have, cop)):
        print("\nNamed in the changelog though no answer differs. Read the entries of those marked:")
        for cop in silent:
            print(f"{'*' if cop in have else ' '} {cop}")
    print()


def examples():
    """The cops of tests/fixtures/ours, each with the hash of its examples."""
    rows = [line.split("\t") for line in (EXAMPLES / "index.tsv").read_text().splitlines()]
    return [f"{cop} {hash}" for cop, _, hash in rows]


def ask_examples():
    evidence, same = kept([])
    reference = at(REFERENCE, "reference")
    for number in evidence:
        version, differing = at(number), collections.defaultdict(dict)
        for side in (version, reference):
            side.checkout()
        compare_examples(version, reference, differing, collections.Counter())
        for cop, kinds in sorted(differing.items()):
            if number in same["cop", cop]:
                same["cop", cop].remove(number)
                print(f"{cop} isn't claimed for {number} any more, {', '.join(f'{k}: {v}' for k, v in kinds.items())}")
        note_examples(same, number)
    write_rows(evidence, same)


def note_examples(same, number):
    for name in examples():
        if number not in same["examples", name]:
            same["examples", name].append(number)


def write_table():
    compared = {file.parent.name: json.loads(file.read_text()) for file in WORK.glob("*/found.json")}
    # The table may know more by now than a comparison with other examples.
    compared = {number: found for number, found in compared.items()
                if found["reference"] == REFERENCE and found.get("examples") == examples()}
    evidence, same = kept(compared.keys())
    for number, found in compared.items():
        # Nearly every command would be RuboCop's without its default format.
        if not GEM and "progress" not in found["formats"]:
            continue
        gems = " ".join(f"{gem} {version}" for gem, version in found["gems"].items())
        evidence[number] = f"{found['inputs']} inputs, {found['files']} files, {gems}"
        for name in found["formats"]:
            same["format", name].append(number)
        others = LEFT_OUT.union(found["differing"], found["removed"], found["added"])
        for cop in found["asked"].keys() - others:
            same["cop", cop].append(number)
        note_examples(same, number)
    write_rows(evidence, same)


def write_rows(evidence, same):
    newest_first = functools.partial(sorted, key=numeric, reverse=True)
    what = f"other releases of {GEM} and RuboCop as in these" if GEM else "other RuboCops as in the reference"
    lines = [f"# What is the same in {what}. Written by script/versions.py.",
             f"reference\t{REFERENCE}\t-"]
    lines += [f"version\t{number}\t{evidence[number]}" for number in newest_first(evidence)]
    lines += [f"{kind}\t{name}\t{' '.join(newest_first(where))}" for (kind, name), where in sorted(same.items()) if where]
    TABLE.write_text("\n".join(lines) + "\n")
    print(f"wrote {TABLE.relative_to(ROOT)}: {len(evidence)} versions")


def kept(compared):
    """What the table has on versions that were compared with this reference elsewhere."""
    rows = [line.split("\t") for line in TABLE.read_text().splitlines() if not line.startswith("#")]
    evidence, same = {}, collections.defaultdict(list)
    if ["reference", REFERENCE, "-"] in rows:
        evidence = {name: text for kind, name, text in rows if kind == "version" and name not in compared}
        for kind, name, where in rows:
            if (kind in ("cop", "format") or kind == "examples" and name in examples()) and (numbers := [n for n in where.split() if n in evidence]):
                same[kind, name] = numbers
    return evidence, same


def run(command, **options):
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True, **options).stdout


if __name__ == "__main__":
    main()
