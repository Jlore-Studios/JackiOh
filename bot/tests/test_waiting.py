"""#6078: the open issues a workflow opened that wait on a person are listed by age each day, an
unassigned one is assigned, and one that passes two days, and again five, says so once.

Two "could not open" alerts sat 7.3 and 4.8 days assigned to nobody (#3872, #5711), and a dead
token's issue five days with both people named (#5667): nothing listed what waited.
"""

import datetime
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import waiting  # noqa: E402

NOW = datetime.datetime(2026, 12, 9, 9, 37, tzinfo=datetime.timezone.utc)
STEP = "the issues that wait on a person, oldest first"


def issue(number, days, labels=("human",), bot=True, assignees=(), said=(), now=NOW):
    opened = now - datetime.timedelta(days=days, minutes=5)
    return {
        "number": number, "title": f"alert {number}", "url": f"https://example.invalid/issues/{number}",
        "createdAt": opened.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "author": {"login": "app/github-actions" if bot else "someone", "is_bot": bot},
        "labels": [{"name": name} for name in labels],
        "assignees": [{"login": login} for login in assignees],
        "comments": [{"body": waiting.MARK.format(days=days)} for days in said],
    }


class Waiting(unittest.TestCase):
    def test_the_two_numbers_are_named(self):
        self.assertEqual(waiting.NUDGE_DAYS, (2, 5))
        self.assertEqual(waiting.LABELS, ("human", "human required"))

    def test_it_lists_what_a_workflow_opened_for_a_person_oldest_first(self):
        issues = [
            issue(11, 1), issue(12, 7, assignees=["ann"]), issue(13, 3, labels=("human required", "bot:build")),
            issue(14, 9, bot=False),             # a person's own issue
            issue(15, 9, labels=("bot:build",)),  # a bot's work, which waits on no person
        ]
        made = waiting.plan(issues, NOW, ["ann", "bo"])
        self.assertEqual([(row["number"], row["days"]) for row in made["waiting"]], [(12, 7), (13, 3), (11, 1)])
        text = waiting.render(made["waiting"])
        self.assertIn("### 3 issue(s) a workflow opened wait on a person, oldest first", text)
        self.assertLess(text.index("#12]"), text.index("#13]"))
        self.assertLess(text.index("#13]"), text.index("#11]"))
        self.assertIn("| 7 | [#12](https://example.invalid/issues/12) alert 12 | @ann |", text)
        self.assertEqual(waiting.render([]), "### No issue a workflow opened waits on a person\n")

    def test_an_issue_nobody_is_assigned_to_gets_the_people(self):
        made = waiting.plan([issue(11, 1), issue(12, 1, assignees=["cy"])], NOW, ["ann", "bo"])
        self.assertEqual(made["assign"], [{"number": 11, "login": "ann"}, {"number": 11, "login": "bo"}])
        self.assertEqual(made["waiting"][0]["assignees"], ["ann", "bo"])
        self.assertEqual(made["waiting"][1]["assignees"], ["cy"])
        # With nobody listed it stays as it is, and the list says so.
        made = waiting.plan([issue(11, 1)], NOW, [])
        self.assertEqual(made["assign"], [])
        self.assertIn("**nobody**", waiting.render(made["waiting"]))

    def comments(self, days, said=()):
        return waiting.plan([issue(11, days, assignees=["ann", "bo"], said=said)], NOW, ["zed"])["comments"]

    def test_one_comment_at_two_days_and_one_at_five_naming_its_assignees(self):
        self.assertEqual(self.comments(1), [])
        [first] = self.comments(2)
        self.assertEqual(first["number"], 11)
        self.assertTrue(first["body"].startswith("@ann @bo this has waited on a person for 2 days, since 2026-12-07."))
        self.assertIn("<!-- waiting: 2 -->", first["body"])
        self.assertNotIn("@zed", first["body"])
        # Said once: the days between add nothing.
        self.assertEqual(self.comments(3, said=[2]), [])
        self.assertEqual(self.comments(4, said=[2]), [])
        [second] = self.comments(5, said=[2])
        self.assertIn("for 5 days", second["body"])
        self.assertIn("<!-- waiting: 5 -->", second["body"])
        self.assertEqual(self.comments(6, said=[2, 5]), [])
        self.assertEqual(self.comments(30, said=[2, 5]), [])

    def test_an_issue_first_seen_past_both_gets_the_later_comment_alone(self):
        [only] = self.comments(8)
        self.assertIn("<!-- waiting: 5 -->", only["body"])
        self.assertNotIn("<!-- waiting: 2 -->", only["body"])
        self.assertEqual(self.comments(8, said=[5]), [])

    def test_an_unassigned_issue_names_the_people_it_is_given(self):
        [said] = waiting.plan([issue(11, 2)], NOW, ["ann"])["comments"]
        self.assertTrue(said["body"].startswith("@ann this has waited"))
        [said] = waiting.plan([issue(11, 2)], NOW, [])["comments"]
        self.assertTrue(said["body"].startswith("Nobody is assigned, and `HUMAN_ALERT_ASSIGNEES` lists nobody:"))


FAKE_GH = """#!/bin/sh
case "$1 $2" in
  "issue list") case "$*" in *"human required"*) cat "$FAKE/required.json" ;; *) cat "$FAKE/human.json" ;; esac ;;
  "issue edit") echo "edit $3 $6 $7" >> "$FAKE/calls" ;;
  "issue comment") echo "comment $3" >> "$FAKE/calls"; printf '%s\\n' "$7" >> "$FAKE/bodies" ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
"""


class Wiring(unittest.TestCase):
    workflow = (ROOT / ".github/workflows/spec-fold.yml").read_text(encoding="utf-8")

    def step(self):
        lines = self.workflow.split("\n")
        start = lines.index(f"      - name: {STEP}")
        end = next(i for i in range(start + 1, len(lines)) if lines[i].startswith("      - "))
        return lines[start:end]

    def test_the_daily_job_runs_it_whatever_the_fold_did(self):
        step = "\n".join(self.step())
        self.assertIn("        if: ${{ !cancelled() }}\n", step)
        self.assertIn("          ASSIGNEES: ${{ vars.HUMAN_ALERT_ASSIGNEES }}\n", step)
        self.assertIn("python3 scripts/waiting.py --issues", step)
        for label in waiting.LABELS:
            self.assertIn(f'--label "{label}" ', step)
        self.assertIn("  schedule:\n", self.workflow)
        self.assertIn("          name: waiting-on-a-person\n", self.workflow)

    def test_a_change_to_what_these_tests_read_runs_the_bot_selftest(self):
        scope = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.assertIn("scripts/failures.py | scripts/findings.py | scripts/waiting.py) bot=true ;;", scope)
        # The scripts that open an issue for a person, which bot/go/tests/human_alert_test.go reads.
        self.assertIn("bot/* | .harness/* | .squishy/* | .github/* | .claude/* | scripts/*.sh) bot=true ;;", scope)
        self.assertIn("training/*.sh | training/*.md | docs/issues-and-patches.md | docs/repository-secrets.md) bot=true ;;", scope)

    def test_the_step_lists_assigns_and_comments(self):
        lines = self.step()
        script = "\n".join(lines[lines.index("        run: |") + 1:])
        now = datetime.datetime.now(datetime.timezone.utc)
        with tempfile.TemporaryDirectory() as tmp:
            fake = pathlib.Path(tmp)
            (fake / "gh").write_text(FAKE_GH)
            (fake / "gh").chmod(0o755)
            (fake / "human.json").write_text(json.dumps([issue(11, 3, now=now), issue(12, 0, assignees=["cy"], now=now)]))
            # An issue with both labels comes back from both calls, and is listed once.
            (fake / "required.json").write_text(json.dumps([
                issue(13, 6, labels=("human required",), assignees=["cy"], said=[2], now=now),
                issue(11, 3, labels=("human", "human required"), now=now),
            ]))
            env = {
                "PATH": f"{fake}{os.pathsep}{os.environ['PATH']}", "FAKE": tmp, "RUNNER_TEMP": tmp, "REPO": "o/r",
                "ASSIGNEES": "ann,bo", "GITHUB_STEP_SUMMARY": str(fake / "summary"),
            }
            r = subprocess.run(["bash", "-e", "-c", script], env=env, cwd=ROOT, capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr)
            summary = (fake / "summary").read_text()
            self.assertIn("### 3 issue(s) a workflow opened wait on a person, oldest first", summary)
            self.assertEqual((fake / "calls").read_text().splitlines(), [
                "edit 11 --add-assignee ann", "edit 11 --add-assignee bo", "comment 13", "comment 11",
            ])
            bodies = (fake / "bodies").read_text()
            self.assertIn("@cy this has waited on a person for 6 days", bodies)
            self.assertIn("@ann @bo this has waited on a person for 3 days", bodies)
            kept = json.loads((fake / "waiting" / "waiting.json").read_text())
            self.assertEqual([row["number"] for row in kept["waiting"]], [13, 11, 12])


if __name__ == "__main__":
    unittest.main()
