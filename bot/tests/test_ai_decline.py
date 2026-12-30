"""The daily comparison of the AI with its last release (ai-decline.yml, .github/ci/ai_decline.py, #10154):
whom it plays, what it says of each verdict, and the one issue of a decline. The workflow's own steps run
here against a stand-in for `jackioh`."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from tests.workflow_steps import step_script, workflow

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "ai_decline.py"
COMPARE = REPO_ROOT / "crates" / "tools" / "src" / "compare_ai.rs"

_spec = importlib.util.spec_from_file_location("ai_decline", SCRIPT)
ai_decline = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ai_decline)

HOUR = 3600


def log(verdict, tail=""):
    """compare-ai's output, its progress and its error among the report's lines."""
    return ("compare-ai: building v0.0.1's AI on today's engine\ncompare-ai: 1 of 2 deals played\n"
            "compare-ai: 2 of 2 deals played\n[compare-ai] today's AI (abc) against v0.0.1's (def), on catalog v0.0.2\n"
            f"[compare-ai] verdict: {verdict}\n[compare-ai] 61s, the older AI's build included\n{tail}")


WORSE = log("worse", "Error: compare-ai failed: today's AI is worse than v0.0.1's\n")
UNCLEAN = log("no difference shown", "Error: compare-ai failed: games not clean:\ncompare-ai:4 (today's AI on p1): thrown: ~~~ x\n")


class Opponent(unittest.TestCase):
    def picked(self, *ages):
        """The version picked of releases these many hours old, the oldest first."""
        shipped = [{"version": f"v{age}", "commit": str(age)} for age in ages]
        return ai_decline.opponent(shipped, lambda commit: -int(commit) * HOUR, 0)

    def test_it_is_the_newest_release_at_least_a_day_old(self):
        self.assertEqual(self.picked(50, 30, 24, 23, 1), "v24")
        self.assertEqual(self.picked(50, 30), "v30")
        self.assertEqual(self.picked(5, 1), "v5")

    def test_two_runs_a_day_apart_leave_no_change_between_them_unplayed(self):
        # The second run's opponent is a release the first run's AI already held.
        for first in range(0, 72):
            second = first + ai_decline.MIN_AGE_HOURS
            released = [hour for hour in range(0, 100, 5) if hour <= second]
            shipped = [{"version": str(hour), "commit": str(hour)} for hour in released]
            picked = ai_decline.opponent(shipped, lambda commit: int(commit) * HOUR, second * HOUR)
            self.assertLessEqual(int(picked), first)


class Report(unittest.TestCase):
    def test_its_words_are_compare_ais(self):
        source = COMPARE.read_text(encoding="utf-8")
        for word in (ai_decline.BETTER, ai_decline.WORSE, ai_decline.SAME):
            self.assertIn(f'=> "{word}"', source)
        self.assertIn(f"[compare-ai] verdict: {ai_decline.NOT_COMPARED}", source)
        self.assertIn(f"{ai_decline.UNCLEAN}:\\n", source)
        self.assertIn('eprintln!("compare-ai: {done} of {} deals played"', source)

    def test_a_verdict_with_no_finding_files_nothing(self):
        for verdict, heading in (("better", "## Better"), ("no difference shown", "## No difference shown")):
            summary, body, compared = ai_decline.report(log(verdict), 0, "https://run/1")
            self.assertTrue(summary.startswith(heading), summary)
            self.assertIn(f"[compare-ai] verdict: {verdict}", summary)
            self.assertNotIn("deals played", summary)
            self.assertEqual((body, compared), (None, True))

    def test_not_compared_says_so_and_claims_nothing(self):
        summary, body, compared = ai_decline.report(log("not compared"), 0, "")
        self.assertTrue(summary.startswith("## NOT COMPARED: no game was played, and this is no pass"), summary)
        for claim in ("better", "worse", "no difference"):
            self.assertNotIn(claim, summary.lower())
        self.assertEqual((body, compared), (None, True))

    def test_a_worse_ai_is_filed_with_its_numbers_and_its_run(self):
        summary, body, compared = ai_decline.report(WORSE, 1, "https://run/1")
        self.assertTrue(summary.startswith("## Worse"), summary)
        self.assertTrue(compared)
        for said in ("https://run/1", "[compare-ai] verdict: worse", "The AI got worse", "--deals 800"):
            self.assertIn(said, body)
        self.assertNotIn("A game was not clean", body)

    def test_a_game_that_is_not_clean_is_filed_whatever_the_verdict(self):
        summary, body, _ = ai_decline.report(UNCLEAN, 1, "")
        self.assertTrue(summary.startswith("## No difference shown; a game was not clean"), summary)
        self.assertIn("A game was not clean", body)
        self.assertNotIn("The AI got worse", body)
        # Nothing a game printed ends the fence.
        self.assertEqual(body.count("~~~"), 2)

    def test_no_verdict_or_one_the_exit_code_denies_is_broken_and_never_a_pass(self):
        for text, code in (("error: no such version\n", 1), ("", 0), (WORSE, 0), (log("better"), 1), (log("great"), 0)):
            summary, body, compared = ai_decline.report(text, code, "")
            self.assertTrue(summary.startswith("## The comparison broke before a verdict"), summary)
            self.assertEqual((body, compared), (None, False))

    def test_a_long_log_is_cut_to_fit_an_issue(self):
        _, body, _ = ai_decline.report("x" * 200_000 + "\n" + WORSE, 1, "")
        self.assertLess(len(body), 65_536)
        self.assertIn("verdict: worse", body)


class Filing(unittest.TestCase):
    def filed(self, issues):
        calls = []

        def gh(*args):
            calls.append(args)
            if args[1:3] == ("issue", "list"):
                return json.dumps(issues)
            return "https://github.com/o/r/issues/12\n" if args[1:3] == ("issue", "create") else ""

        return ai_decline.file(gh, "o/r", "the body"), calls

    def test_the_first_decline_opens_an_issue_and_queues_the_night_bot(self):
        said, calls = self.filed([{"number": 7, "title": f"{ai_decline.TITLE} (old)"}])
        self.assertIn("issues/12", said)
        listed, created, handed = calls
        # Only the workflows' own issue counts.
        self.assertIn("author:app/github-actions", listed[listed.index("--search") + 1])
        self.assertEqual(created[created.index("--title") + 1], ai_decline.TITLE)
        self.assertEqual([created[at + 1] for at, arg in enumerate(created) if arg == "--label"], ["patch", "difficulty:hard"])
        self.assertEqual(handed[1:4], ("issue", "edit", "12"))
        self.assertIn("jgoetzmann-bot", handed)
        self.assertIn("bot:build", handed)

    def test_while_it_is_open_the_next_decline_comments(self):
        said, calls = self.filed([{"number": 7, "title": ai_decline.TITLE}])
        self.assertEqual(said, "Commented on #7.")
        self.assertEqual([call[2] for call in calls], ["list", "comment"])


class Steps(unittest.TestCase):
    """The play and report steps, run as the runner would."""

    def run_steps(self, printed, code, **inputs):
        text = workflow("ai-decline.yml")
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "target/release").mkdir(parents=True)
            (root / ".github").symlink_to(REPO_ROOT / ".github")
            tool = root / "target/release/jackioh"
            tool.write_text(f'#!/bin/sh\necho "$@" > asked\ncat printed\nexit {code}\n', encoding="utf-8")
            tool.chmod(0o755)
            (root / "printed").write_text(printed, encoding="utf-8")
            env = {**os.environ, "RUNNER_TEMP": folder, "GITHUB_OUTPUT": f"{folder}/output", "GITHUB_STEP_SUMMARY": f"{folder}/summary",
                   "RUN_URL": "https://run/1", "AGAINST": "v0.0.1", "DEALS": "", **inputs}
            played = subprocess.run(["bash", "-e", "-c", step_script(text, "play")], cwd=root, env=env, capture_output=True, text=True)
            self.assertEqual(played.returncode, 0, played.stderr)
            output = dict(line.split("=", 1) for line in (root / "output").read_text().splitlines())
            env["CODE"] = output["code"]
            done = subprocess.run(["bash", "-e", "-c", step_script(text, "report")], cwd=root, env=env, capture_output=True, text=True)
            return {"asked": (root / "asked").read_text().strip(), "code": done.returncode, "said": done.stdout,
                    "summary": (root / "summary").read_text(), "filed": "file=true" in (root / "output").read_text(),
                    "issue": (root / "ai-decline/issue.md").exists()}

    def test_a_decline_is_shown_filed_and_leaves_the_run_green(self):
        run = self.run_steps(WORSE, 1, DEALS="40")
        self.assertEqual(run["asked"], "compare-ai --against=v0.0.1 --deals=40")
        self.assertEqual((run["code"], run["filed"], run["issue"]), (0, True, True))
        self.assertIn("## Worse", run["summary"])
        self.assertIn("::warning::The AI plays worse", run["said"])

    def test_no_difference_is_quiet_and_not_compared_warns(self):
        run = self.run_steps(log("no difference shown"), 0)
        self.assertEqual(run["asked"], "compare-ai --against=v0.0.1")
        self.assertEqual((run["code"], run["filed"], "::warning::" in run["said"]), (0, False, False))
        run = self.run_steps(log("not compared"), 0)
        self.assertEqual((run["code"], run["filed"]), (0, False))
        self.assertIn("## NOT COMPARED", run["summary"])
        self.assertIn("::warning::The AI was not compared", run["said"])

    def test_a_comparison_that_broke_fails_the_run(self):
        run = self.run_steps("error: could not read shipped.json\n", 1)
        self.assertEqual((run["code"], run["filed"]), (1, False))
        self.assertIn("broke before a verdict", run["summary"])


class Command(unittest.TestCase):
    def test_the_repositorys_own_releases_give_an_opponent(self):
        shipped = json.loads((REPO_ROOT / ai_decline.SHIPPED).read_text(encoding="utf-8"))
        # A clone may be shallow, so the ages are made up: a release an hour, the last one now.
        ages = {release["commit"]: hours for hours, release in enumerate(reversed(shipped))}
        picked = ai_decline.opponent(shipped, lambda commit: -ages[commit] * HOUR, 0)
        self.assertEqual(picked, shipped[-1 - ai_decline.MIN_AGE_HOURS]["version"])

    def test_the_report_command_fails_only_without_a_verdict(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
            path = Path(folder) / "run.log"
            for text, code, answer in ((WORSE, 1, 0), (log("not compared"), 0, 0), ("", 101, 1)):
                path.write_text(text, encoding="utf-8")
                self.assertEqual(ai_decline.main(["report", "--log", str(path), "--exit", str(code), "--out", folder]), answer)


if __name__ == "__main__":
    unittest.main()
