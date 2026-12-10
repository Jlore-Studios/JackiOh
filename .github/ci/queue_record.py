#!/usr/bin/env python3
"""The record a failed merge-queue build leaves on its pull request (#6042).

    python3 .github/ci/queue_record.py <owner/repo> <run id> <merge group's head ref>

A red build takes its pull request out of the queue and is cancelled (ci.yml's `queue-cancel-*`
jobs, which run this first), and a cancelled build left nothing behind: of 30 cancelled builds read
on 2026-12-08, 18 had failed a job the same change had passed on its pull request, and nobody could
tell a conflict with what merged ahead from a test that fails by chance. So this writes one comment
on the pull request, the one the build's branch names (`gh-readonly-queue/<base>/pr-<n>-<sha>`): the
jobs that failed in the build and, for each that kept them, its failing tests (`failures.json`,
the artifact `failures-<slug>` that .github/actions/failures uploads, #6010). A test that fails in
the queue on two unrelated pull requests in a week can then be found by its name.

One comment a build: it starts with a marker naming the run, and a second `queue-cancel-*` job of the
same run that finds it writes nothing. The tests' text is outside text (a pull request's test names
and output), shown fenced and never read as anything else. Python's standard library and `gh` only,
as on GitHub's runners; bot/tests/test_ci_queue_record.py tests it.
"""

from __future__ import annotations

import io
import json
import re
import subprocess
import sys
import zipfile

#: The build branch of a pull request in the queue, and its number.
BRANCH = re.compile(r"^(?:refs/heads/)?gh-readonly-queue/(?P<base>.+)/pr-(?P<number>\d+)-[0-9a-f]+$")
#: The comment's first line: which build it records.
MARKER = "<!-- queue-build {run} -->"
#: A job's conclusions that count as failed (the bots read a build the same way, `events.QueueBuildFailed`).
FAILED = ("failure", "timed_out")
#: ci.yml's summary jobs: each fails because a job it gathers did, so one is named only when no
#: other job failed. `bot selftest` is a required check that does its own work, so it is no summary.
SUMMARIES = ("rust", "web", "e2e smoke", "e2e all", "db")
#: The jobs that end a failed build, which are cancelled with it.
CANCELS = "cancel the "
#: The artifacts' names' start and the one file each holds (.github/actions/failures).
ARTIFACT = "failures-"
FILE = "failures.json"
#: The most one job's failing tests take here (scripts/failures.py writes at most 4 KB a job).
TEXT_CHARS = 4096
#: The most failed jobs shown with their tests; the rest are named.
JOBS_SHOWN = 8


class Gh:
    """GitHub's REST API through `gh api`."""

    def __init__(self, repo: str):
        self.repo = repo

    def _run(self, args: list[str], data: bytes | None = None) -> bytes:
        return subprocess.run(["gh", "api", *args], input=data, capture_output=True, check=True).stdout

    def get(self, path: str):
        return json.loads(self._run([f"repos/{self.repo}/{path}"]))

    def raw(self, path: str) -> bytes:
        return self._run([f"repos/{self.repo}/{path}"])

    def post(self, path: str, body: dict):
        return json.loads(self._run(["--method", "POST", f"repos/{self.repo}/{path}", "--input", "-"],
                                    json.dumps(body).encode()))


def pages(gh, path: str, key: str | None = None) -> list[dict]:
    """Every item of a paged list."""
    items, page = [], 1
    while True:
        batch = gh.get(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        batch = batch[key] if key else batch
        items += batch
        if len(batch) < 100:
            return items
        page += 1


def failed_jobs(jobs: list[dict]) -> list[dict]:
    """The jobs that failed in the build: those that did work, or the summaries when no other did."""
    failed = [job for job in jobs if job.get("conclusion") in FAILED and not job["name"].startswith(CANCELS)]
    own = [job for job in failed if job["name"] not in SUMMARIES]
    return own or failed


def blocks(gh, run: int) -> dict[str, str]:
    """Each failed job's failing tests in the run, by the job's name; none when they cannot be read."""
    found = {}
    try:
        artifacts = pages(gh, f"actions/runs/{run}/artifacts", "artifacts")
    except (subprocess.CalledProcessError, ValueError, KeyError):
        return found
    for artifact in artifacts:
        if not artifact.get("name", "").startswith(ARTIFACT) or artifact.get("expired"):
            continue
        try:
            data = gh.raw(f"actions/artifacts/{artifact['id']}/zip")
            with zipfile.ZipFile(io.BytesIO(data)) as archive:
                held = json.loads(archive.read(FILE))
            if isinstance(held.get("job"), str) and isinstance(held.get("text"), str):
                found[held["job"]] = held["text"]
        except (subprocess.CalledProcessError, zipfile.BadZipFile, KeyError, ValueError, AttributeError):
            continue
    return found


def fenced(text: str) -> str:
    """Outside text in a fence longer than any run of backticks it holds, so it cannot end it."""
    text = text[:TEXT_CHARS].replace("\r", "")
    longest = max((len(run) for run in re.findall(r"`+", text)), default=0)
    fence = "`" * max(3, longest + 1)
    return f"{fence}text\n{text.strip(chr(10))}\n{fence}"


def tick(name: str) -> str:
    return "`" + name.replace("`", "'") + "`"


def body(run: int, url: str, base: str, failed: list[dict], tests: dict[str, str]) -> str:
    """The comment: the marker, the jobs that failed, and each one's failing tests or its job's link."""
    names = ", ".join(tick(job["name"]) for job in failed) or "a required check, with no failed job to name"
    lines = [
        MARKER.format(run=run),
        f"**The merge queue's build of `{base}` with this on top failed** ([run {run}]({url})): {names}. "
        "A red build takes its pull request out of the queue and its run is cancelled, so what failed "
        "is kept here.",
    ]
    for job in failed[:JOBS_SHOWN]:
        text = tests.get(job["name"], "").strip()
        if text:
            lines += ["", f"{tick(job['name'])}, its failing tests:", "", fenced(text)]
        else:
            link = f" ([its log]({job['html_url']}))" if job.get("html_url") else ""
            lines += ["", f"{tick(job['name'])} kept no failing test{link}."]
    if len(failed) > JOBS_SHOWN:
        lines += ["", f"And {len(failed) - JOBS_SHOWN} more failed job(s), named above."]
    return "\n".join(lines) + "\n"


def record(gh, run: int, ref: str) -> str:
    """Writes the build's record on its pull request, and says what it did."""
    found = BRANCH.match(ref)
    if not found:
        return f"not a queue build's branch: {ref}"
    number, marker = int(found.group("number")), MARKER.format(run=run)
    failed = failed_jobs(pages(gh, f"actions/runs/{run}/jobs?filter=latest", "jobs"))
    if not failed:
        return f"#{number}: no job failed in run {run}, so there is nothing to record"
    if any(comment.get("body", "").startswith(marker) for comment in pages(gh, f"issues/{number}/comments")):
        return f"#{number}: run {run} is recorded already"
    url = f"https://github.com/{gh.repo}/actions/runs/{run}"
    gh.post(f"issues/{number}/comments", {"body": body(run, url, found.group("base"), failed, blocks(gh, run))})
    return f"#{number}: recorded run {run}'s {len(failed)} failed job(s)"


def main(argv: list[str]) -> int:
    if len(argv) != 4 or not argv[2].isdigit():
        print(__doc__, file=sys.stderr)
        return 2
    print(record(Gh(argv[1]), int(argv[2]), argv[3]))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except subprocess.CalledProcessError as error:
        print(f"queue_record.py: {error.stderr.decode('utf-8', 'replace').strip() or error}", file=sys.stderr)
        sys.exit(1)
