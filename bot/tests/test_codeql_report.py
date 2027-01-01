"""CodeQL's report (.github/ci/codeql_report.py, #9289): each new critical or high alert outside test
code becomes one issue for the night bot, once; and as the repository is public and its alerts are not,
nothing an issue or a run's log says gives away what an alert found."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tests.workflow_steps import workflow

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "codeql_report.py"

_spec = importlib.util.spec_from_file_location("codeql_report", SCRIPT)
codeql_report = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(codeql_report)

#: What an alert says of the flaw: none of these may leave the script.
SECRETS = ("rs/path-injection", "Uncontrolled path", "user-provided value", "crates/server/src/files.rs", "4711", "cwe-022")


def alert(number, severity="high", created_at="2026-12-27T03:50:00Z", classes=()):
    """An alert as GitHub's REST API gives it."""
    return {
        "number": number, "created_at": created_at, "state": "open",
        "html_url": f"https://github.com/o/r/security/code-scanning/{number}",
        "rule": {"id": SECRETS[0], "name": SECRETS[0], "description": SECRETS[1], "severity": "error",
                 "security_severity_level": severity, "tags": ["security", f"external/cwe/{SECRETS[5]}"]},
        "tool": {"name": "CodeQL"},
        "most_recent_instance": {"ref": "refs/heads/main", "classifications": list(classes),
                                 "message": {"text": f"This path depends on a {SECRETS[2]}."},
                                 "location": {"path": SECRETS[3], "start_line": int(SECRETS[4])}},
    }


class GitHub:
    """A stand-in for `gh` that keeps the issues it opens, so a second run reads the first's."""

    def __init__(self, alerts, issues=()):
        self.alerts, self.issues, self.created, self.reads = alerts, list(issues), [], []

    def __call__(self, *args):
        if args[:3] == ("api", "--paginate", "--slurp"):
            self.reads.append(args[3])
            found = self.alerts if "/code-scanning/alerts?" in args[3] else self.issues
            return json.dumps([found[:1], found[1:]])  # two pages
        assert args[:2] == ("issue", "create"), args
        self.created.append(args)
        self.file(args[args.index("--body") + 1])
        return f"https://github.com/o/r/issues/{len(self.issues)}\n"

    def file(self, body, state="open", login=codeql_report.AUTHOR):
        self.issues.append({"number": len(self.issues) + 1, "state": state, "body": body, "user": {"login": login}})

    def flag(self, name):
        """Every value of a flag, by the issue opened."""
        return [[call[i + 1] for i, arg in enumerate(call) if arg == name] for call in self.created]

    def about(self):
        """The alerts each opened issue is marked with."""
        return [[int(n) for n in codeql_report.MARKED.findall(body)] for [body] in self.flag("--body")]


def play(github):
    out = io.StringIO()
    with contextlib.redirect_stdout(out), mock.patch.dict(os.environ, {"RUN_URL": "https://run/1", "ASSIGNEES": "ann,bo"}):
        assert codeql_report.main(["--repo", "o/r"], github) == 0
    return out.getvalue()


class FiledTests(unittest.TestCase):
    def test_only_a_new_critical_or_high_alert_outside_test_code_is_filed(self):
        github = GitHub([
            alert(20), alert(21, "critical"), alert(22, classes=["library"]),
            alert(9, created_at="2026-12-25T10:54:00Z"),  # the backlog
            alert(23, classes=["test"]), alert(24, classes=["library", "test"]),
            alert(25, "medium"), alert(26, "low"), alert(27, None),
            alert(28), alert(29),
        ])
        github.file(codeql_report.MARKER % 28)
        github.file(codeql_report.MARKER % 29, state="closed")
        play(github)
        self.assertEqual(github.about(), [[20], [21], [22]])

    def test_the_cutoff_is_the_first_moment_that_is_new(self):
        github = GitHub([alert(1, created_at="2026-12-25T10:59:59Z"), alert(2, created_at=codeql_report.CUTOFF)])
        play(github)
        self.assertEqual(github.about(), [[2]])

    def test_a_second_run_files_nothing_again(self):
        for count in (2, codeql_report.CAP + 1):
            github = GitHub([alert(n) for n in range(1, count + 1)])
            play(github)
            opened = len(github.created)
            github.issues[0]["state"] = "closed"
            self.assertIn("No new", play(github))
            self.assertEqual(len(github.created), opened)

    def test_a_marker_counts_only_in_an_issue_the_workflows_opened_and_for_its_whole_number(self):
        # Anyone may open an issue here, so another's marker must not hide an alert; 12's is not 1's.
        github = GitHub([alert(1)])
        github.file(codeql_report.MARKER % 1, login="someone")
        github.file(codeql_report.MARKER % 12)
        github.file(None)
        play(github)
        self.assertEqual(github.about(), [[1]])

    def test_it_reads_codeqls_open_alerts_on_main_and_issues_in_every_state(self):
        github = GitHub([])
        play(github)
        alerts, issues = github.reads
        for part in ("repos/o/r/code-scanning/alerts?", "tool_name=CodeQL&", "state=open&", "ref=refs/heads/main&"):
            self.assertIn(part, alerts)
        for part in ("repos/o/r/issues?", "state=all&", "creator=github-actions%5Bbot%5D&"):
            self.assertIn(part, issues)

    def test_an_alerts_own_issue_is_queued_for_the_night_bot(self):
        github = GitHub([alert(1, "critical"), alert(2)])
        play(github)
        # A critical one goes to strong models alone, one of which must confirm a false positive (#10608).
        self.assertEqual(github.flag("--label"),
                         [["architecture", "bot:build", "difficulty:hard"], ["architecture", "bot:build"]])
        self.assertEqual(github.flag("--assignee"), [[], []])

    def test_an_issue_that_lists_many_is_a_persons_and_assigned(self):
        github = GitHub([alert(n) for n in range(1, codeql_report.CAP + 2)])
        play(github)
        self.assertEqual(github.flag("--label"), [["architecture", "human"]])
        self.assertEqual(github.flag("--assignee"), [["ann,bo"]])  # #6078


#: A crate whose `app.rs` is live but for its inline tests, and whose `app_tests.rs`, and `help.rs` under it, only
#: tests compile; `kit.rs` is live under a feature, `both.rs` in the binary, and `moved.rs` is not `#[path]`'s file.
CRATE = {
    "crates/a/src/lib.rs": """mod app;
#[cfg(test)]
mod app_tests;
#[cfg(any(test, feature = "testkit"))]
pub mod kit;
#[cfg(test)]
mod both;
#[cfg(test)]
#[path = "elsewhere.rs"]
mod moved;
""",
    "crates/a/src/main.rs": "mod both;\n",
    "crates/a/src/app.rs": """fn live() {
    go();
}

#[cfg(test)]
#[expect(clippy::all, reason = "why")]
mod tests {
    fn helper() {
        go();
    }
}

fn live_too() {}
""",
    "crates/a/src/app_tests.rs": "mod help;\n\nfn helper() {}\n",
    "crates/a/src/app_tests/help.rs": "fn help() {}\n",
    "crates/a/src/kit.rs": "fn kit() {}\n",
    "crates/a/src/both.rs": "fn both() {}\n",
    "crates/a/src/moved.rs": "fn moved() {}\n",
    "crates/a/src/stray.rs": "fn stray() {}\n",
    "crates/a/src/open.rs": "#[cfg(test)]\nmod tests {\n    fn no_end() {}\n",
    "crates/a/tests/all/main.rs": "fn whole() {}\n",
}


class RustTestCodeTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for path, text in CRATE.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text, encoding="utf-8")

    def test_only_code_that_only_tests_compile_is_test_code(self):
        for path, line, expected in (
            ("crates/a/src/app.rs", 2, False), ("crates/a/src/app.rs", 9, True), ("crates/a/src/app.rs", 11, True),
            ("crates/a/src/app.rs", 13, False),
            ("crates/a/src/app_tests.rs", 3, True), ("crates/a/src/app_tests/help.rs", 1, True),
            ("crates/a/tests/all/main.rs", 1, True),
            # Live somewhere, or not to be told: filed.
            ("crates/a/src/kit.rs", 1, False), ("crates/a/src/both.rs", 1, False), ("crates/a/src/moved.rs", 1, False),
            ("crates/a/src/stray.rs", 1, False), ("crates/a/src/open.rs", 3, False), ("crates/a/src/lib.rs", 1, False),
            ("crates/a/src/gone.rs", 1, False), ("apps/web/tests/a.rs", 1, False), ("", 0, False),
        ):
            with self.subTest(path=path, line=line):
                self.assertIs(codeql_report.rust_test_code(self.root, path, line), expected)

    def at(self, number, line, commit="abc"):
        found = alert(number)
        found["most_recent_instance"].update(
            commit_sha=commit, location={"path": "crates/a/src/app.rs", "start_line": line})
        return found

    def test_an_alert_in_rust_test_code_is_left_out_and_counted_without_its_place(self):
        github = GitHub([self.at(1, 2), self.at(2, 9), self.at(3, 9, commit="another"), self.at(4, 9, commit=None)])
        with mock.patch.object(codeql_report, "ROOT", self.root), mock.patch.dict(os.environ, {"GITHUB_SHA": "abc"}):
            printed = play(github)
        # A line of another commit may be anything in this one, so 3 and 4 are filed.
        self.assertEqual(github.about(), [[1], [3], [4]])
        self.assertIn("Left out 1 new alert(s) in Rust test code.", printed)
        self.assertNotIn("app.rs", printed)

    def test_the_job_checks_out_the_rust_it_looks_alerts_up_in(self):
        self.assertRegex(workflow("codeql.yml"), r"sparse-checkout: \|\n +\.github/ci\n +crates\n")


class CapTests(unittest.TestCase):
    def test_up_to_the_cap_each_alert_has_its_issue_and_above_it_one_issue_lists_them(self):
        cap = codeql_report.CAP
        github = GitHub([alert(n) for n in range(1, cap + 1)])
        play(github)
        self.assertEqual(github.about(), [[n] for n in range(1, cap + 1)])

        github = GitHub([alert(1, "critical"), *(alert(n) for n in range(2, cap + 2))])
        play(github)
        self.assertEqual(github.about(), [list(range(1, cap + 2))])
        [[title]], [[body]] = github.flag("--title"), github.flag("--body")
        self.assertEqual(title, f"Patch: fix {cap + 1} new code scanning alerts (1 critical, {cap} high)")
        for n in range(1, cap + 2):
            self.assertIn(f"(https://github.com/o/r/security/code-scanning/{n})", body)

    def test_a_list_too_long_for_one_issue_goes_on_in_the_next_run(self):
        most = codeql_report.LISTED
        github = GitHub([alert(n) for n in range(100_000, 100_000 + most + 20)])
        self.assertIn("The next run files the rest.", play(github))
        [[body]] = github.flag("--body")
        self.assertLess(len(body), 65_536)
        play(github)
        self.assertEqual([len(numbers) for numbers in github.about()], [most, 20])


class NothingOfTheFlawTests(unittest.TestCase):
    def assertSaysNothing(self, text):
        for secret in SECRETS:
            self.assertNotIn(secret, text)

    def test_no_title_body_or_line_printed_names_the_rule_the_path_or_the_message(self):
        for count in (1, codeql_report.CAP + 1):
            github = GitHub([alert(n) for n in range(1, count + 1)])
            printed = play(github)
            self.assertTrue(github.created)
            self.assertSaysNothing(printed)
            for call in github.created:
                self.assertSaysNothing("\n".join(call))

    def test_an_issue_says_the_number_the_severity_and_the_link(self):
        github = GitHub([alert(31, "critical")])
        play(github)
        self.assertEqual(github.flag("--title"), [["Patch: fix code scanning alert 31 (critical severity)"]])
        [[body]] = github.flag("--body")
        self.assertIn("- [Alert 31](https://github.com/o/r/security/code-scanning/31), critical", body)

    def test_a_failed_request_prints_its_status_and_not_its_answer(self):
        # `gh api` prints a refusal's body to stdout, and a later page can fail after earlier ones came.
        fail = f"import sys; print({SECRETS[1]!r}); sys.exit({SECRETS[0]!r} + ' (HTTP 403)')"
        real = codeql_report.subprocess.run
        with mock.patch.object(codeql_report.subprocess, "run", lambda args, **how: real([sys.executable, "-c", fail], **how)):
            with self.assertRaises(SystemExit) as stopped:
                codeql_report.gh("api", "repos/o/r")
        self.assertEqual(str(stopped.exception), "gh api failed (HTTP 403)")


class WorkflowTests(unittest.TestCase):
    def setUp(self):
        self.text = workflow("codeql.yml")
        self.job = self.text[self.text.index("\n  report:\n"):]

    def test_it_runs_after_the_scans_a_failed_one_too_but_not_in_a_cancelled_run(self):
        self.assertIn("    needs: analyze\n", self.job)
        self.assertIn("    if: vars.RELEASE_LINE_OWNER == 'true' && (!cancelled() && needs.analyze.result != 'skipped')\n", self.job)

    def test_only_this_job_may_write_issues_and_it_only_reads_the_alerts(self):
        grants = re.findall(r"(?m)^      ([a-z-]+: (?:read|write))\b", self.job)
        self.assertEqual(grants, ["contents: read", "security-events: read", "issues: write"])
        self.assertEqual(self.text.count("issues: write"), 1)

    def test_two_runs_never_file_at_once(self):
        self.assertIn("    concurrency:\n      group: codeql-report\n      cancel-in-progress: false\n", self.job)


if __name__ == "__main__":
    unittest.main()
