"""CI's time budget (.github/ci/duration.py, #6033): a slow job is reported by its median over the merge
queue's builds, never on one run; its issue names compile or its tests as the cause; each job has one
open issue, commented on at most once a day; no bot is queued; and a full build over its ceiling of jobs
or runner-minutes is reported too."""

from __future__ import annotations

import importlib.util
import io
import json
import re
import unittest
import zipfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "duration.py"
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "ci-duration.yml"

_spec = importlib.util.spec_from_file_location("ci_duration", SCRIPT)
duration = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(duration)

T0 = datetime(2026, 12, 8, 12, 0, tzinfo=timezone.utc)
NOW = T0 + timedelta(days=1)


def stamp(at: datetime) -> str:
    return at.strftime("%Y-%m-%dT%H:%M:%SZ")


def job(name, minutes=2.0, conclusion="success", job_id=1, setup=0.25, checkout=0.0):
    """A job whose steps run `minutes` in all: setup, an optional checkout, then one long step."""
    start = T0
    steps = [{"name": "Set up job", "started_at": stamp(start), "completed_at": stamp(start + timedelta(minutes=setup))}]
    at = start + timedelta(minutes=setup)
    if checkout:
        steps.append({"name": "Run actions/checkout@v4", "started_at": stamp(at), "completed_at": stamp(at + timedelta(minutes=checkout))})
        at += timedelta(minutes=checkout)
    end = start + timedelta(minutes=minutes + checkout)
    steps.append({"name": "cargo test", "started_at": stamp(at), "completed_at": stamp(end)})
    return {
        "id": job_id,
        "name": name,
        "conclusion": conclusion,
        "started_at": stamp(start),
        "completed_at": stamp(end),
        "html_url": f"https://github.com/o/r/actions/runs/1/job/{job_id}",
        "steps": steps,
    }


def log_with(compile_seconds: int) -> str:
    minutes, seconds = divmod(compile_seconds, 60)
    took = f"{minutes}m {seconds:02d}s" if minutes else f"{seconds}.00s"
    return (
        "2026-12-08T12:00:01.0Z ##[group]Run cargo test\n"
        "2026-12-08T12:00:02.0Z \x1b[1m\x1b[92m   Compiling\x1b[0m jackioh-engine v0.1.0\n"
        f"2026-12-08T12:11:00.0Z \x1b[1m\x1b[92m    Finished\x1b[0m `test` profile [unoptimized] target(s) in {took}\n"
        "2026-12-08T12:11:00.1Z \x1b[1m\x1b[92m     Running\x1b[0m unittests src/lib.rs\n"
        "2026-12-08T12:12:00.0Z test result: ok. 661 passed; 0 failed; finished in 60.00s\n"
    )


def scope_zip(full: bool) -> bytes:
    lines = "full=true\nclippy=true\nrust_engine=true\nrust_cards=true\nweb=true\ne2e=true\ninfra=false\nbot=true\n"
    if not full:
        lines = lines.replace("rust_cards=true", "rust_cards=false")
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        archive.writestr("scope.lines", lines)
    return out.getvalue()


class FakeGh:
    """GitHub's REST API as duration.py calls it: runs, their jobs and artifacts, logs and issues."""

    def __init__(self, builds, logs=None, scopes=None, issues=None, comments=None):
        # builds: [(run dict, jobs)], newest first; builds[0] is the one reported.
        self.builds = builds
        self.logs = logs or {}
        self.scopes = scopes or {}
        self.issues = issues or []
        self.comments = comments or {}
        self.posts = []
        self.repo = "o/r"

    def get(self, path):
        path = path.format(repo=self.repo)
        if m := re.fullmatch(r"repos/o/r/actions/runs/(\d+)", path):
            return next(r for r, _ in self.builds if r["id"] == int(m[1]))
        if m := re.fullmatch(r"repos/o/r/actions/runs/(\d+)/jobs\?per_page=100&page=(\d+)", path):
            jobs = next(j for r, j in self.builds if r["id"] == int(m[1]))
            return {"jobs": jobs if m[2] == "1" else []}
        if re.fullmatch(r"repos/o/r/actions/workflows/7/runs\?event=merge_group&status=completed&per_page=\d+", path):
            return {"workflow_runs": [r for r, _ in self.builds]}
        if m := re.fullmatch(r"repos/o/r/actions/runs/(\d+)/artifacts\?name=ci-scope", path):
            run_id = int(m[1])
            return {"artifacts": [{"id": run_id, "expired": False}] if run_id in self.scopes else []}
        if m := re.fullmatch(r"repos/o/r/issues\?state=open&per_page=100&page=(\d+)", path):
            return self.issues if m[1] == "1" else []
        if m := re.fullmatch(r"repos/o/r/issues/(\d+)/comments\?per_page=100&page=(\d+)", path):
            return self.comments.get(int(m[1]), []) if m[2] == "1" else []
        raise AssertionError(f"unexpected GET {path}")

    def raw(self, path):
        path = path.format(repo=self.repo)
        if m := re.fullmatch(r"repos/o/r/actions/jobs/(\d+)/logs", path):
            if int(m[1]) not in self.logs:
                raise duration.subprocess.CalledProcessError(1, "gh")
            return self.logs[int(m[1])].encode()
        if m := re.fullmatch(r"repos/o/r/actions/artifacts/(\d+)/zip", path):
            return scope_zip(self.scopes[int(m[1])])
        raise AssertionError(f"unexpected raw GET {path}")

    def post(self, path, body):
        path = path.format(repo=self.repo)
        self.posts.append((path, body))
        if path == "repos/o/r/issues":
            made = {"number": 900 + len(self.posts), "title": body["title"], "created_at": stamp(NOW)}
            self.issues.append(made)
            return made
        return {}


def build(run_id, jobs, conclusion="success", hours_ago=0):
    run = {
        "id": run_id,
        "workflow_id": 7,
        "conclusion": conclusion,
        "event": "merge_group",
        "head_sha": f"{run_id:07d}abc",
        "html_url": f"https://github.com/o/r/actions/runs/{run_id}",
        "created_at": stamp(NOW - timedelta(hours=hours_ago)),
    }
    return run, jobs


def history(minutes_by_build, name="rust (test engine)", others=()):
    """Builds newest first, the named job taking each build's minutes, `others` taking 2 minutes."""
    return [
        build(100 - i, [job(name, m, job_id=1000 + i)] + [job(o, 2, job_id=2000 + 10 * i + k) for k, o in enumerate(others)], hours_ago=i)
        for i, m in enumerate(minutes_by_build)
    ]


class Timing(unittest.TestCase):
    def test_a_job_is_timed_by_its_steps_less_githubs_checkout(self):
        self.assertAlmostEqual(duration.job_seconds(job("j", 12, checkout=11)), 12 * 60)

    def test_a_cancelled_or_exempt_job_is_not_timed(self):
        self.assertFalse(duration.ended(job("j", conclusion="cancelled")))
        self.assertFalse(duration.ended(job("e2e all (1/8)")))
        self.assertFalse(duration.ended(job("e2e component (chrome, 1/3)")))
        # A pull request's daily-size checks (#6014): slow by design, as the daily run's are.
        self.assertFalse(duration.ended(job("rust (fuzz, daily size 1/4)")))
        # The changed daily tests, in a job per part (#6182).
        for part in ("ai", "tools", "others"):
            self.assertFalse(duration.ended(job(f"rust (daily tests, {part})")), part)
        self.assertTrue(duration.ended(job("rust (fuzz slice 1/4)")))
        self.assertTrue(duration.ended(job("rust (test tools, wasm 1/8)")))
        self.assertTrue(duration.ended(job("e2e smoke (new specs, run 1/3)")))
        self.assertTrue(duration.ended(job("j", conclusion="timed_out")))

    def test_shards_share_one_name(self):
        self.assertEqual(duration.group_name("rust (test tools, wasm 3/8)"), "rust (test tools, wasm k/K)")
        self.assertEqual(duration.group_name("rust (test engine)"), "rust (test engine)")

    def test_cargos_finished_lines_are_its_compile_time(self):
        log = log_with(660) + "2026-12-08T12:13:00Z    Finished `release` profile [optimized] target(s) in 0.06s\n"
        self.assertAlmostEqual(duration.compile_seconds(log), 660.06)
        self.assertAlmostEqual(duration.compile_seconds("Finished `dev` profile target(s) in 1h 2m 3s"), 3723)


class Medians(unittest.TestCase):
    def test_one_slow_run_is_not_reported(self):
        self.assertEqual(duration.slow_jobs([[j] for j in [job("a", 14)] + [job("a", 3)] * 9]), [])

    def test_a_job_slow_at_its_median_is_reported(self):
        runs = [[job("a", 11)]] * 6 + [[job("a", 3)]] * 4
        slow = duration.slow_jobs(runs)
        self.assertEqual([s["job"]["name"] for s in slow], ["a"])
        self.assertAlmostEqual(slow[0]["median"], 11 * 60)
        self.assertEqual(slow[0]["samples"], 10)

    def test_the_median_counts_only_the_newest_window(self):
        runs = [[job("a", 3)]] * 10 + [[job("a", 20)]] * 10
        self.assertEqual(duration.slow_jobs(runs), [])

    def test_a_job_gone_from_this_build_is_not_reported(self):
        runs = [[job("b", 2)]] + [[job("a", 20)]] * 9
        self.assertEqual(duration.slow_jobs(runs), [])


class Cause(unittest.TestCase):
    def test_r6033_eleven_minutes_of_compile_and_one_of_tests_names_compile(self):
        """#6033's acceptance: a dispatch against a run with one job at 11 minutes of compile and 1 of tests."""
        slow = job("rust (test engine)", 12, setup=0, job_id=5)
        gh = FakeGh(history([12] * 10), logs={1000: log_with(660)})
        gh.builds[0] = build(100, [slow | {"id": 1000}])
        out = duration.report(gh, 100, window=1)
        self.assertIn("**11m 0s compiling**", out)
        self.assertIn("**1m 0s on its tests**", out)
        self.assertIn("The cause is **compile**", out)
        self.assertEqual(gh.posts, [], "a dispatch without --post files nothing")

    def test_a_job_slow_in_its_tests_names_its_tests(self):
        parts = duration.breakdown(job("j", 12, setup=0), log_with(60))
        self.assertEqual(parts["cause"], "tests")

    def test_an_unreadable_log_says_so(self):
        gh = FakeGh(history([12] * 10))
        out = duration.report(gh, 100)
        self.assertIn("compile time is not known", out)

    def test_the_fixes_come_in_order_and_no_bot_is_told_to_split(self):
        out = duration.report(FakeGh(history([12] * 10)), 100)
        share, faster, split = (out.index(s) for s in ("**Share the build**", "**Make the slow test faster**", "**Split**"))
        self.assertLess(share, faster)
        self.assertLess(faster, split)
        self.assertNotIn("Night bot", out)


class Filing(unittest.TestCase):
    def test_a_slow_job_opens_one_issue_and_queues_no_bot(self):
        gh = FakeGh(history([12] * 10, others=["web (unit 1/2)"]))
        duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual([p for p, _ in gh.posts], ["repos/o/r/issues"])
        self.assertEqual(gh.posts[0][1]["title"], "Patch: CI's rust (test engine) job takes over 10 minutes")
        self.assertEqual(set(gh.posts[0][1]), {"title", "body"}, "no label, no assignee")

    def test_every_slow_shard_shares_one_issue(self):
        builds = [build(100 - i, [job("rust (test tools, wasm 1/8)", 12, job_id=10 * i), job("rust (test tools, wasm 2/8)", 13, job_id=10 * i + 1)], hours_ago=i) for i in range(10)]
        gh = FakeGh(builds)
        duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual(len(gh.posts), 1)
        self.assertIn("wasm k/K", gh.posts[0][1]["title"])
        self.assertIn("wasm 1/8", gh.posts[0][1]["body"])
        self.assertIn("wasm 2/8", gh.posts[0][1]["body"])

    def test_an_open_issue_is_commented_on_at_most_once_a_day(self):
        title = "Patch: CI's rust (test engine) job takes over 10 minutes"
        issue = {"number": 5, "title": title, "created_at": stamp(NOW - timedelta(days=3))}
        recent = {5: [{"body": duration.MARKER + " earlier", "created_at": stamp(NOW - timedelta(hours=2))}]}
        gh = FakeGh(history([12] * 10), issues=[issue], comments=recent)
        out = duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual(gh.posts, [])
        self.assertIn("no comment", out)

        stale = {5: [{"body": duration.MARKER, "created_at": stamp(NOW - timedelta(hours=25))}, {"body": "a person", "created_at": stamp(NOW)}]}
        gh = FakeGh(history([12] * 10), issues=[dict(issue)], comments=stale)
        duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual([p for p, _ in gh.posts], ["repos/o/r/issues/5/comments"])

    def test_a_new_issue_waits_a_day_for_its_first_comment(self):
        issue = {"number": 6, "title": "Patch: CI's rust (test engine) job takes over 10 minutes", "created_at": stamp(NOW - timedelta(hours=3))}
        gh = FakeGh(history([12] * 10), issues=[issue])
        duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual(gh.posts, [])

    def test_a_fast_build_files_nothing(self):
        gh = FakeGh(history([3] * 10))
        duration.report(gh, 100, post=True, now=NOW)
        self.assertEqual(gh.posts, [])


class Ceilings(unittest.TestCase):
    def wide(self, run_id, count, minutes, hours_ago=0):
        return build(run_id, [job(f"j{k}", minutes, job_id=run_id * 100 + k) for k in range(count)], hours_ago=hours_ago)

    def test_a_full_build_over_the_job_ceiling_is_reported(self):
        builds = [self.wide(100 - i, duration.RUN_JOBS_CEILING + 1, 1, hours_ago=i) for i in range(3)]
        gh = FakeGh(builds, scopes={r["id"]: True for r, _ in builds})
        out = duration.report(gh, 100, post=True, now=NOW)
        self.assertIn(duration.ceiling_title(), out)
        self.assertEqual(gh.posts[0][1]["title"], duration.ceiling_title())

    def test_a_full_build_over_the_runner_minute_ceiling_is_reported(self):
        builds = [self.wide(100 - i, 20, duration.RUNNER_MINUTES_CEILING // 20 + 1, hours_ago=i) for i in range(3)]
        gh = FakeGh(builds, scopes={r["id"]: True for r, _ in builds})
        self.assertIn(duration.ceiling_title(), duration.report(gh, 100))

    def test_the_runner_minute_ceiling_is_the_owners_240_so_a_190_minute_build_passes(self):
        # #6325: the owner raised it from 170 on 12-17; full builds then ran about 189 runner-minutes.
        self.assertEqual(duration.RUNNER_MINUTES_CEILING, 240)
        builds = [self.wide(100 - i, 19, 10, hours_ago=i) for i in range(3)]
        gh = FakeGh(builds, scopes={r["id"]: True for r, _ in builds})
        self.assertNotIn(duration.ceiling_title(), duration.report(gh, 100))

    def test_a_build_without_the_whole_scope_is_not_held_to_the_ceilings(self):
        builds = [self.wide(100 - i, duration.RUN_JOBS_CEILING + 1, 1, hours_ago=i) for i in range(3)]
        gh = FakeGh(builds, scopes={r["id"]: False for r, _ in builds})
        out = duration.report(gh, 100, post=True, now=NOW)
        self.assertNotIn(duration.ceiling_title(), out)
        self.assertEqual(gh.posts, [])

    def test_one_large_build_among_small_full_ones_is_not_reported(self):
        builds = [self.wide(100, duration.RUN_JOBS_CEILING + 5, 1)] + [self.wide(99 - i, 30, 1, hours_ago=i + 1) for i in range(4)]
        gh = FakeGh(builds, scopes={r["id"]: True for r, _ in builds})
        self.assertNotIn(duration.ceiling_title(), duration.report(gh, 100))

    def test_scope_full_needs_every_rust_line_the_web_and_the_e2e(self):
        self.assertTrue(duration.scope_full("full=true\nclippy=true\nrust_a=true\nweb=true\ne2e=true\ninfra=false"))
        self.assertFalse(duration.scope_full("full=true\nclippy=true\nrust_a=false\nweb=true\ne2e=true"))
        self.assertFalse(duration.scope_full("full=true\nclippy=true\nweb=true\ne2e=true"))
        self.assertFalse(duration.scope_full(None))


class Workflow(unittest.TestCase):
    TEXT = WORKFLOW.read_text(encoding="utf-8")

    def test_it_measures_the_merge_queues_builds_and_can_be_dispatched(self):
        self.assertIn("github.event.workflow_run.event == 'merge_group'", self.TEXT)
        self.assertIn("workflow_dispatch:", self.TEXT)
        self.assertIn("python3 .github/ci/duration.py", self.TEXT)

    def test_it_queues_no_bot(self):
        for queued in ("bot:build", "add-assignee", "BOT_LOGIN"):
            self.assertNotIn(queued, self.TEXT)
            self.assertNotIn(queued, SCRIPT.read_text(encoding="utf-8"))

    def test_the_workflow_dispatch_inputs_reach_the_script_through_env(self):
        run = self.TEXT.split("run: |", 1)[1]
        self.assertNotIn("${{", run)


if __name__ == "__main__":
    unittest.main()
