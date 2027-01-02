#!/usr/bin/env python3
"""Write the module lists of src/cops from the files that are there.

usage: script/cops.py [--check]

Run it after adding or removing a cop or a helper, and after merging branches
that did: git keeps both sides' lines, and this puts them in order. --check
changes nothing and exits with 1 if a list is out of date.

Both name the cops with examples in tests/fixtures/ours* that other RuboCops weren't asked about, as src/versions.tsv then
claims more than it should. See docs/internal/rubocop-releases.md.
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
COPS = ROOT / "src/cops"
KEYWORDS = {"for", "loop"}
NOTE = "// Written by script/cops.py.\n\n"


def names(directory):
    files = (f.stem for f in directory.glob("*.rs") if f.stem != "mod")
    return sorted(files)


def top(departments):
    mods = [f"mod {name};" for name in departments] + ["pub mod support;"]
    adds = [f"    {name}::add_to(&mut cops);" for name in departments]
    return (
        "//! Built-in cops. They may import only `crate::plugin` and `cops::support`.\n"
        + NOTE
        + "\n".join(sorted(mods, key=lambda line: line.split()[-1]))
        + "\n\nuse crate::plugin::CopDef;\n\n"
        + "pub(crate) fn all() -> Vec<CopDef> {\n    let mut cops = Vec::new();\n"
        + "\n".join(adds)
        + "\n    cops\n}\n"
    )


def department(cops):
    cops = [f"r#{name}" if name in KEYWORDS else name for name in cops]
    return (
        NOTE
        + "\n".join(f"mod {name};" for name in cops)
        + "\n\nuse crate::plugin::CopDef;\n\n"
        + "pub(super) fn add_to(cops: &mut Vec<CopDef>) {\n"
        + "\n".join(f"    cops.push({name}::def());" for name in cops)
        + "\n}\n"
    )


def support(helpers):
    return (
        "//! What several cops need, in files named after RuboCop's mixins.\n"
        + NOTE
        + "\n".join(f"pub mod {name};" for name in helpers)
        + "\n"
    )


def unasked():
    """Cops whose examples, as they are now, not every version in the table has answered."""
    gems = [table.stem for table in (ROOT / "src/versions").glob("*.tsv")]
    sets = [("src/versions.tsv", "ours"), *((f"src/versions/{gem}.tsv", f"ours-{gem}") for gem in sorted(gems))]
    return [cop for table, examples in sets for cop in unasked_in(ROOT / table, ROOT / "tests/fixtures" / examples)]


def unasked_in(table, examples):
    table = [line.split("\t") for line in table.read_text().splitlines() if line[0] != "#"]
    versions = {name for kind, name, _ in table if kind == "version"}
    asked = {name: set(where.split()) for kind, name, where in table if kind == "examples"}
    rows = [line.split("\t") for line in (examples / "index.tsv").read_text().splitlines()]
    return [cop for cop, _, hash in rows if asked.get(f"{cop} {hash}", set()) != versions]


def main(args):
    if cops := unasked():
        more = f" and {len(cops) - 5} more" if cops[5:] else ""
        print(f"note: other RuboCops were not asked about our examples for {', '.join(cops[:5])}{more}; "
              "run script/versions.py --examples before they get to main", file=sys.stderr)
    departments = sorted(d.name for d in COPS.iterdir() if d.is_dir() and d.name != "support" and names(d))
    lists = {COPS: top(departments), COPS / "support": support(names(COPS / "support"))}
    for name in departments:
        lists[COPS / name] = department(names(COPS / name))
    stale = []
    for directory, text in lists.items():
        path = directory / "mod.rs"
        if not path.exists() or path.read_text() != text:
            stale.append(str(path.relative_to(ROOT)))
            if args != ["--check"]:
                path.write_text(text)
    if stale and args == ["--check"]:
        print(f"out of date: {', '.join(stale)}; run script/cops.py", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["--check"]):
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1:]))
