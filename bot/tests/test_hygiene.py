"""The weekly hygiene run's branch rule (.github/hygiene/branches.py, #839, #888): what it offers a
person to tick, what it never touches, and how a `/delete-branches` comment deletes only the ticked
branches a fresh survey still lets go."""

from __future__ import annotations

import importlib.util
import json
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


def branch(name, *, date=OLD, prs=(), named_state="", **rest):
    out = {"name": name, "sha": "a" * 40, "date": date, "headline": "x",
           "prs": [{"number": n, "state": s, "title": "t"} for n, s in prs], **rest}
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

    def test_bot_names(self):
        self.assertEqual(branches.named("bot/issue-12"), 12)
        self.assertEqual(branches.named("squishy/wip/40"), 40)
        self.assertEqual(branches.named("bot/old/issue-7-20261001-0102"), 7)
        self.assertEqual(branches.named("squishy/oneshot-3/engine"), 3)
        self.assertIsNone(branches.named("claude/issue-12"))


class ReportTests(unittest.TestCase):
    def survey(self, *found):
        return {"at": NOW.isoformat(), "branches": list(found)}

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
        # #6044: no bot may write .claude/, so the skills issue is labelled human from the start.
        out = self.open("skills", [])
        self.assertIn("would open 'Architecture: weekly hygiene, skills, 2026-10-28'", out)
        self.assertIn("human", out)
        self.assertNotIn("bot:build", out)
        self.assertNotIn("squishy:", out)

    def test_no_bot_config_excepts_the_skills_and_no_bot_issue_asks_for_them(self):
        # #6044: both bots forbid all of .claude/, and the bots' weekly issues never ask to change it.
        for home in (".harness", ".squishy"):
            config = json.loads((REPO_ROOT / home / "config.json").read_text(encoding="utf-8"))
            self.assertIn(".claude/", config["forbidden_paths"], home)
            self.assertFalse([p for p in config["forbidden_paths"] if p.startswith("!.claude")], home)
        for kind in ("files", "instructions"):
            text = (REPO_ROOT / ".github" / "hygiene" / f"{kind}.md").read_text(encoding="utf-8")
            self.assertNotIn(".claude/skills/*", text, kind)
            self.assertNotIn("may change `.claude/skills/`", text, kind)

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
