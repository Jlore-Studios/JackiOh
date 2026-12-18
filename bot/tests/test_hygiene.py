"""The weekly hygiene run's branch rule (.github/hygiene/branches.py, #839, #888, #6056): what the run
deletes by itself, what it offers a person to tick, what it never touches, and how a `/delete-branches`
comment deletes only the ticked branches a fresh survey still lets go."""

from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location(
    "hygiene_branches", REPO_ROOT / ".github" / "hygiene" / "branches.py")
branches = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(branches)

NOW = datetime(2026, 10, 19, 6, 41, tzinfo=timezone.utc)
OLD = (NOW - timedelta(days=30)).isoformat()
NEW = (NOW - timedelta(days=3)).isoformat()


def branch(name, *, date=OLD, prs=(), named_state="", head="a" * 40, **rest):
    """A surveyed branch at tip `"a" * 40`; its pull requests' head is `head`, its tip unless a test
    pushed to it after they closed."""
    out = {"name": name, "sha": "a" * 40, "date": date, "headline": "x",
           "prs": [{"number": n, "state": s, "title": "t", "headRefOid": head} for n, s in prs], **rest}
    if named_state != "":
        out["named_state"] = named_state
    return out


def bucket(b, ahead=None):
    return branches.classify(b, default="main", protected={"release"}, now=NOW,
                             ahead=lambda _name: ahead)[0]


class RuleTests(unittest.TestCase):
    def test_infrastructure_is_never_swept(self):
        for name in ("main", "release", "_production", "_staging", "_bot-state", "_bot-usage",
                     "_squishy-journal"):
            self.assertEqual(bucket(branch(name, prs=[(1, "MERGED")]), ahead=0), "keep", name)

    def test_the_brag_branch_is_kept_though_no_pull_request_ever_had_it(self):
        self.assertEqual(bucket(branch("_brag"), ahead=6), "keep")

    def test_anything_live_or_recent_stays(self):
        self.assertEqual(bucket(branch("claude/x", prs=[(1, "OPEN"), (2, "CLOSED")])), "keep")
        self.assertEqual(bucket(branch("bot/issue-5", prs=[(9, "MERGED")], named_state="open")), "keep")
        self.assertEqual(bucket(branch("bot/wip/9", named_state=None), ahead=0), "keep")
        self.assertEqual(bucket(branch("claude/x", date=NEW, prs=[(1, "MERGED")])), "keep")

    def test_a_stale_branch_goes_only_when_nothing_is_lost(self):
        self.assertEqual(bucket(branch("bot/issue-5", prs=[(9, "CLOSED")], named_state="closed")),
                         "candidate")
        self.assertEqual(bucket(branch("claude/x"), ahead=0), "candidate")
        self.assertEqual(bucket(branch("claude/x"), ahead=3), "list")
        self.assertEqual(bucket(branch("claude/x"), ahead=None), "list")

    def test_a_branch_pushed_to_after_its_pull_request_closed_keeps_its_tick(self):
        # #6056: claude/issue-4595-assault-ai took a commit two minutes after #4872 merged. The pull
        # request page restores #4872's head, not that commit, so the pull request alone is no restore.
        moved = branch("claude/x", prs=[(9, "MERGED"), (8, "CLOSED")], head="b" * 40)
        self.assertEqual(bucket(moved, ahead=1), "list")
        self.assertEqual(bucket(moved, ahead=None), "list", "unknown is not zero")
        self.assertEqual(bucket(moved, ahead=0), "candidate", "main holds it all")
        self.assertEqual(bucket(dict(moved, prs=[dict(pr) for pr in moved["prs"]] +
                                     [{"number": 7, "state": "CLOSED", "title": "t", "headRefOid": "a" * 40}]),
                                ahead=1), "candidate", "a later pull request holds the tip")
        unread = branch("claude/x", prs=[(9, "MERGED")])
        del unread["prs"][0]["headRefOid"]
        self.assertEqual(bucket(unread, ahead=1), "list", "a pull request with no head read is no restore")
        self.assertIn("headRefOid", branches.QUERY)
        data = {"at": NOW.isoformat(), "branches": [dict(moved, bucket="list", why="pushed after")]}
        self.assertIn("- [ ] `claude/x` · 2026-09-19 `aaaaaaa` x · #9 (merged), #8 (closed), closed before its"
                      " last push", branches.report(data))

    def test_bot_names(self):
        self.assertEqual(branches.named("bot/issue-12"), 12)
        self.assertEqual(branches.named("squishy/wip/40"), 40)
        self.assertEqual(branches.named("bot/old/issue-7-20261001-0102"), 7)
        self.assertEqual(branches.named("squishy/oneshot-3/engine"), 3)
        self.assertIsNone(branches.named("claude/issue-12"))


class PruneTests(unittest.TestCase):
    """`prune` (#6056): the run deletes by itself only what the rule calls a candidate."""

    def data(self):
        return {"at": NOW.isoformat(), "branches": [
            dict(branch("bot/issue-5", prs=[(9, "MERGED")]), bucket="candidate", why="restorable"),
            dict(branch("claude/merged"), bucket="candidate", why="main holds every commit"),
            dict(branch("claude/lost"), bucket="list", why="unique commits"),
            dict(branch("_staging"), bucket="keep", why="infrastructure"),
            dict(branch("claude/live", prs=[(3, "OPEN")]), bucket="keep", why="an open pull request")]}

    def prune(self, data, *, dry_run=False, moved=(), refused=()):
        self.calls = []

        def gh(*args):
            self.calls.append(args)
            name = args[-1].split("/heads/", 1)[-1] if "-X" in args else args[1].split("/heads/", 1)[-1]
            if "-X" in args and name in refused:
                raise subprocess.CalledProcessError(1, "gh", stderr="HTTP 422: Reference is protected")
            return ("b" * 40 if name in moved else "a" * 40) + "\n"
        return branches.prune("o/r", data, dry_run=dry_run, run=gh)

    def deleted(self):
        return [call[-1].split("/heads/", 1)[1] for call in self.calls if "-X" in call]

    def test_r6056_only_a_candidate_is_deleted_without_a_tick(self):
        data = self.data()
        out = self.prune(data)
        self.assertEqual(self.deleted(), ["bot/issue-5", "claude/merged"])
        self.assertIn("Deleted 2 of the 2 branches", out)
        self.assertIn(f"| `bot/issue-5` | `git push origin {'a' * 40}:refs/heads/bot/issue-5` |", out)
        self.assertEqual({b["name"]: b["bucket"] for b in data["branches"]},
                         {"bot/issue-5": "deleted", "claude/merged": "deleted", "claude/lost": "list",
                          "_staging": "keep", "claude/live": "keep"})

    def test_r6056_a_stale_branch_with_no_pull_request_and_commits_main_lacks_keeps_its_tick(self):
        # It cannot come back once deleted, so it is never a candidate, whatever its age.
        ancient = branch("claude/lost", date=(NOW - timedelta(days=4000)).isoformat())
        self.assertEqual(bucket(ancient, ahead=1), "list")
        self.assertEqual(bucket(ancient, ahead=None), "list", "unknown is not zero")
        data = {"at": NOW.isoformat(), "branches": [dict(ancient, bucket="list", why="unique commits")]}
        self.prune(data)
        self.assertEqual(self.calls, [])
        self.assertIn("- [ ] `claude/lost` · ", branches.report(data))

    def test_r6056_a_bot_old_branch_is_a_candidate_only_when_its_issue_is_closed(self):
        # `rebuild` keeps bot/old/issue-<n>-<date> on purpose (bot/README.md), until issue n closes.
        kept = branch("bot/old/issue-7-20261001-0102", prs=[(9, "CLOSED")], named_state="open")
        self.assertEqual(bucket(kept, ahead=0), "keep")
        self.assertEqual(bucket(dict(kept, named_state=None), ahead=0), "keep", "unread is not closed")
        self.assertEqual(bucket(dict(kept, named_state="closed"), ahead=0), "candidate")
        self.assertEqual(bucket(branch("bot/old/issue-7-20261001-0102", named_state="closed"), ahead=2), "list")

    def test_r6056_a_dry_run_deletes_nothing(self):
        data = self.data()
        out = self.prune(data, dry_run=True)
        self.assertEqual(self.calls, [])
        self.assertIn("none was deleted", out)
        self.assertEqual([b["bucket"] for b in data["branches"]].count("deleted"), 0)

    def test_infrastructure_and_protected_branches_are_never_candidates(self):
        for name in sorted(branches.KEEP) + ["release", "main"]:
            self.assertEqual(bucket(branch(name, prs=[(9, "MERGED")]), ahead=0), "keep", name)

    def test_a_branch_that_moved_since_the_survey_or_that_the_api_refuses_stays(self):
        data = self.data()
        self.prune(data, moved=("bot/issue-5",), refused=("claude/merged",))
        self.assertEqual(self.deleted(), ["claude/merged"], "the moved one is never asked for")
        found = {b["name"]: b for b in data["branches"]}
        self.assertEqual(found["bot/issue-5"]["bucket"], "candidate")
        self.assertEqual(found["bot/issue-5"]["kept_because"], "it moved since the survey")
        self.assertEqual(found["claude/merged"]["bucket"], "candidate")
        self.assertIn("protected", found["claude/merged"]["kept_because"])
        self.assertIn("- [ ] `bot/issue-5` · ", branches.report(data))

    def test_one_run_deletes_no_more_than_its_limit(self):
        data = {"at": NOW.isoformat(), "branches": [
            dict(branch(f"claude/b{i}"), bucket="candidate", why="x") for i in range(branches.PRUNE_LIMIT + 2)]}
        self.prune(data)
        self.assertEqual(len(self.deleted()), branches.PRUNE_LIMIT)
        self.assertEqual(sum(1 for b in data["branches"] if b["bucket"] == "candidate"), 2)

    def test_the_weekly_run_prunes_before_it_reports_and_honours_the_dry_run(self):
        workflow = (REPO_ROOT / ".github" / "workflows" / "hygiene.yml").read_text(encoding="utf-8")
        survey, prune, report = (workflow.index(f"branches.py {command}") for command in
                                 ("survey > survey.json", "prune survey.json", "report survey.json > report.md"))
        self.assertLess(survey, prune)
        self.assertLess(prune, report)
        step = workflow[workflow.rindex("      - name:", 0, prune):report]
        self.assertIn("DRY_RUN: ${{ inputs.dry_run || false }}", step)
        self.assertIn("      contents: write\n", workflow)


class SurveyTests(unittest.TestCase):
    def test_a_branch_carries_the_workflow_files_at_its_tip(self):
        # #6056: a workflow registered with no file on main may have its file on a branch.
        commit = {"oid": "a", "file": {"object": {"entries": [{"name": "tmp-probe.yml"}, {"name": "ci.yml"}]}}}
        self.assertEqual(branches.workflow_files(commit), ["ci.yml", "tmp-probe.yml"])
        self.assertEqual(branches.workflow_files({"oid": "a", "file": None}), [])
        self.assertEqual(branches.workflow_files({}), [])
        self.assertIn(f'file(path: "{branches.WORKFLOWS_DIR}")', branches.QUERY)

    @staticmethod
    def page(names, more):
        return json.dumps({"data": {"repository": {"refs": {
            "pageInfo": {"hasNextPage": more, "endCursor": names[-1] if names else None},
            "nodes": [{"name": n} for n in names]}}}})

    def fake_gh(self, total, *, refused_above):
        """GitHub's GraphQL over `total` branches, refusing a page larger than `refused_above`, as the
        weekly run's query with each branch's workflow tree was on 2026-12-16 (#6035)."""
        self.asked = []
        names = [f"b{i:03}" for i in range(total)]

        def gh(*args):
            fields = dict(arg.split("=", 1) for arg in args if arg.startswith(("first=", "endCursor=")))
            size = int(fields["first"])
            self.asked.append(size)
            if size > refused_above:
                raise subprocess.CalledProcessError(1, "gh", output="", stderr="gh: Something went wrong while"
                                                    " executing your query. This may be the result of a timeout")
            start = names.index(fields["endCursor"]) + 1 if "endCursor" in fields else 0
            return self.page(names[start:start + size], start + size < total)
        return gh

    def test_a_refused_page_is_asked_again_smaller_and_every_branch_is_surveyed(self):
        gh = self.fake_gh(30, refused_above=10)
        with mock.patch("sys.stderr"):
            nodes = branches.ref_nodes("o", "r", run=gh)
        self.assertEqual([n["name"] for n in nodes], [f"b{i:03}" for i in range(30)])
        self.assertEqual(self.asked[:3], [branches.PAGE_SIZE, branches.PAGE_SIZE // 2, branches.PAGE_SIZE // 4])
        self.assertTrue(all(size == branches.PAGE_SIZE // 4 for size in self.asked[2:]),
                        "the smaller page is kept for the pages after it")
        self.assertIn('first: $first', branches.QUERY)
        self.assertLess(branches.PAGE_SIZE, 100, "a hundred a page is what failed")

    def test_a_refusal_at_the_smallest_page_stops_the_run_naming_what_gh_said(self):
        gh = self.fake_gh(30, refused_above=0)
        with mock.patch("sys.stderr"), self.assertRaises(RuntimeError) as raised:
            branches.ref_nodes("o", "r", run=gh)
        self.assertEqual(self.asked[-1], branches.PAGE_MIN)
        self.assertIn("result of a timeout", str(raised.exception))
        self.assertIn(f"refused at {branches.PAGE_MIN} branches a page", str(raised.exception))


    def test_a_tip_with_no_workflow_directory_is_surveyed_and_holds_no_workflow_file(self):
        # #6035: GitHub answers such a tip's `file` with null and a NOT_FOUND error, and gh exits 1 with
        # the whole answer on stdout (runs 49767416394 and 50263020881). Any other error still refuses.
        def answer(errors):
            return json.dumps({"data": {"repository": {"refs": {
                "pageInfo": {"hasNextPage": False, "endCursor": "b1"},
                "nodes": [{"name": "b0", "target": {"oid": "a", "file": {"object": {"entries": [{"name": "ci.yml"}]}}}},
                          {"name": "b1", "target": {"oid": "b", "file": None}}]}}}, "errors": errors})
        missing = {"type": "NOT_FOUND", "path": ["repository", "refs", "nodes", 1, "target", "file"],
                   "message": "Could not resolve file for path '.github/workflows'."}
        other = {"type": "FORBIDDEN", "path": ["repository", "refs", "nodes", 1, "associatedPullRequests"],
                 "message": "Resource not accessible by integration"}

        def failing(errors):
            def gh(*args):
                self.asked.append(args)
                raise subprocess.CalledProcessError(1, "gh", output=answer(errors),
                                                    stderr="gh: Could not resolve file for path '.github/workflows'.")
            return gh

        self.asked = []
        nodes = branches.ref_nodes("o", "r", run=failing([missing]))
        self.assertEqual(len(self.asked), 1, "the page is taken as it came, not asked again smaller")
        self.assertEqual([branches.workflow_files(n["target"]) for n in nodes], [["ci.yml"], []])
        for errors in ([missing, other], [other]):
            self.asked = []
            with mock.patch("sys.stderr"), self.assertRaises(RuntimeError):
                branches.ref_nodes("o", "r", run=failing(errors))
            self.assertEqual(self.asked[-1][-1], f"first={branches.PAGE_MIN}")
        self.assertIsNone(branches.missing_trees_only("gh: not JSON"))
        self.assertIsNone(branches.missing_trees_only(None))


class ReportTests(unittest.TestCase):
    def survey(self, *found):
        return {"at": NOW.isoformat(), "branches": list(found)}

    def test_the_summary_counts_every_branch_that_remains_and_why(self):
        # #6056's acceptance: each branch left is kept for a reason, or listed for a person to decide.
        text = branches.report(self.survey(
            dict(branch("bot/issue-5", prs=[(9, "MERGED")]), bucket="deleted", why="restorable"),
            dict(branch("claude/lost"), bucket="list", why="unique commits"),
            dict(branch("main"), bucket="keep", why="infrastructure"),
            dict(branch("_staging"), bucket="keep", why="infrastructure"),
            dict(branch("claude/live"), bucket="keep", why="an open pull request")))
        self.assertIn("5 branches surveyed on 2026-10-19: 2 kept for infrastructure; 1 kept for an open pull "
                      "request; 1 deleted by this run; 0 safe to delete and still here; 1 for a person to decide.",
                      text)
        self.assertIn(f"| `bot/issue-5` | 2026-09-19 `aaaaaaa` x | #9 (merged) | `git push origin {'a' * 40}:"
                      "refs/heads/bot/issue-5` |", text)
        self.assertNotIn("- [ ] `bot/issue-5`", text, "a deleted branch offers no box")

    def test_each_stale_branch_is_a_box_to_tick(self):
        text = branches.report(self.survey(
            dict(branch("bot/issue-5", prs=[(9, "MERGED")]), bucket="candidate", why="restorable"),
            dict(branch("claude/lost"), bucket="list", why="unique commits"),
            dict(branch("main"), bucket="keep", why="infrastructure")))
        self.assertIn("- [ ] `bot/issue-5` · ", text)
        self.assertIn("- [ ] `claude/lost` · ", text)
        self.assertNotIn("`main`", text)
        self.assertIn("comment `/delete-branches`", text)
        self.assertEqual(branches.TICKED.findall(text), [])

    def test_no_stale_branch_offers_no_box(self):
        text = branches.report(self.survey(dict(branch("main"), bucket="keep", why="infrastructure")))
        self.assertNotIn("- [ ]", text)


class DeleteTests(unittest.TestCase):
    BODY = ("intro\n- [x] `bot/issue-5` · 2026-09-01 `aaaaaaa` x · #9 (merged)\n"
            "- [ ] `claude/same` · 2026-09-01 `aaaaaaa` x\n"
            "  - [X] `claude/lost` · 2026-09-01 `aaaaaaa` x\n"
            "- [x] ~~`bot/issue-3`~~ deleted · gone\n- [x] `claude/now-open` · x\n- [x] `gone/branch` · x\n")

    def test_only_ticked_and_not_yet_deleted_boxes_count(self):
        self.assertEqual(branches.TICKED.findall(self.BODY),
                         ["bot/issue-5", "claude/lost", "claude/now-open", "gone/branch"])

    def test_a_fresh_survey_decides_what_goes(self):
        data = {"branches": [dict(branch("bot/issue-5"), bucket="candidate", why="restorable"),
                             dict(branch("claude/lost"), bucket="list", why="unique commits"),
                             dict(branch("claude/now-open"), bucket="keep", why="an open pull request")]}
        go, skipped = branches.to_delete(branches.TICKED.findall(self.BODY), data)
        self.assertEqual([b["name"] for b in go], ["bot/issue-5", "claude/lost"])
        self.assertEqual(skipped, [("claude/now-open", "the rule keeps it now: an open pull request"),
                                   ("gone/branch", "it is already gone")])

    def test_a_deleted_branch_is_struck_and_not_ticked_again(self):
        body = branches.strike(self.BODY, ["bot/issue-5", "claude/lost"])
        self.assertIn("- [x] ~~`bot/issue-5`~~ deleted · 2026-09-01", body)
        self.assertIn("  - [X] ~~`claude/lost`~~ deleted · ", body)
        self.assertIn("- [ ] `claude/same` · ", body)
        self.assertEqual(branches.TICKED.findall(body), ["claude/now-open", "gone/branch"])


class IssueTests(unittest.TestCase):
    """`open_issue`: one issue of a kind open at a time, titled for its kind and dated."""

    def open(self, kind, still_open):
        with mock.patch.object(branches, "gh_json", return_value=still_open):
            return branches.open_issue("o/r", kind, "run <!-- run -->", "", "", "https://run", "2026-10-28",
                                       dry_run=True)

    def test_the_code_audit_opens_under_its_own_title_with_the_run_linked(self):
        out = self.open("code", [])
        self.assertIn("would open 'Patch: audit the codebase for dead code, duplicates and zombie routes, "
                      "2026-10-28'", out)
        self.assertIn("run https://run", out)
        self.assertIn("bot:build", out)
        self.assertNotIn("squishy:", out)

    def test_the_dead_files_go_to_the_night_bot_and_the_instructions_to_squishy(self):
        # #3676: Squishy takes only what a person hands it, but for the agent instructions.
        out = self.open("files", [])
        self.assertIn("bot:build", out)
        self.assertNotIn("squishy:", out)
        out = self.open("instructions", [])
        self.assertIn("squishy:build", out)
        self.assertNotIn("bot:build", out)

    def test_the_skills_go_to_a_person_and_no_bot_plans_them(self):
        # #6044: the skills issue is labelled human from the start, so no bot plans it.
        out = self.open("skills", [])
        self.assertIn("would open 'Architecture: weekly hygiene, skills, 2026-10-28'", out)
        self.assertIn("human", out)
        self.assertNotIn("bot:build", out)
        self.assertNotIn("squishy:", out)

    def test_the_skills_issue_alone_is_assigned_as_it_opens(self):
        # #6078: the skills issue waits on a person, so it is assigned to the people
        # HUMAN_ALERT_ASSIGNEES lists as it opens; the bots' issues are not.
        for kind, assigned in (("skills", True), ("files", False), ("instructions", False), ("code", False)):
            calls = []
            with mock.patch.object(branches, "gh_json", return_value=[]), \
                    mock.patch.object(branches, "gh", lambda *args: calls.append(args) or "https://x/1\n"), \
                    mock.patch.dict(os.environ, {"ASSIGNEES": "ann,bo"}):
                branches.open_issue("o/r", kind, "run <!-- run -->", "", "", "https://run", "2026-10-28", dry_run=False)
            [call] = calls
            self.assertEqual("--assignee" in call, assigned, kind)
            if assigned:
                self.assertEqual(call[call.index("--assignee") + 1], "ann,bo")

    def test_no_bot_issue_asks_for_a_skills_change(self):
        # #6044: the week's skills findings are a person's issue, so the bots' weekly issues never ask
        # for a change under .claude/skills/. The owner took Squishy's exception out, so no document
        # grants it either; bot/go/tests/basics_test.go holds the configs to it.
        for kind in ("files", "instructions"):
            text = (REPO_ROOT / ".github" / "hygiene" / f"{kind}.md").read_text(encoding="utf-8")
            self.assertNotIn(".claude/skills/*", text, kind)
            self.assertNotIn("may change `.claude/skills/`", text, kind)
        for doc in ("CLAUDE.md", "CONTRIBUTING.md", "bot/README.md", ".github/workflows/hygiene.yml"):
            text = (REPO_ROOT / doc).read_text(encoding="utf-8")
            self.assertNotRegex(text, r"Squishy (alone )?may change|`!\.claude/skills/`", doc)

    def test_the_skills_template_takes_the_table_and_the_workflow_feeds_it(self):
        text = (REPO_ROOT / ".github" / "hygiene" / "skills.md").read_text(encoding="utf-8")
        for slot in ("<!-- run -->", "<!-- skills -->", "<!-- guidance -->"):
            self.assertIn(slot, text)
        workflow = (REPO_ROOT / ".github" / "workflows" / "hygiene.yml").read_text(encoding="utf-8")
        self.assertIn("branches.py skills > skills-report.md", workflow)
        self.assertIn("branches.py issue skills .github/hygiene/skills.md skills-report.md", workflow)
        self.assertIn("fetch-depth: 0", workflow)
        with mock.patch.object(branches, "gh_json", return_value=[]):
            out = branches.open_issue("o/r", "skills", text, "| table |", "", "https://run", "2026-10-28",
                                      dry_run=True)
        self.assertIn("| table |", out)
        self.assertNotIn("<!-- skills -->", out)

    def test_none_while_the_last_of_its_kind_is_open(self):
        open_audit = [{"number": 7, "title": branches.KINDS["code"] + ", 2026-10-25"},
                      {"number": 8, "title": branches.KINDS["files"] + ", 2026-10-21"}]
        self.assertEqual(self.open("code", open_audit), "#7 is still open, so no new code issue this time")
        self.assertIn("would open 'Architecture: weekly hygiene, agent instructions, 2026-10-28'",
                      self.open("instructions", open_audit))

    def test_the_code_audits_template_is_whole(self):
        text = (REPO_ROOT / ".github" / "hygiene" / "code.md").read_text(encoding="utf-8")
        self.assertIn("<!-- run -->", text)
        self.assertIn("CLAUDE.md rule 13", text)
        workflow = (REPO_ROOT / ".github" / "workflows" / "code-audit.yml").read_text(encoding="utf-8")
        self.assertIn("branches.py issue code .github/hygiene/code.md", workflow)

    def test_the_code_audit_keeps_its_own_schedule_and_the_weekly_run_its_two_task_issues(self):
        # #6035: all three stay as they were; no schedule goes without a person's word (rule 13).
        audit = (REPO_ROOT / ".github" / "workflows" / "code-audit.yml").read_text(encoding="utf-8")
        self.assertIn('  schedule:\n    - cron: "17 22 */3 * *"\n', audit)
        weekly = (REPO_ROOT / ".github" / "workflows" / "hygiene.yml").read_text(encoding="utf-8")
        self.assertIn('  schedule:\n    - cron: "7 22 * * 2"\n', weekly)
        self.assertIn("branches.py issue files .github/hygiene/files.md report.md /dev/null", weekly)
        self.assertIn("branches.py issue instructions .github/hygiene/instructions.md /dev/null guidance.md", weekly)
        self.assertNotIn("branches.py issue code", weekly, "the code audit is code-audit.yml's")
        files = (REPO_ROOT / ".github" / "hygiene" / "files.md").read_text(encoding="utf-8")
        self.assertIn("<!-- branches -->", files)


class SkillsTests(unittest.TestCase):
    """`measure_skills` and `skills_report`: what a person needs to judge each skill (#6044)."""

    SKILL = "---\nname: tidy\ndescription: >\n  Tidy the code.\n  Use when asked | to.\nlicense: MIT\n---\n\n# Tidy\n"

    def fake_git(self, *args):
        now = int(NOW.timestamp())
        old, new = now - 61 * 86400, now - 59 * 86400
        if args[0] == "ls-tree":
            return ".claude/skills/tidy/SKILL.md\n.claude/skills/tidy/agents/a.md\n.claude/skills/loose/README.md\n"
        if args[0] == "show":
            return self.SKILL if args[1].endswith("SKILL.md") else "one\ntwo\n"
        if args[0] == "blame":
            times = [old, new] if args[-1].endswith("a.md") else [old] * 9
            return "".join(f"{'a' * 40} 1 1 1\ncommitter-time {t}\n\tline\n" for t in times)
        if args[0] == "grep":
            return "HEAD:CLAUDE.md\nHEAD:.claude/skills/tidy/agents/a.md\nHEAD:bot/README.md\n"
        raise AssertionError(args)

    def test_each_skill_is_measured_from_git(self):
        [tidy] = branches.measure_skills(NOW, self.fake_git)
        self.assertEqual(tidy["name"], "tidy")
        self.assertEqual(tidy["files"], 2)
        self.assertEqual(tidy["lines"], len(self.SKILL.splitlines()) + 2)
        self.assertEqual(tidy["bytes"], len(self.SKILL) + len("one\ntwo\n"))
        self.assertEqual(tidy["settled"], 10, "a line settles only once SETTLED_DAYS have passed")
        self.assertEqual(tidy["citers"], ["CLAUDE.md", "bot/README.md"], "the skill's own files cite nothing")
        self.assertEqual(tidy["description"], "Tidy the code. Use when asked | to.")

    def test_the_table_escapes_pipes_and_cuts_long_citer_lists(self):
        citers = [f"f{i}.md" for i in range(branches.CITERS_SHOWN + 2)]
        table = branches.skills_report([{"name": "tidy", "files": 1, "bytes": 1234, "lines": 10, "settled": 4,
                                         "description": "a | b", "citers": citers},
                                        {"name": "lone", "files": 1, "bytes": 1, "lines": 1, "settled": 0,
                                         "description": "", "citers": []}])
        self.assertIn(f"Unchanged {branches.SETTLED_DAYS} days", table)
        self.assertIn("| `tidy` | 1 | 1,234 | 10 | 4 of 10 |", table)
        self.assertIn("and 2 more", table)
        self.assertIn("a \\| b", table)
        self.assertIn("| nothing | _no description_ |", table)
        self.assertEqual(branches.skills_report([]), "No skill is under `.claude/skills/`.")


if __name__ == "__main__":
    unittest.main()
