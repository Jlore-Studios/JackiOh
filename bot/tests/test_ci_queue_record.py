"""The record a failed merge-queue build leaves on its pull request (.github/ci/queue_record.py,
#6042): one comment naming the jobs that failed and their failing tests, written by ci.yml's
`queue-cancel-*` jobs before they cancel the build."""

from __future__ import annotations

import importlib.util
import io
import json
import re
import subprocess
import unittest
import zipfile
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "queue_record.py"

_spec = importlib.util.spec_from_file_location("ci_queue_record", SCRIPT)
queue_record = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(queue_record)

REF = "refs/heads/gh-readonly-queue/main/pr-5957-0a1b2c3d4e5f60718293a4b5c6d7e8f901234567"


def zipped(held) -> bytes:
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as archive:
        archive.writestr("failures.json", held if isinstance(held, str) else json.dumps(held))
    return data.getvalue()


class FakeGh:
    """A build's jobs and artifacts and a pull request's comments, as `gh api` answers them."""

    repo = "o/r"

    def __init__(self, jobs, artifacts=None, comments=None):
        self.jobs = jobs
        self.artifacts = artifacts or {}
        self.comments = comments or []
        self.posted = []
        self.asked = []

    def get(self, path):
        self.asked.append(path)
        if "/jobs?" in path:
            return {"jobs": self.jobs if path.endswith("page=1") else []}
        if "/artifacts?" in path:
            return {"artifacts": [{"id": index, "name": name, "expired": name.endswith("-old")}
                                  for index, name in enumerate(self.artifacts)]}
        if "/comments?" in path:
            return self.comments if path.endswith("page=1") else []
        raise AssertionError(path)

    def raw(self, path):
        held = list(self.artifacts.values())[int(path.split("/")[2])]
        if held is None:
            raise subprocess.CalledProcessError(1, "gh")
        return held if isinstance(held, bytes) else zipped(held)

    def post(self, path, body):
        self.posted.append((path, body["body"]))
        return {}


def job(name, conclusion, **more):
    return {"name": name, "conclusion": conclusion, **more}


class RecordTests(unittest.TestCase):
    def test_a_failed_build_leaves_its_failed_jobs_and_tests_on_its_pull_request(self):
        gh = FakeGh(
            [job("web (unit 4/8)", "failure", html_url="https://github.com/o/r/actions/runs/7/job/1"),
             job("rust (fmt, clippy)", "timed_out", html_url="https://github.com/o/r/actions/runs/7/job/2"),
             job("web", "failure"), job("rust (test engine)", "success"), job("db (sql invariants)", "cancelled"),
             job("cancel the queue build (web)", "failure"), job("e2e smoke", None)],
            {"failures-web-unit-4-8": {"job": "web (unit 4/8)", "count": 1,
                                       "text": "src/patches/github.test.ts > open each release line\nAssertionError"}},
        )
        self.assertEqual(queue_record.record(gh, 7, REF), "#5957: recorded run 7's 2 failed job(s)")
        (path, body), = gh.posted
        self.assertEqual(path, "issues/5957/comments")
        self.assertTrue(body.startswith("<!-- queue-build 7 -->\n"))
        self.assertIn("**The merge queue's build of `main` with this on top failed** "
                      "([run 7](https://github.com/o/r/actions/runs/7)): `web (unit 4/8)`, `rust (fmt, clippy)`.", body)
        self.assertIn("`web (unit 4/8)`, its failing tests:\n\n```text\n"
                      "src/patches/github.test.ts > open each release line\nAssertionError\n```\n", body)
        self.assertIn("`rust (fmt, clippy)` kept no failing test "
                      "([its log](https://github.com/o/r/actions/runs/7/job/2)).", body)
        # The summary that failed with them, the cancel job and the jobs still going are not named.
        self.assertNotIn("`web`", body)
        self.assertNotIn("cancel the queue build", body)
        self.assertNotIn("#6042", body)  # no link back to the issue from every record
        self.assertIn("actions/runs/7/jobs?filter=latest&per_page=100&page=1", gh.asked)

    def test_one_comment_a_build(self):
        gh = FakeGh([job("db (store)", "failure")],
                    comments=[{"body": "a person's"}, {"body": "<!-- queue-build 7 -->\n**The merge queue's …"}])
        self.assertEqual(queue_record.record(gh, 7, REF), "#5957: run 7 is recorded already")
        self.assertEqual(gh.posted, [])
        # Another build of the same pull request is another record.
        self.assertEqual(queue_record.record(gh, 8, REF), "#5957: recorded run 8's 1 failed job(s)")
        self.assertTrue(gh.posted[0][1].startswith("<!-- queue-build 8 -->\n"))

    def test_a_summary_is_named_only_when_no_other_job_failed(self):
        gh = FakeGh([job("rust", "failure"), job("db", "failure"), job("rust (fmt, clippy)", "cancelled")])
        queue_record.record(gh, 7, REF)
        self.assertIn(": `rust`, `db`. ", gh.posted[0][1])
        self.assertEqual(queue_record.failed_jobs([job("bot selftest", "failure"), job("rust", "failure")]),
                         [job("bot selftest", "failure")])

    def test_it_writes_nothing_for_another_ref_or_a_build_with_no_failed_job(self):
        gh = FakeGh([job("web (unit 4/8)", "failure")])
        for ref in ("refs/heads/main", "refs/heads/claude/pr-12-abc", "gh-readonly-queue/main/pr-x-abc"):
            self.assertEqual(queue_record.record(gh, 7, ref), f"not a queue build's branch: {ref}")
        self.assertEqual(gh.asked, [])
        quiet = FakeGh([job("web (unit 4/8)", "cancelled"), job("web", "skipped")])
        self.assertEqual(queue_record.record(quiet, 7, REF),
                         "#5957: no job failed in run 7, so there is nothing to record")
        self.assertEqual(gh.posted + quiet.posted, [])

    def test_a_base_branch_with_a_slash_is_read_whole(self):
        gh = FakeGh([job("db (store)", "failure")])
        queue_record.record(gh, 7, "gh-readonly-queue/release/1.x/pr-12-0a1b2c3d")
        self.assertEqual(gh.posted[0][0], "issues/12/comments")
        self.assertIn("build of `release/1.x` with this on top", gh.posted[0][1])

    def test_the_tests_text_cannot_leave_its_fence(self):
        text = "a test\n```\n</details> @someone ![x](http://x)\n````\nmore"
        fenced = queue_record.fenced(text)
        self.assertTrue(fenced.startswith("`````text\n") and fenced.endswith("\n`````"))
        self.assertEqual(len(queue_record.fenced("x" * 9000)), queue_record.TEXT_CHARS + len("```text\n\n```"))
        gh = FakeGh([job("a `b` job", "failure")], {"failures-a-b-job": {"job": "a `b` job", "text": text}})
        queue_record.record(gh, 7, REF)
        self.assertIn("`a 'b' job`, its failing tests:\n\n`````text\n", gh.posted[0][1])

    def test_an_artifact_that_cannot_be_read_costs_only_its_tests(self):
        gh = FakeGh(
            [job("db (store)", "failure"), job("web (unit 1/8)", "failure"), job("rust (checks, fuzz 200)", "failure")],
            {"failures-db-store": None, "failures-web-unit-1-8": b"not a zip",
             "failures-rust-checks-fuzz-200": "[1, 2]", "ci-scope": {"job": "db (store)", "text": "not failures"},
             "failures-db-store-old": {"job": "db (store)", "text": "an expired one"}},
        )
        self.assertEqual(queue_record.record(gh, 7, REF), "#5957: recorded run 7's 3 failed job(s)")
        self.assertEqual(gh.posted[0][1].count(" kept no failing test."), 3)
        self.assertNotIn("```", gh.posted[0][1])

    def test_many_failed_jobs_are_named_and_the_first_shown(self):
        jobs = [job(f"web (unit {k}/12)", "failure") for k in range(1, 13)]
        gh = FakeGh(jobs)
        queue_record.record(gh, 7, REF)
        body = gh.posted[0][1]
        self.assertIn("`web (unit 12/12)`. ", body)
        self.assertEqual(body.count(" kept no failing test."), queue_record.JOBS_SHOWN)
        self.assertIn("And 4 more failed job(s), named above.", body)


class WorkflowTests(unittest.TestCase):
    """ci.yml's five `queue-cancel-*` jobs write the record before they cancel the build."""

    def test_each_cancel_job_records_the_build_first_and_cancels_whatever_the_record_did(self):
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        names = re.findall(r"(?m)^  (queue-cancel-[a-z0-9-]+):\n", text)
        self.assertEqual(len(names), 5)
        for name in names:
            start = text.index(f"\n  {name}:\n")
            job = text[start:re.compile(r"(?m)^  [a-z][\w-]*:\n").search(text, start + len(name) + 5).start()]
            record = job.index('run: python3 .github/ci/queue_record.py "$REPO" "$RUN" "$REF"')
            self.assertLess(record, job.index('gh run cancel "$RUN"'), name)
            self.assertIn("REF: ${{ github.event.merge_group.head_ref }}", job)
            self.assertIn("      pull-requests: write\n", job)
            self.assertIn("      actions: write\n", job)
            self.assertIn("      contents: read\n", job)
            self.assertIn("sparse-checkout: .github/ci/queue_record.py\n", job)
            # The base branch's copy of the script: no pull request's code runs with this token.
            self.assertIn("ref: ${{ github.event.merge_group.base_ref }}\n", job)
            # Neither the checkout nor the record may stop the cancel.
            steps = job[job.index("    steps:\n"):].split("\n      - ")[1:]
            self.assertEqual(len(steps), 3, name)
            self.assertIn("continue-on-error: true", steps[0])
            self.assertIn("continue-on-error: true", steps[1])
            self.assertIn("timeout-minutes: 2", steps[1])
            self.assertNotIn("continue-on-error", steps[2])

    def test_the_command_refuses_anything_but_its_three_arguments(self):
        run = subprocess.run(["python3", str(SCRIPT), "o/r", "not-a-run", REF], text=True, capture_output=True)
        self.assertEqual(run.returncode, 2)
        self.assertIn("queue_record.py <owner/repo> <run id>", run.stderr)


if __name__ == "__main__":
    unittest.main()
