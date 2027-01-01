"""Prints the code to try patterns on, one JSON object a line.

    script/pattern/sources.py GEM_DIRECTORY... -- PROJECT:COUNT... > sources.jsonl

That is examples recorded for RuboCop's own cops, the examples in the comments
of each gem's cops, a few snippets of rare syntax, and an even sample of the
Ruby files of each project.
"""

import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
EXAMPLES_PER_COP = 12


def emit(path, source):
    print(json.dumps({"path": str(path), "source": source}))


def fixtures():
    for file in sorted((ROOT / "tests/fixtures/rubocop").glob("*/**/*.json")):
        examples = json.loads(file.read_text())["examples"]
        step = max(1, len(examples) // EXAMPLES_PER_COP)
        for example in examples[::step]:
            source = example["source"]
            if isinstance(source, list):
                emit(example["spec"], "\n".join(source))


def documented(gem):
    for file in sorted(pathlib.Path(gem).glob("lib/**/cop/**/*.rb")):
        text = file.read_text()
        for block in re.findall(r"#\s+@example.*\n((?:\s*#(?:   .*)?\n)+)", text):
            lines = [re.sub(r"^\s*#(   )?", "", line) for line in block.splitlines()]
            for snippet in re.split(r"\n\s*\n", "\n".join(lines)):
                emit(file.name, snippet)


def sample(project, count):
    root = pathlib.Path(project)
    paths = sorted(path for path in root.rglob("*.rb") if path.is_file())
    for path in paths[:: max(1, len(paths) // count)][:count]:
        emit(path.relative_to(root), path.read_text())


def main():
    split = sys.argv.index("--")
    for file in sorted((ROOT / "tests/tree").glob("*.rb")) + [HERE / "odd.rb"]:
        for snippet in file.read_text().split("\n\n"):
            emit(file.name, snippet)
    fixtures()
    for gem in sys.argv[1:split]:
        documented(gem)
    for project in sys.argv[split + 1 :]:
        path, count = project.rsplit(":", 1)
        sample(path, int(count))


main()
