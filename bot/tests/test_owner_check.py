"""The two owners' daily check (.github/ci/owner_check.py, #6036): a guarded workflow whose newest
scheduled run was skipped, though it ran here before, is named on one issue for a person; a copy that
never ran one files nothing; and a person who closed the issue is not told again."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "owner_check.py"
WORKFLOWS = REPO_ROOT / ".github" / "workflows"

_spec = importlib.util.spec_from_file_location("owner_check", SCRIPT)
owner_check = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(owner_check)

SET = {"PIPELINE_OWNER": "true", "RELEASE_LINE_OWNER": "true"}


def run(at: str, conclusion: str) -> dict:
    return {"created_at": at, "conclusion": conclusion, "html_url": f"https://run/{at}"}


def api_of(runs: dict[str, list[dict]]):
    """A fake Actions API over {workflow: its scheduled runs, newest first}."""
    def api(path: str):
        m = re.fullmatch(r"repos/o/r/actions/workflows/([\w.-]+)/runs\?event=schedule&status=(\w+)&per_page=1", path)
        assert m, path
        name, status = m.groups()
        found = [r for r in runs.get(name, []) if status in ("completed", r["conclusion"])]
        return {"workflow_runs": found[:1]}
    return api


def item(name="promote-staging.yml", variables=("PIPELINE_OWNER",), ran="2026-12-08T05:00:00Z"):
    return {"workflow": name, "variables": list(variables), "ran": run(ran, "success"),
            "skipped": run("2026-12-09T05:00:00Z", "skipped")}


class LostTests(unittest.TestCase):
    def lost(self, runs):
        return owner_check.lost(api_of(runs), "o/r", {name: ["PIPELINE_OWNER"] for name in runs})

    def test_a_workflow_whose_newest_scheduled_run_ran_is_not_lost(self):
        self.assertEqual(self.lost({"a.yml": [run("2026-12-09T05:00:00Z", "success"),
                                              run("2026-12-08T05:00:00Z", "skipped")]}), [])
        self.assertEqual(self.lost({"a.yml": [run("2026-12-09T05:00:00Z", "failure")]}), [])

    def test_a_skipped_run_after_one_that_ran_is_lost(self):
        [found] = self.lost({"a.yml": [run("2026-12-09T05:00:00Z", "skipped"), run("2026-12-08T05:00:00Z", "skipped"),
                                       run("2026-12-07T05:00:00Z", "failure"), run("2026-12-06T05:00:00Z", "success")]})
        self.assertEqual(found["workflow"], "a.yml")
        self.assertEqual(found["ran"]["created_at"], "2026-12-07T05:00:00Z", "the newest that did anything")
        self.assertEqual(found["skipped"]["created_at"], "2026-12-09T05:00:00Z")

    def test_a_copy_that_never_ran_one_has_lost_nothing(self):
        # #6036's acceptance: with neither variable set on a fork, a week of schedules files no issue.
        week = [run(f"2026-12-0{day}T05:00:00Z", "skipped") for day in range(9, 2, -1)]
        self.assertEqual(self.lost({"a.yml": week, "b.yml": week, "c.yml": []}), [])


class GuardedTests(unittest.TestCase):
    def test_it_reads_the_scheduled_workflows_and_their_variables_from_the_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "deploy.yml").write_text("on:\n  schedule:\n    - cron: x\njobs:\n  a:\n    if: vars.PIPELINE_OWNER == 'true'\n")
            (d / "push.yml").write_text("on:\n  push:\njobs:\n  a:\n    if: vars.PIPELINE_OWNER == 'true'\n")
            (d / "open.yml").write_text("on:\n  schedule:\n    - cron: x\njobs:\n  a:\n    runs-on: x\n")
            (d / "both.yml").write_text("on:\n  schedule:\n    - cron: x\njobs:\n  a:\n    if: vars.RELEASE_LINE_OWNER == 'true'\n"
                                        "  b:\n    if: vars.PIPELINE_OWNER == 'true' && (x)\n")
            self.assertEqual(owner_check.guarded(d), {"deploy.yml": ["PIPELINE_OWNER"],
                                                      "both.yml": ["PIPELINE_OWNER", "RELEASE_LINE_OWNER"]})

    def test_this_repository_has_scheduled_workflows_under_each_variable(self):
        found = owner_check.guarded(WORKFLOWS)
        self.assertEqual(found["promote-staging.yml"], ["PIPELINE_OWNER"])
        self.assertEqual(found["patches-ship.yml"], ["RELEASE_LINE_OWNER"])
        self.assertNotIn("owner-check.yml", found, "the check itself carries no guard")
        self.assertNotIn("ci.yml", found)


class PostTests(unittest.TestCase):
    def post(self, items, issues=(), comments=(), env=None, dry_run=False):
        self.calls = []

        def gh(*args):
            self.calls.append(args)
            return "https://github.com/o/r/issues/9\n"
        return owner_check.post("o/r", items, env or {}, "https://run", list(issues), lambda number: list(comments),
                                dry_run=dry_run, run=gh)

    def issue(self, state, created_at, body=""):
        return {"number": 7, "title": owner_check.TITLE, "state": state, "created_at": created_at, "body": body}

    def test_a_lost_workflow_opens_one_issue_for_a_person(self):
        out = self.post([item(), item("patches-ship.yml", ["RELEASE_LINE_OWNER"])],
                        env={"PIPELINE_OWNER": "false", "RELEASE_LINE_OWNER": "true"})
        self.assertEqual(out, "opened https://github.com/o/r/issues/9")
        [call] = self.calls
        self.assertEqual(call[:2], ("issue", "create"))
        self.assertEqual([call[i + 1] for i, a in enumerate(call) if a == "--label"], ["human", "priority:high"])
        self.assertNotIn("bot:build", call)
        self.assertNotIn("--assignee", call)  # HUMAN_ALERT_ASSIGNEES lists nobody here
        body = call[call.index("--body") + 1]
        self.assertIn("| `promote-staging.yml` | `PIPELINE_OWNER` reads `false` |", body)
        self.assertIn("| `patches-ship.yml` | `RELEASE_LINE_OWNER` reads `true` |", body)
        self.assertIn("`PIPELINE_OWNER` reads `false` in this repository's Actions variables", body)
        self.assertNotIn("`RELEASE_LINE_OWNER` reads `false`", body)
        self.assertIn("<!-- owner-check: promote-staging.yml patches-ship.yml -->", body)

    def test_its_issue_is_assigned_as_it_opens_to_the_people_the_variable_lists(self):
        # #6078: every issue a workflow opens for a person is assigned when it opens.
        with mock.patch.dict(os.environ, {"ASSIGNEES": "ann,bo"}):
            self.post([item()], env={"PIPELINE_OWNER": "false", "RELEASE_LINE_OWNER": "true"})
        [call] = self.calls
        self.assertEqual(call[call.index("--assignee") + 1], "ann,bo")

    def test_with_both_variables_true_it_says_the_runs_were_missed(self):
        self.post([item()], env=SET)
        body = self.calls[0][self.calls[0].index("--body") + 1]
        self.assertIn("Each variable above reads `true` now", body)

    def test_an_unset_variable_is_named_as_what_stopped_the_runs(self):
        # A guard runs only on `true` (#8241), so one deleted by mistake skips its jobs as `false` does.
        self.post([item(), item("patches-ship.yml", ["RELEASE_LINE_OWNER"])], env={"RELEASE_LINE_OWNER": "false"})
        body = self.calls[0][self.calls[0].index("--body") + 1]
        self.assertIn("`PIPELINE_OWNER` is not set and `RELEASE_LINE_OWNER` reads `false` in this repository's", body)
        self.assertIn("set it to `true` by hand", body)
        self.assertNotIn("turned off and back on", body)

    def test_an_open_issue_that_names_it_gets_nothing_more(self):
        open_issue = self.issue("open", "2026-12-09T09:00:00Z", owner_check.MARKER % "promote-staging.yml")
        out = self.post([item()], [open_issue])
        self.assertIn("#7 is open", out)
        self.assertEqual(self.calls, [])

    def test_an_open_issue_gets_one_comment_for_a_workflow_it_does_not_name(self):
        open_issue = self.issue("open", "2026-12-09T09:00:00Z", owner_check.MARKER % "promote-staging.yml")
        items = [item(), item("db-size.yml"), item("cf-spend.yml")]
        out = self.post(items, [open_issue], comments=[owner_check.MARKER % "db-size.yml"])
        self.assertEqual(out, "commented on #7: cf-spend.yml")
        [call] = self.calls
        self.assertEqual(call[:3], ("issue", "comment", "7"))

    def test_a_person_who_closed_the_issue_is_not_told_again(self):
        closed = self.issue("closed", "2026-12-08T09:00:00Z")
        out = self.post([item(ran="2026-12-08T05:00:00Z")], [closed])
        self.assertIn("nothing is filed", out)
        self.assertEqual(self.calls, [])

    def test_a_workflow_that_ran_again_after_the_closed_issue_is_filed_anew(self):
        closed = self.issue("closed", "2026-12-01T09:00:00Z")
        out = self.post([item(ran="2026-12-08T05:00:00Z")], [closed])
        self.assertTrue(out.startswith("opened "), out)

    def test_another_issue_with_a_like_title_is_not_this_checks(self):
        other = dict(self.issue("open", "2026-12-09T09:00:00Z"), title=owner_check.TITLE + " again")
        self.assertTrue(self.post([item()], [other]).startswith("opened "))

    def test_a_dry_run_and_an_empty_list_file_nothing(self):
        self.assertIn("(dry run) would open", self.post([item()], dry_run=True))
        self.assertEqual(self.calls, [])
        self.assertEqual(self.post([]), "nothing to file")
        self.assertEqual(self.calls, [])


def gh_of(runs: dict[str, list[dict]], issues: list[dict] = (), pages: list[list[str]] = ()):
    """gh as main() calls it: the Actions API over `runs`, the search over `issues`, an issue's
    comments in `pages`, and the calls that write, which it keeps in `.wrote`. It refuses what gh
    refuses: a `--jq` beside `--slurp`."""
    wrote = []

    def gh(*args: str) -> str:
        if "--slurp" in args and "--jq" in args:
            raise AssertionError("the `--slurp` option is not supported with `--jq` or `--template`")
        if args[0] == "issue":
            wrote.append(args)
            return "https://github.com/o/r/issues/9\n"
        path = next(a for a in args[1:] if a.startswith(("repos/", "search/")))
        if path == "search/issues":
            return json.dumps({"items": list(issues)})
        if "/comments" in path:
            assert "--paginate" in args and "--slurp" in args, args
            return json.dumps([[{"body": body} for body in page] for page in pages])
        return json.dumps(api_of(runs)(path))

    gh.wrote = wrote
    return gh


class MainTests(unittest.TestCase):
    """The whole command against a gh that refuses what the real one refuses."""

    RUNS = {"deploy.yml": [run("2026-12-09T05:00:00Z", "skipped"), run("2026-12-08T05:00:00Z", "success")]}

    def main(self, gh, *flags: str) -> str:
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "deploy.yml").write_text(
                "on:\n  schedule:\n    - cron: x\njobs:\n  a:\n    if: vars.PIPELINE_OWNER == 'true'\n")
            out = io.StringIO()
            env = {"PIPELINE_OWNER": "", "RELEASE_LINE_OWNER": "true", "RUN_URL": "https://run/1"}
            with contextlib.redirect_stdout(out), mock.patch.dict(os.environ, env):
                self.assertEqual(owner_check.main(["--repo", "o/r", "--workflows", tmp, *flags], gh), 0)
            return out.getvalue()

    def opened(self, number: int, body: str = "") -> dict:
        return {"number": number, "title": owner_check.TITLE, "state": "open",
                "created_at": "2026-12-09T08:43:00Z", "body": body}

    def test_it_opens_the_issue_from_what_gh_answers(self):
        gh = gh_of(self.RUNS)
        out = self.main(gh, "--post")
        self.assertIn("1 of 1 guarded scheduled workflows were skipped", out)
        self.assertIn("opened https://github.com/o/r/issues/9", out)
        (args,) = gh.wrote
        self.assertEqual(args[:2], ("issue", "create"))
        self.assertIn("`PIPELINE_OWNER` is not set", args[args.index("--body") + 1])

    def test_without_post_it_writes_nothing(self):
        gh = gh_of(self.RUNS)
        self.assertIn("(dry run) would open", self.main(gh))
        self.assertEqual(gh.wrote, [])

    def test_it_reads_every_page_of_an_open_issues_comments(self):
        # The second page's comment names the workflow, so nothing more is filed.
        named = owner_check.MARKER % "deploy.yml"
        gh = gh_of(self.RUNS, [self.opened(7, owner_check.MARKER % "other.yml")], [["a note"], [named]])
        self.assertIn("#7 is open and names every one", self.main(gh, "--post"))
        self.assertEqual(gh.wrote, [])

    def test_it_comments_on_the_open_issue_for_a_workflow_no_page_names(self):
        gh = gh_of(self.RUNS, [self.opened(7, owner_check.MARKER % "other.yml")], [["a note"], ["another"]])
        self.assertIn("commented on #7: deploy.yml", self.main(gh, "--post"))
        (args,) = gh.wrote
        self.assertEqual(args[:3], ("issue", "comment", "7"))

    def test_nothing_skipped_asks_gh_for_no_issue(self):
        gh = gh_of({"deploy.yml": [run("2026-12-09T05:00:00Z", "success")]})
        self.assertIn("No guarded workflow's scheduled run was skipped (1 checked).", self.main(gh, "--post"))
        self.assertEqual(gh.wrote, [])


class ReportAndWorkflowTests(unittest.TestCase):
    def test_the_summary_counts_what_it_checked(self):
        self.assertEqual(owner_check.report([], 27, SET), "No guarded workflow's scheduled run was skipped (27 checked).")
        self.assertIn("1 of 27 guarded scheduled workflows were skipped", owner_check.report([item()], 27, SET))

    def test_the_workflow_runs_it_daily_with_no_guard_and_posts_only_on_schedule(self):
        text = (WORKFLOWS / "owner-check.yml").read_text(encoding="utf-8")
        self.assertRegex(text, r'(?m)^  schedule:\n    - cron: "\d+ \d+ \* \* \*"$')
        self.assertNotRegex(text, r"(?m)^    if:")
        self.assertIn("POST: ${{ github.event_name == 'schedule' || inputs.post }}", text)
        self.assertIn("python3 .github/ci/owner_check.py --repo", text)
        for variable in owner_check.VARIABLES:
            self.assertIn(f"{variable}: ${{{{ vars.{variable} }}}}", text)


if __name__ == "__main__":
    unittest.main()
