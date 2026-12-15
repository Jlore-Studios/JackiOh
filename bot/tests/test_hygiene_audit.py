"""The weekly hygiene run's report (.github/hygiene/audit.py, #6035, #6056): the week's runs read past
the API's cap, what each section flags, the registered workflows with no file on main and the branches
that hold each, the subcommands and routes it finds no caller for, and how each week's report lists only
what is new since last week's, so the second is shorter than the first."""

from __future__ import annotations

import importlib.util
import json
import os
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location("hygiene_audit", REPO_ROOT / ".github" / "hygiene" / "audit.py")
audit = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(audit)

NOW = datetime(2026, 12, 8, 22, 7, tzinfo=timezone.utc)


def run(id_, event="push", conclusion="success", status="completed", at="2026-12-07T10:00:00Z"):
    return {"id": id_, "w": 1, "e": event, "s": status, "c": conclusion, "at": at,
            "url": f"https://example.test/runs/{id_}"}


def workflow(path, *, file=True, runs=(), scheduled=False, not_green=None, state="active"):
    runs = list(runs)
    return {"id": 1, "name": Path(path).stem, "path": path, "state": state, "file": file,
            "scheduled": scheduled, "runs": len(runs), "by_event": audit.breakdown(runs), "sampled": False,
            "never_did": audit.did_nothing(runs, lambda _how: False), "not_green": not_green}


def week(**rest):
    data = {"repo": "o/r", "at": audit.iso(NOW), "since": audit.iso(NOW - audit.WEEK), "workflows": [],
            "branches": [], "callers": []}
    data.update(rest)
    return data


class RunsTests(unittest.TestCase):
    def test_a_count_past_the_cap_is_split_until_each_half_counts(self):
        # 6,000 runs a week, spread evenly: the API counts no further than 2,500 per query.
        start = NOW - audit.WEEK
        every = [(start + audit.WEEK * i / 6000).replace(microsecond=0) for i in range(6000)]
        asked = []

        def total(created):
            lo, hi = (datetime.fromisoformat(t.replace("Z", "+00:00")) for t in created.split(".."))
            asked.append(created)
            return min(sum(lo <= at <= hi for at in every), audit.COUNT_CAP)

        self.assertEqual(audit.count(start, NOW, total), 6000)
        self.assertGreater(len(asked), 2)
        asked.clear()
        self.assertEqual(audit.count(start, start + timedelta(hours=1), total), 36)
        self.assertEqual(len(asked), 1)

    def test_breakdown_counts_each_event_by_how_it_ended(self):
        runs = [run(1, "issue_comment", "skipped"), run(2, "issue_comment", "skipped"),
                run(3, "pull_request_target", "startup_failure"), run(4, "push", None, "in_progress")]
        self.assertEqual(audit.breakdown(runs), {
            "issue_comment": {"skipped": 2}, "pull_request_target": {"startup_failure": 1},
            "push": {"in_progress": 1}})

    def test_a_workflow_did_nothing_only_when_every_run_skipped_or_never_started(self):
        nothing = [run(1, conclusion="skipped"), run(2, conclusion="startup_failure")]
        asked = []

        def did(how):
            asked.append(how)
            return False

        self.assertTrue(audit.did_nothing(nothing, did))
        self.assertEqual(asked, list(audit.DID))
        # An older run of the week that did something, past the sample.
        self.assertFalse(audit.did_nothing(nothing, lambda how: how == "failure"))
        # The sample settles it without a call.
        self.assertFalse(audit.did_nothing([run(1, conclusion="skipped"), run(2, conclusion="success")],
                                           self.fail))
        self.assertFalse(audit.did_nothing([run(1, conclusion="skipped"),
                                            run(2, conclusion=None, status="in_progress")], self.fail))
        self.assertFalse(audit.did_nothing([], self.fail))

    def test_scheduled_reads_the_workflow_file(self):
        self.assertTrue(audit.scheduled('on:\n  schedule:\n    - cron: "7 22 * * 2"\n'))
        self.assertFalse(audit.scheduled("on:\n  workflow_dispatch:\n"))

    def test_not_green_for_a_week(self):
        since = audit.iso(NOW - audit.WEEK)
        failing = [run(5, "schedule", "failure"), run(4, "schedule", "failure")]
        old_green = {"at": "2026-11-30T15:00:00Z", "url": "u"}
        # winrates-refresh: red since its last green run, over a week ago.
        self.assertIsNotNone(audit.not_green(failing, old_green, since))
        self.assertIsNotNone(audit.not_green(failing, None, since))
        # A green scheduled run this week is enough, even if the newest is red.
        self.assertIsNone(audit.not_green(failing, {"at": "2026-12-05T15:00:00Z", "url": "u"}, since))
        # The newest that ran was green; a skipped one since does not count against it.
        self.assertIsNone(audit.not_green([run(3, "schedule", "success")], old_green, since))
        self.assertIsNone(audit.not_green([run(4, "schedule", "skipped"), run(3, "schedule", "success")],
                                          old_green, since))
        # Never ran on its schedule.
        self.assertIsNone(audit.not_green([], None, since))


class CallerTests(unittest.TestCase):
    TOOLS = 'enum Command {\n    /// x\n    Fuzz(fuzz::Args),\n    HashState(replay::HashStateArgs),\n}\n'
    SERVER = 'enum Command {\n    Serve,\n    StatsFold(Rest),\n    Release,\n}\n'
    APP = ('pub static ROUTES: &[Route] = &[\n    (\n        "GET",\n        "/api/chat/unread",\n'
           '        AuthLevel::User,\n    ),\n    ("GET", "/api/stats/games", A, h!(x)),\n'
           '    ("POST", "/api/lobbies/:code/enter", A, h!(x)),\n    ("GET", "/api/decks/:id", A, h!(x)),\n'
           '    ("GET", "/api/decks/sync", A, h!(x)),\n    ("GET", "/readyz", A, h!(x)),\n];\n')

    def scan(self, files):
        return {c["key"]: c["tests"] for c in audit.scan(
            files, audit.subcommands(self.TOOLS), audit.subcommands(self.SERVER), audit.routes(self.APP))}

    def test_it_reads_the_subcommands_and_routes(self):
        self.assertEqual(audit.subcommands(self.TOOLS), ["fuzz", "hash-state"])
        self.assertEqual(audit.subcommands(self.SERVER), ["serve", "stats-fold", "release"])
        self.assertEqual(len(audit.routes(self.APP)), 6)

    def test_only_a_caller_outside_its_crate_and_its_tests_counts(self):
        found = self.scan({
            ".github/workflows/ci.yml": "      run: target/release/jackioh fuzz --seeds 200\n",
            "crates/server/Dockerfile": 'CMD ["jackioh-server", "release"]\n',
            "crates/tools/src/replay.rs": 'fn hash_state() {} // cargo jackioh hash-state\nlet c = "hash-state";\n',
            "apps/web/src/net/api.ts": "apiRequest(`/api/stats/games${query ? `?${query}` : \"\"}`)\n"
                                       "const base = `/api/lobbies/${encodeURIComponent(code)}`;\n"
                                       "post(lobbyPath(code, \"enter\"));\n"
                                       "get(`/api/decks/sync`);\n",
            "apps/edge/src/index.ts": 'if (url.pathname === "/readyz") return ok();\n',
            "apps/web/src/together/Chat.test.tsx": 'server.to("GET", "/api/chat/unread");\n',
            "apps/web/src/together/Chat.tsx": "// polls `/api/chat/unread` no more\n",
            "docs/notes.md": "jackioh-server stats-fold\n",
        })
        self.assertEqual(found, {
            "cargo jackioh hash-state": [],
            "jackioh-server serve": [],
            "jackioh-server stats-fold": [],
            "/api/chat/unread (GET)": ["apps/web/src/together/Chat.test.tsx"],
            "/api/decks/:id (GET)": [],
        })

    def test_a_template_param_matches_the_route_that_holds_it(self):
        found = self.scan({"apps/web/src/net/api.ts": "get(`/api/decks/${encodeURIComponent(id)}`);\n"})
        self.assertNotIn("/api/decks/:id (GET)", found)
        self.assertIn("/api/decks/sync (GET)", found)


class ReportTests(unittest.TestCase):
    def first_week(self):
        no_file = [workflow(f".github/workflows/tmp-{i}.yml", file=False) for i in range(21)]
        red = run(9, "schedule", "failure")
        winrates = workflow(".github/workflows/winrates-refresh.yml", scheduled=True, runs=[red],
                            not_green={"latest": red, "green": {"at": "2026-12-02T15:00:00Z",
                                                                "url": "https://example.test/runs/2"}})
        idle = workflow(".github/workflows/bot-commands.yml",
                        runs=[run(1, "issue_comment", "skipped"), run(2, "pull_request_target", "startup_failure")])
        stale = [{"name": f"claude/old-{i}", "sha": "a" * 40, "date": "2026-11-01T00:00:00Z", "headline": "x",
                  "prs": [], "bucket": "list"} for i in range(41)]
        return week(workflows=no_file + [winrates, idle], branches=stale,
                    callers=[{"key": "cargo jackioh hash-state", "tests": []}])

    def test_the_first_report_lists_the_workflows_with_no_file_and_the_red_schedule(self):
        first = self.first_week()
        body = audit.render(first, None, "https://example.test/run")
        self.assertEqual(len(audit.listed(first)["no-file"]), 21)
        self.assertIn("**New (21).**", body)
        self.assertIn("this is the first, so all of it", body)
        self.assertIn("`.github/workflows/winrates-refresh.yml`: last green scheduled run [2026-12-02]", body)
        self.assertIn("`.github/workflows/bot-commands.yml`: 2 runs: issue_comment skipped 1; "
                      "pull_request_target startup_failure 1", body)
        self.assertIn("- `claude/old-0` · 2026-11-01", body)
        self.assertIn("- `cargo jackioh hash-state`", body)

    def test_the_second_week_lists_only_what_moved_and_is_shorter(self):
        first = self.first_week()
        body1 = audit.render(first, None, "https://example.test/run")
        second = self.first_week()
        second["at"] = audit.iso(NOW + audit.WEEK)
        second["workflows"] = second["workflows"][1:]  # one registration is gone
        second["branches"].append({"name": "claude/new", "sha": "b" * 40, "date": "2026-11-20T00:00:00Z",
                                   "headline": "y", "prs": [], "bucket": "list"})
        body2 = audit.render(second, first, "https://example.test/run")
        self.assertLess(len(body2), len(body1))
        self.assertNotIn("tmp-1.yml", body2)
        self.assertIn("20 unchanged since the report of 2026-12-08; 1 gone.", body2)
        self.assertIn("- `claude/new`", body2)
        self.assertIn("41 unchanged since the report of 2026-12-08.", body2)
        self.assertNotIn("claude/old-0", body2)
        self.assertIn("Nothing new; 1 unchanged since the report of 2026-12-08.", body2)
        # A week in which nothing moved lists nothing.
        self.assertNotIn("**New", audit.render(second, second, ""))

    def test_a_stale_branch_line_says_why_a_person_decides_it(self):
        # #6056: a branch pushed to after its pull request closed is a person's, though it had one.
        stale = {"name": "claude/x", "sha": "a" * 40, "date": "2026-11-01T00:00:00Z", "headline": "x"}
        line = audit.branch_line(dict(stale, prs=[{"number": 9, "state": "MERGED"}], bucket="list"))
        self.assertTrue(line.endswith("#9 (merged), closed before its last push, and commits main lacks: a person"
                                      " decides"), line)
        self.assertTrue(audit.branch_line(dict(stale, prs=[{"number": 9, "state": "MERGED"}], bucket="candidate"))
                        .endswith(" · #9 (merged)"))
        self.assertTrue(audit.branch_line(dict(stale, prs=[], bucket="list")).endswith("a person decides"))

    def test_r6056_a_registered_workflow_with_no_file_on_main_is_listed_with_the_branches_that_hold_it(self):
        # #6056's acceptance: the survey's report lists them, and a test feeds it one.
        surveyed = [{"name": "claude/probe", "workflows": ["tmp-probe.yml", "ci.yml"], "bucket": "keep"},
                    {"name": "bot/issue-9", "workflows": ["tmp-probe.yml"], "bucket": "list"},
                    {"name": "claude/gone", "workflows": ["tmp-probe.yml"], "bucket": "deleted"},
                    {"name": "main", "workflows": ["ci.yml"], "bucket": "keep"}]
        self.assertEqual(audit.holders(".github/workflows/tmp-probe.yml", surveyed), ["bot/issue-9", "claude/probe"])
        self.assertEqual(audit.holders(".github/workflows/tmp-none.yml", surveyed), [])
        self.assertEqual(audit.holders("dynamic/pages/pages-build-deployment", surveyed), [])
        probe = dict(workflow(".github/workflows/tmp-probe.yml", file=False), branches=["bot/issue-9", "claude/probe"])
        orphan = dict(workflow(".github/workflows/tmp-none.yml", file=False), branches=[])
        here = workflow(".github/workflows/ci.yml")
        body = audit.render(week(workflows=[probe, orphan, here]), None, "")
        self.assertIn("## Workflows registered with no file on main", body)
        self.assertIn("- `.github/workflows/tmp-probe.yml` (tmp-probe, active), 0 runs this week; its file is on "
                      "`bot/issue-9`, `claude/probe`", body)
        self.assertIn("- `.github/workflows/tmp-none.yml` (tmp-none, active), 0 runs this week; its file is on no "
                      "branch", body)
        self.assertNotIn("`.github/workflows/ci.yml`", body)
        self.assertIn("tmp-probe.yml", audit.summary(week(workflows=[probe, orphan, here])))

    def test_gather_reads_the_holders_from_the_survey(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".github" / "workflows").mkdir(parents=True)
            (root / ".github" / "workflows" / "ci.yml").write_text("on:\n  push:\n")
            registered = [{"id": 1, "name": "CI", "path": ".github/workflows/ci.yml", "state": "active"},
                          {"id": 2, "name": "tmp", "path": ".github/workflows/tmp-probe.yml", "state": "active"}]
            survey = {"branches": [{"name": "claude/probe", "workflows": ["tmp-probe.yml"], "bucket": "keep"}]}
            with mock.patch.object(audit, "gh_json", return_value=registered), \
                    mock.patch.object(audit, "weekly", lambda repo, wf, now: wf.update(runs=0, by_event={}, never_did=False)), \
                    mock.patch.object(audit, "no_callers", return_value=[]):
                data = audit.gather("o/r", survey, root, NOW)
        found = {wf["path"]: wf for wf in data["workflows"]}
        self.assertEqual(found[".github/workflows/tmp-probe.yml"]["branches"], ["claude/probe"])
        self.assertEqual(found[".github/workflows/ci.yml"]["branches"], [])
        self.assertNotIn("audits", data)

    def test_the_branches_boxes_stay_in_the_task_issue_and_the_report_has_no_code_audit(self):
        body = audit.render(self.first_week(), None, "")
        self.assertEqual(audit.branches.TICKED.findall(body.replace("- `claude/old-3`", "- [x] `claude/old-3`")),
                         ["claude/old-3"], "the regex still reads a box")
        self.assertNotIn("- [ ]", body, "the report offers no box: the dead-files issue does")
        self.assertNotIn("code audit", body.lower())

    def test_last_weeks_facts_come_from_a_file_or_not_at_all(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "audit.json"
            self.assertIsNone(audit.load(str(path)))
            self.assertIsNone(audit.load(None))
            path.write_text("not json")
            self.assertIsNone(audit.load(str(path)))
            path.write_text(json.dumps(self.first_week()))
            self.assertEqual(len(audit.load(str(path))["workflows"]), 23)

    def test_as_an_issue_it_is_for_a_person_and_assigned_to_the_people_the_variable_lists(self):
        self.assertEqual(audit.LABELS, ("architecture", "human"))
        calls = []
        with mock.patch.object(audit, "gh", lambda *args: calls.append(args) or "https://github.com/o/r/issues/1\n"), \
                mock.patch.dict(os.environ, {"ASSIGNEES": "ann,bo"}):
            out = audit.open_issue("o/r", self.first_week(), None, "https://run", "2026-12-08", dry_run=False)
        self.assertEqual(out, "opened https://github.com/o/r/issues/1")
        [call] = calls
        self.assertEqual(call[call.index("--title") + 1], "Architecture: weekly hygiene, report, 2026-12-08")
        self.assertEqual([call[i + 1] for i, a in enumerate(call) if a == "--label"], ["architecture", "human"])
        # #6078: assigned as it opens to HUMAN_ALERT_ASSIGNEES' people, and to nobody while it lists none.
        self.assertEqual(call[call.index("--assignee") + 1], "ann,bo")
        calls.clear()
        with mock.patch.object(audit, "gh", lambda *args: calls.append(args) or "https://github.com/o/r/issues/1\n"), \
                mock.patch.dict(os.environ, {"ASSIGNEES": ""}):
            audit.open_issue("o/r", self.first_week(), None, "https://run", "2026-12-08", dry_run=False)
        self.assertNotIn("--assignee", calls[0])
        self.assertNotIn("bot:build", call)
        # No title of a task issue: no bot's queue reads it as one of the two.
        for kind in ("files", "instructions", "code"):
            self.assertFalse(f"{audit.TITLE}, 2026-12-08".startswith(audit.branches.KINDS[kind]), kind)
        with mock.patch.object(audit, "gh", lambda *args: self.fail("a dry run opens nothing")):
            self.assertIn("(dry run) would open", audit.open_issue("o/r", self.first_week(), None, "", "2026-12-08",
                                                                   dry_run=True))

    def test_the_weekly_run_writes_the_report_to_its_summary_and_opens_an_issue_only_where_the_owners_chose(self):
        # #6035: as a third issue or as the run's summary is the owners' pick; it is never folded into
        # the two task issues.
        text = (REPO_ROOT / ".github" / "workflows" / "hygiene.yml").read_text(encoding="utf-8")
        self.assertIn('audit.py report audit.json previous/audit.json >> "$GITHUB_STEP_SUMMARY"', text)
        issue = text.index("audit.py issue audit.json previous/audit.json")
        step = text[text.rindex("      - name:", 0, issue):issue]
        self.assertIn("if: ${{ vars.HYGIENE_REPORT_ISSUE == 'true' }}", step)
        self.assertIn("gh run download \"$id\" -R \"$REPO\" -n survey -D previous", text)
        self.assertIn("name: survey${{ inputs.dry_run && '-dry-run' || '' }}", text)
        for kind in ("files", "instructions"):
            template = (REPO_ROOT / ".github" / "hygiene" / f"{kind}.md").read_text(encoding="utf-8")
            self.assertNotIn("Workflows registered with no file", template, kind)


if __name__ == "__main__":
    unittest.main()
