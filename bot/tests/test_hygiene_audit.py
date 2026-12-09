"""The weekly hygiene audit (.github/hygiene/audit.py, #6035): the week's runs read past the API's cap, what
each section flags, the subcommands and routes it finds no caller for, and how each week's issue lists only
what is new since last week's, so the second is shorter than the first."""

from __future__ import annotations

import importlib.util
import unittest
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
            "branches": [], "callers": [], "audits": []}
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


class IssueTests(unittest.TestCase):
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
                    callers=[{"key": "cargo jackioh hash-state", "tests": []}],
                    audits=[{"number": 5962, "state": "OPEN"}])

    def test_the_first_issue_lists_the_workflows_with_no_file_and_the_red_schedule(self):
        body, state = audit.render(self.first_week(), None, None, "https://example.test/run")
        self.assertEqual(len(state["no-file"]), 21)
        self.assertIn("**New (21).**", body)
        self.assertIn("`.github/workflows/winrates-refresh.yml`: last green scheduled run [2026-12-02]", body)
        self.assertIn("`.github/workflows/bot-commands.yml`: 2 runs: issue_comment skipped 1; "
                      "pull_request_target startup_failure 1", body)
        self.assertIn("- [ ] `claude/old-0` · 2026-11-01", body)
        self.assertEqual(audit.decode(body), state)

    def test_the_second_week_lists_only_what_moved_and_is_shorter(self):
        first = self.first_week()
        body1, state1 = audit.render(first, None, None, "https://example.test/run")
        second = self.first_week()
        second["workflows"] = second["workflows"][1:]  # one registration is gone
        second["branches"].append({"name": "claude/new", "sha": "b" * 40, "date": "2026-11-20T00:00:00Z",
                                   "headline": "y", "prs": [], "bucket": "list"})
        body2, _ = audit.render(second, state1, 6100, "https://example.test/run")
        self.assertLess(len(body2), len(body1))
        self.assertNotIn("tmp-1.yml", body2)
        self.assertIn("20 unchanged since #6100; 1 gone.", body2)
        self.assertIn("- [ ] `claude/new`", body2)
        self.assertIn("41 unchanged since #6100.", body2)
        self.assertNotIn("claude/old-0", body2)
        self.assertIn("Nothing new; 1 unchanged since #6100.", body2)

    def test_a_ticked_box_in_the_audit_is_one_hygiene_delete_reads(self):
        body, _ = audit.render(self.first_week(), None, None, "")
        body = body.replace("- [ ] `claude/old-3`", "- [x] `claude/old-3`")
        self.assertEqual(audit.branches.TICKED.findall(body), ["claude/old-3"])

    def test_the_title_is_one_hygiene_delete_answers_to(self):
        title = f"{audit.TITLE}, 2026-12-08"
        self.assertRegex(title, audit.WEEKLY)
        self.assertTrue(title.startswith("Architecture: weekly hygiene"))
        self.assertNotRegex(f"{audit.branches.KINDS['files']}, 2026-12-08", audit.WEEKLY)

    def test_it_is_a_reading_list_for_a_person(self):
        self.assertEqual(audit.LABELS, ("architecture", "human"))
        self.assertNotIn("bot:build", audit.LABELS)


if __name__ == "__main__":
    unittest.main()
