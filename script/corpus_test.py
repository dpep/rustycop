#!/usr/bin/env python3
"""The corpus comparison must be able to fail. Stand-ins for both linters print
canned reports, wrong in one way each. Run by `cargo test`."""

import contextlib
import copy
import io
import json
import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
import corpus

COP = "Style/Not"
OFFENSE = {
    "severity": "convention",
    "message": "Use `!` instead of `not`.",
    "cop_name": COP,
    "corrected": False,
    "correctable": True,
    "location": {"start_line": 1, "start_column": 1, "last_line": 1, "last_column": 3, "length": 3},
    "correction": {"safe": True, "edits": [{"begin_pos": 0, "end_pos": 4, "replacement": "!"}]},
}
REPORT = {
    "metadata": {"rubocop_version": "1.93.0"},
    "files": [{"path": "a.rb", "offenses": [OFFENSE]}, {"path": "b.rb", "offenses": []}],
}


class CorpusTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = pathlib.Path(work.name)
        self.dir = self.work / "project"
        self.dir.mkdir()
        (self.dir / "a.rb").write_text("not a\n")
        os.environ["RUBOCOP"] = str(self.work / "rubocop")
        os.environ.pop("BUNDLE_GEMFILE", None)
        self.print("rubocop", json.dumps(REPORT))
        self.print("rustycop", json.dumps(REPORT))

    def print(self, name, output, status=0):
        """Installs a linter that notes its arguments and prints `output`."""
        (self.work / f"{name}.out").write_text(output)
        script = self.work / name
        script.write_text(
            f'#!/bin/sh\necho "$@" >>"{script}.args"\ncat "{script}.out"\necho oops >&2\nexit {status}\n'
        )
        script.chmod(0o755)

    def compare(self, *args):
        out = io.StringIO()
        binary = ["--binary", str(self.work / "rustycop"), "--cache", str(self.work / "cache")]
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = corpus.main([str(self.dir), *binary, *(args or ["--only", COP])])
        return status, out.getvalue()

    def assert_result(self, status, text, *args):
        result = self.compare(*args)
        self.assertEqual(result[0], status, result[1])
        self.assertIn(text, result[1])

    def calls(self, name):
        args = self.work / f"{name}.args"
        return args.read_text().splitlines() if args.exists() else []

    def ours(self, change):
        report = copy.deepcopy(REPORT)
        change(report["files"][0]["offenses"][0], report)
        self.print("rustycop", json.dumps(report))

    def test_equal_reports_match(self):
        self.assert_result(0, "1 offenses, 0 missing, 0 extra; 1 cops match")
        self.assertIn("--no-fallback", self.calls("rustycop")[0])

    def test_each_difference_is_found(self):
        def remove(offense, report):
            report["files"][0]["offenses"].remove(offense)

        changes = {
            "line": lambda o, _: o["location"].update(start_line=2),
            "column": lambda o, _: o["location"].update(start_column=2),
            "last column": lambda o, _: o["location"].update(last_column=4),
            "length": lambda o, _: o["location"].update(length=4),
            "severity": lambda o, _: o.update(severity="warning"),
            "message": lambda o, _: o.update(message="Use `!`."),
            "correctable": lambda o, _: o.update(correctable=False),
            "no correction": lambda o, _: o.pop("correction"),
            "safety": lambda o, _: o["correction"].update(safe=False),
            "edit": lambda o, _: o["correction"]["edits"][0].update(replacement="! "),
            "file": lambda _, r: r.update(files=[{**r["files"][0], "path": "b.rb"}, {"path": "a.rb", "offenses": []}]),
        }
        for name, change in changes.items():
            with self.subTest(name):
                self.ours(change)
                self.assert_result(1, "1 missing, 1 extra; 0 cops match, 1 differ")
        self.ours(remove)
        self.assert_result(1, "1 missing, 0 extra; 0 cops match, 1 differ")
        self.ours(lambda o, r: r["files"][0]["offenses"].append(o))
        self.assert_result(1, "0 missing, 1 extra; 0 cops match, 1 differ")

    def test_an_offense_from_a_cop_nobody_asked_for_is_extra(self):
        self.ours(lambda o, r: r["files"][1]["offenses"].append({**o, "cop_name": "Style/Other"}))
        self.assert_result(1, "Style/Other")

    def test_files_that_do_not_parse_are_compared(self):
        def broken(report, line):
            at = {**OFFENSE["location"], "start_line": line}
            syntax = {**OFFENSE, "cop_name": "Lint/Syntax", "location": at}
            report["files"][1]["offenses"] = [syntax]
            return json.dumps(report)

        report = copy.deepcopy(REPORT)
        self.print("rubocop", broken(report, 1))
        self.print("rustycop", broken(report, 1))
        self.assert_result(0, "2 offenses, 0 missing, 0 extra; 2 cops match")
        self.print("rustycop", broken(report, 2))
        self.assert_result(1, "1 missing, 1 extra; 1 cops match, 1 differ")
        report["files"][0]["offenses"] = []
        self.print("rubocop", broken(report, 2))
        self.print("rustycop", broken(report, 2))
        (self.dir / "a.rb").write_text("not\n")
        self.assert_result(3, "unexercised here, so not shown to match: Style/Not")

    def test_a_file_we_did_not_inspect_is_a_difference(self):
        self.ours(lambda _, r: r["files"].pop())
        self.assert_result(1, "1 files only RuboCop inspected, such as b.rb")

    def test_an_error_in_our_report_is_a_difference(self):
        self.ours(lambda _, r: r["files"][1].update(errors=["Style/Not panicked"]))
        self.assert_result(1, "1 errors from rustycop, such as b.rb: Style/Not panicked")

    def test_options_reach_both_linters_and_need_named_cops(self):
        options = self.work / "options.yml"
        options.write_text(f"{COP}:\n  EnforcedStyle: odd\n")
        self.assert_result(2, "--config needs --only", "--config", str(options))
        self.compare()
        self.assert_result(0, "1 cops match", "--config", str(options), "--only", COP)
        self.assertEqual(len(self.calls("rubocop")), 2, "another config is another report")
        self.assertIn(f"--only {COP}", self.calls("rubocop")[1])

    def test_a_silent_cop_is_not_a_match(self):
        self.ours(lambda _, r: r["files"][0].update(offenses=[]))
        self.assert_result(3, "unexercised here, so not shown to match: Style/NilLambda", "--only", "Style/NilLambda")

    def test_a_missing_binary_is_an_error(self):
        (self.work / "rustycop").unlink()
        self.assert_result(2, "no binary at")

    def test_our_empty_or_failed_report_is_an_error(self):
        for output, status, text in [
            ("", 0, "rustycop did not print JSON"),
            ("{}", 0, "rustycop reported no files"),
            ('{"files": []}', 0, "rustycop reported no files"),
            (json.dumps(REPORT), 2, "rustycop exited with 2: oops"),
        ]:
            with self.subTest(text, output=output):
                self.print("rustycop", output, status)
                self.assert_result(2, text)

    def test_a_useless_reference_is_an_error_and_is_not_kept(self):
        other = {**REPORT, "metadata": {"rubocop_version": "1.92.0"}}
        for output, text in [
            ("", "RuboCop did not print JSON"),
            ('{"files": []}', "RuboCop reported no files"),
            (json.dumps(other), "version 1.92.0, not 1.93.0"),
        ]:
            with self.subTest(text):
                self.print("rubocop", output)
                self.assert_result(2, text)
        self.print("rubocop", json.dumps(REPORT))
        self.assert_result(0, "1 cops match")

    def test_rubocop_runs_again_only_when_its_answer_could_change(self):
        for _ in range(2):
            self.compare()
        self.compare("--only", "Style/NilLambda")
        self.assertEqual(len(self.calls("rubocop")), 1)
        (self.dir / "a.rb").write_text("not b\n")
        self.compare()
        self.assertEqual(len(self.calls("rubocop")), 2)
        self.compare("--only", COP, "--ruby", "3.3")
        self.assertEqual(len(self.calls("rubocop")), 3)

    def test_a_misspelt_cop_is_an_error(self):
        self.assert_result(2, "no such cop: Style/Knot", "--only", "Style/Knot")


if __name__ == "__main__":
    unittest.main()
