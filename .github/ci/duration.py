#!/usr/bin/env python3
"""CI's time budget (#73, #6033): which jobs of the merge queue's builds run long, and why.

    python3 .github/ci/duration.py --repo <owner/name> --run <run id> [--window N] [--post]

reads CI run <run id> and the merge-queue builds of CI before it, through `gh api`, and prints a
Markdown report (for the job summary). With --post it also files the report: one open issue per slow
job, and one for the full build's ceilings, each commented on at most once a day. ci-duration.yml runs
it after every merge-queue build of CI; a person can dispatch it against any recorded run, without
--post, to read the report alone.

What it measures (#6033):

- The merge queue's builds only. They run on a warm cache with the change's whole scope, so their
  times are the jobs' own work. A pull request's run may be on a cold cache, and `main`'s push run
  after a queue build is mostly jobs with nothing to do (#6039, #6084).
- A job's time by its steps, first start to last end, less the unnamed checkout and artifact steps
  (GITHUB_STEPS): GitHub's services, which no change here speeds up (#1325, #3737, #3815). A job
  that ended other than success, failure or timed out (a cancelled one) is not timed.
- A job is slow when its median over the last WINDOW builds that ran it passes ALERT_MINUTES, never
  on one run: one cold or noisy build counts for one tenth.
- Where a slow job's time goes: compile, read from cargo's own `Finished … in <time>` lines in the
  job's log; the setup steps; and the rest, its tests. The cause is the larger of compile and the rest.
- A full build's size: how many jobs it ran and their runner-minutes (the jobs' own start to end, as
  GitHub bills them), against RUN_JOBS_CEILING and RUNNER_MINUTES_CEILING, the targets of #5998's
  acceptance. A build is full when its `ci-scope` artifact has every line in FULL_SCOPE on. A split
  that keeps every job under the budget but pushes the full build past a ceiling is reported too.

What it files: one open issue per slow job, its shard number dropped (`rust (test tools, wasm 3/8)`
is filed as `rust (test tools, wasm k/K)`), so a re-split does not open another; and one for the full
build's ceilings. An open one gets a comment at most once every COMMENT_HOURS. Each states the
cause and the three ways to fix it in FIXES' order; a person or the planner picks. It queues no bot
and assigns nobody: split alone, every job under the budget grew the job count past what the runners
could take (#6033).

Python's standard library only, as on GitHub's runners; bot/tests/test_ci_duration.py tests it.
"""

from __future__ import annotations

import argparse
import io
import json
import re
import statistics
import subprocess
import sys
import zipfile
from datetime import datetime, timedelta, timezone

# What a fix aims for: every job finishes under this (docs/v0.3.0/SURFACE.md §0, V24).
TARGET_MINUTES = 8
# What gets reported: a job whose median is over this. Above the target on purpose: a job that drifts
# between the two is left alone, and one that trips the alert is fixed back under the target.
ALERT_MINUTES = 10
# How many merge-queue builds a job's median is taken over, this one among them.
WINDOW = 10
# How many merge-queue builds back the window may reach for a job that does not run in every one.
LOOKBACK = 3 * WINDOW
# An open issue gets at most one comment in this many hours.
COMMENT_HOURS = 24
# A full build's ceilings (#5998's acceptance): fewer jobs than the 55 a full run ran on 12-08, and
# at most 240 runner-minutes (235 on 12-08; the owner raised it from 170 on 12-17, #6325).
RUN_JOBS_CEILING = 54
RUNNER_MINUTES_CEILING = 240
# The `ci-scope` lines that make a build full: every Rust test group, the web and the e2e, the
# pieces that make up most of a build's jobs. `full` itself must be on too.
FULL_SCOPE_PREFIXES = ("rust_",)
FULL_SCOPE_LINES = ("full", "clippy", "web", "e2e")
# super.yml's e2e jobs, which CI runs only when a person dispatches it with `e2e: all`, and the
# daily checks a pull request runs at their daily size when its diff touches them (#6013, #6014):
# the daily fuzz's quarters and the daily tests of the sources it changes, in a job per part (#6182),
# slow by design.
EXEMPT_PREFIXES = (
    "e2e component (chrome", "e2e all (", "rust (fuzz, daily size ", "rust (daily tests, ",
)
# The conclusions of a job that ran to an end.
ENDED = ("success", "failure", "timed_out")
# GitHub's own services, timed out of a job: its checkout and its artifact moves (#3737, #3815).
GITHUB_STEPS = re.compile(r"^Run actions/((upload|download)-artifact|checkout)@")
# The setup steps: the runner's and the toolchain's.
SETUP_STEPS = re.compile(r"^(Set up job|Run \./\.github/actions/setup)")
# cargo's own report of a compile: `Finished `test` profile [unoptimized] target(s) in 1m 31s`.
CARGO_FINISHED = re.compile(
    r"Finished\s+`[^`]+` profile.*? in (?:(\d+)h )?(?:(\d+)m )?(\d+(?:\.\d+)?)s\s*$"
)
ANSI = re.compile(r"\x1b\[[0-9;]*m")
# A shard's number, `3/8`, dropped from a job's name when it is filed.
SHARD = re.compile(r"\b\d+/\d+\b")
# Marks what this script posted, so its newest report can be found among a thread's comments.
MARKER = "<!-- ci-duration -->"
FOOTER = "_Posted by `.github/ci/duration.py` (`.github/workflows/ci-duration.yml`)._"
FIXES = (
    "**Share the build** (#6040): compile the test binaries once and let the jobs that run them share "
    "the build, so a slow compile is paid once, not by every job.",
    "**Make the slow test faster**: libtest's log warns of each test still running after 60 seconds; a "
    "test that cannot be made fast belongs in the daily `.github/workflows/super.yml`, not in CI.",
    "**Split**: a count in `scripts/ci-shards.toml` (#3072). A count splits the run, not the compile, "
    f"and each new job pays its own setup and waits for a runner of its own: a full build should run at "
    f"most {RUN_JOBS_CEILING} jobs in at most {RUNNER_MINUTES_CEILING} runner-minutes (#5998).",
)


def parse_time(stamp: str) -> datetime:
    """An API timestamp, `2026-12-08T17:31:11Z`."""
    return datetime.fromisoformat(stamp.replace("Z", "+00:00"))


def clock(seconds: float) -> str:
    """`11m 3s`."""
    seconds = int(round(seconds))
    return f"{seconds // 60}m {seconds % 60}s"


def ended(job: dict) -> bool:
    """Whether a job ran to an end that says how long it takes, and is not exempt."""
    return (
        job.get("started_at") is not None
        and job.get("completed_at") is not None
        and job.get("conclusion") in ENDED
        and not job["name"].startswith(EXEMPT_PREFIXES)
    )


def step_seconds(step: dict) -> float:
    if step.get("started_at") is None or step.get("completed_at") is None:
        return 0.0
    return (parse_time(step["completed_at"]) - parse_time(step["started_at"])).total_seconds()


def job_seconds(job: dict) -> float:
    """A job's own time: its steps' first start to their last end, less GitHub's services."""
    steps = job.get("steps") or []
    starts = [parse_time(s["started_at"]) for s in steps if s.get("started_at")]
    ends = [parse_time(s["completed_at"]) for s in steps if s.get("completed_at")]
    start = min(starts) if starts else parse_time(job["started_at"])
    end = max(ends) if ends else parse_time(job["completed_at"])
    github = sum(step_seconds(s) for s in steps if GITHUB_STEPS.match(s.get("name", "")))
    return max(0.0, (end - start).total_seconds() - github)


def runner_seconds(job: dict) -> float:
    """What a job held a runner for, as GitHub bills it: the job's start to its end."""
    return max(0.0, (parse_time(job["completed_at"]) - parse_time(job["started_at"])).total_seconds())


def group_name(name: str) -> str:
    """The name a job is filed under: its shard number dropped, so every shard shares one issue."""
    return SHARD.sub("k/K", name)


def compile_seconds(log: str) -> float:
    """The time cargo reports compiling in a job's log: the sum of its `Finished … in` lines."""
    total = 0.0
    for line in log.splitlines():
        match = CARGO_FINISHED.search(ANSI.sub("", line))
        if match:
            hours, minutes, seconds = match.groups()
            total += int(hours or 0) * 3600 + int(minutes or 0) * 60 + float(seconds)
    return total


def breakdown(job: dict, log: str | None) -> dict:
    """Where a job's time went: compile (None when its log could not be read), setup and the rest."""
    total = job_seconds(job)
    setup = min(total, sum(step_seconds(s) for s in job.get("steps") or [] if SETUP_STEPS.match(s.get("name", ""))))
    if log is None:
        return {"total": total, "setup": setup, "compile": None, "rest": total - setup, "cause": None}
    built = min(total - setup, compile_seconds(log))
    rest = total - setup - built
    return {"total": total, "setup": setup, "compile": built, "rest": rest, "cause": "compile" if built >= rest else "tests"}


def slow_jobs(runs: list[list[dict]], window: int = WINDOW, alert_seconds: float = ALERT_MINUTES * 60) -> list[dict]:
    """The jobs of runs[0] whose median over the newest `window` runs that ran them passes the alert.

    `runs` is each build's jobs, newest first, runs[0] the build being reported. A job that is not in
    runs[0] is not reported: it was renamed or removed.
    """
    times: dict[str, list[float]] = {}
    for jobs in runs:
        for job in jobs:
            if ended(job):
                seen = times.setdefault(job["name"], [])
                if len(seen) < window:
                    seen.append(job_seconds(job))
    out = []
    for job in runs[0] if runs else []:
        if not ended(job):
            continue
        samples = times[job["name"]]
        median = statistics.median(samples)
        if median > alert_seconds:
            out.append({"job": job, "median": median, "samples": len(samples), "seconds": job_seconds(job)})
    return out


def scope_full(lines: str | None) -> bool:
    """Whether a build's `ci-scope` lines have the whole scope on (FULL_SCOPE_*)."""
    if lines is None:
        return False
    scope = dict(line.split("=", 1) for line in lines.splitlines() if "=" in line)
    wanted = [n for n in scope if n.startswith(FULL_SCOPE_PREFIXES)] + list(FULL_SCOPE_LINES)
    return any(n.startswith(FULL_SCOPE_PREFIXES) for n in scope) and all(scope.get(n) == "true" for n in wanted)


def run_size(jobs: list[dict]) -> tuple[int, float]:
    """How many jobs a build ran and their runner-minutes."""
    ran = [j for j in jobs if ended(j)]
    return len(ran), sum(runner_seconds(j) for j in ran) / 60


def over_ceiling(sizes: list[tuple[int, float]]) -> dict | None:
    """The medians of full builds' sizes (newest first, this build's first), when either is over its ceiling."""
    if not sizes:
        return None
    jobs = statistics.median(s[0] for s in sizes)
    minutes = statistics.median(s[1] for s in sizes)
    if jobs <= RUN_JOBS_CEILING and minutes <= RUNNER_MINUTES_CEILING:
        return None
    return {"jobs": jobs, "minutes": minutes, "builds": len(sizes), "this": sizes[0]}


def job_title(group: str) -> str:
    return f"Patch: CI's {group} job takes over {ALERT_MINUTES} minutes"


def ceiling_title() -> str:
    return "Patch: CI's full merge-queue build is over its job or runner-minute ceiling"


def run_line(run: dict) -> str:
    return f"[CI run {run['id']}]({run['html_url']}) (`{run['head_sha'][:7]}`, {run['event']})"


def job_report(group: str, slow: list[dict], parts: dict, run: dict) -> str:
    """The report for one slow job: each slow shard's median, and where the slowest one's time went."""
    rows = [
        f"| [{s['job']['name'].replace('|', '/')}]({s['job']['html_url']}) | {clock(s['median'])} | {s['samples']} | {clock(s['seconds'])} |"
        for s in slow
    ]
    slowest = max(slow, key=lambda s: s["seconds"])["job"]["name"]
    if parts["compile"] is None:
        where = (
            f"`{slowest}` took {clock(parts['total'])} in this build: {clock(parts['setup'])} of setup and "
            f"{clock(parts['rest'])} of the rest. Its log could not be read, so its compile time is not known."
        )
    else:
        cause = "compile" if parts["cause"] == "compile" else "its tests and the rest of its work"
        where = (
            f"`{slowest}` took {clock(parts['total'])} in this build: **{clock(parts['compile'])} compiling** "
            f"(cargo's own `Finished … in` lines), **{clock(parts['rest'])} on its tests** and the rest, and "
            f"{clock(parts['setup'])} of setup. The cause is **{cause}**."
        )
    fixes = [f"{n}. {fix}" for n, fix in enumerate(FIXES, 1)]
    return "\n".join(
        [
            MARKER,
            f"`{group}` runs over the {ALERT_MINUTES}-minute alert at its median over the last {WINDOW} "
            f"merge-queue builds that ran it (the target is {TARGET_MINUTES}, #73). Reported after {run_line(run)}:",
            "",
            "| Job | Median | Builds | This build |",
            "|---|---|---|---|",
            *rows,
            "",
            where,
            "",
            "The ways to fix it, in this order:",
            "",
            *fixes,
            "",
            "A person or the planner picks one. This issue queues no bot.",
            "",
            "---",
            FOOTER,
        ]
    )


def ceiling_report(over: dict, run: dict) -> str:
    jobs, minutes = over["this"]
    return "\n".join(
        [
            MARKER,
            f"CI's full merge-queue builds are over a ceiling, at the median of the last {over['builds']} "
            f"(#5998, #6033). Reported after {run_line(run)}:",
            "",
            "| | Median | This build | Ceiling |",
            "|---|---|---|---|",
            f"| Jobs run | {over['jobs']:g} | {jobs} | {RUN_JOBS_CEILING} |",
            f"| Runner-minutes | {over['minutes']:.1f} | {minutes:.1f} | {RUNNER_MINUTES_CEILING} |",
            "",
            "Every job a build runs waits for a runner of its own and pays its own setup, and the "
            "organization's runners are shared by every run. Fewer, fuller jobs (share the build, #6040) "
            "or faster tests bring it down; another split raises it.",
            "",
            "---",
            FOOTER,
        ]
    )


class Gh:
    """GitHub's REST API through `gh api`."""

    def __init__(self, repo: str):
        self.repo = repo

    def _run(self, args: list[str], data: bytes | None = None) -> bytes:
        return subprocess.run(["gh", "api", *args], input=data, capture_output=True, check=True).stdout

    def get(self, path: str):
        return json.loads(self._run([path.format(repo=self.repo)]))

    def raw(self, path: str) -> bytes:
        return self._run([path.format(repo=self.repo)])

    def post(self, path: str, body: dict):
        out = self._run(["--method", "POST", path.format(repo=self.repo), "--input", "-"], json.dumps(body).encode())
        return json.loads(out)


def all_jobs(gh, run_id: int) -> list[dict]:
    jobs, page = [], 1
    while True:
        batch = gh.get(f"repos/{{repo}}/actions/runs/{run_id}/jobs?per_page=100&page={page}")["jobs"]
        jobs += batch
        if len(batch) < 100:
            return jobs
        page += 1


def queue_builds(gh, run: dict) -> list[dict]:
    """The completed merge-queue builds of CI before `run`, newest first."""
    path = (
        f"repos/{{repo}}/actions/workflows/{run['workflow_id']}/runs"
        f"?event=merge_group&status=completed&per_page={LOOKBACK}"
    )
    earlier = [r for r in gh.get(path)["workflow_runs"] if r["id"] != run["id"] and r["created_at"] <= run["created_at"]]
    return sorted(earlier, key=lambda r: r["created_at"], reverse=True)


def read_log(gh, job: dict) -> str | None:
    try:
        return gh.raw(f"repos/{{repo}}/actions/jobs/{job['id']}/logs").decode("utf-8", "replace")
    except subprocess.CalledProcessError:
        return None


def read_scope(gh, run_id: int) -> str | None:
    """A build's `ci-scope` artifact, its scope.lines, or None when it kept none or it cannot be read."""
    try:
        artifacts = gh.get(f"repos/{{repo}}/actions/runs/{run_id}/artifacts?name=ci-scope")["artifacts"]
        if not artifacts or artifacts[0].get("expired"):
            return None
        data = gh.raw(f"repos/{{repo}}/actions/artifacts/{artifacts[0]['id']}/zip")
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            return archive.read("scope.lines").decode()
    except (subprocess.CalledProcessError, zipfile.BadZipFile, KeyError):
        return None


def open_issues(gh) -> dict[str, dict]:
    """The open issues, by title."""
    out, page = {}, 1
    while True:
        batch = gh.get(f"repos/{{repo}}/issues?state=open&per_page=100&page={page}")
        for issue in batch:
            if "pull_request" not in issue:
                out.setdefault(issue["title"], issue)
        if len(batch) < 100:
            return out
        page += 1


def last_report(gh, issue: dict) -> datetime:
    """When this script last reported on an issue: its newest marked comment, else the issue's opening."""
    newest = parse_time(issue["created_at"])
    page = 1
    while True:
        batch = gh.get(f"repos/{{repo}}/issues/{issue['number']}/comments?per_page=100&page={page}")
        for comment in batch:
            if MARKER in (comment.get("body") or ""):
                newest = max(newest, parse_time(comment["created_at"]))
        if len(batch) < 100:
            return newest
        page += 1


def file_report(gh, issues: dict[str, dict], title: str, body: str, now: datetime) -> str:
    """Opens the issue, or comments on the open one at most once every COMMENT_HOURS. Says which."""
    issue = issues.get(title)
    if issue is None:
        made = gh.post("repos/{repo}/issues", {"title": title, "body": body})
        issues[title] = made
        return f"opened #{made['number']}: {title}"
    since = now - last_report(gh, issue)
    if since < timedelta(hours=COMMENT_HOURS):
        return f"#{issue['number']} was reported on {clock(since.total_seconds())} ago: no comment"
    gh.post(f"repos/{{repo}}/issues/{issue['number']}/comments", {"body": body})
    return f"commented on #{issue['number']}"


def report(gh, run_id: int, window: int = WINDOW, post: bool = False, now: datetime | None = None) -> str:
    """Measures run `run_id` against the queue builds before it; files it with `post`. Returns the summary."""
    now = now or datetime.now(timezone.utc)
    run = gh.get(f"repos/{{repo}}/actions/runs/{run_id}")
    earlier = queue_builds(gh, run) if window > 1 else []
    fetched = {run_id: all_jobs(gh, run_id)}
    names = {j["name"] for j in fetched[run_id] if ended(j)}
    for build in earlier:
        counts = {n: sum(1 for jobs in fetched.values() if any(j["name"] == n and ended(j) for j in jobs)) for n in names}
        if all(c >= window for c in counts.values()):
            break
        fetched[build["id"]] = all_jobs(gh, build["id"])
    runs = list(fetched.values())
    lines = [f"## CI's time budget: {run_line(run)}", ""]
    issues = open_issues(gh) if post else {}

    slow = slow_jobs(runs, window)
    groups: dict[str, list[dict]] = {}
    for s in slow:
        groups.setdefault(group_name(s["job"]["name"]), []).append(s)
    if not groups:
        lines.append(f"No job's median over the last {window} merge-queue builds passes {ALERT_MINUTES} minutes.")
    for group, members in groups.items():
        slowest = max(members, key=lambda s: s["seconds"])["job"]
        body = job_report(group, members, breakdown(slowest, read_log(gh, slowest)), run)
        lines += ["", f"### {job_title(group)}", "", body]
        if post:
            lines += ["", file_report(gh, issues, job_title(group), body, now)]

    lines.append("")
    if run.get("conclusion") == "success" and scope_full(read_scope(gh, run_id)):
        sizes = [run_size(fetched[run_id])]
        for build in earlier[: window - 1]:
            if build.get("conclusion") == "success" and scope_full(read_scope(gh, build["id"])):
                jobs = fetched.get(build["id"]) or all_jobs(gh, build["id"])
                sizes.append(run_size(jobs))
        over = over_ceiling(sizes)
        jobs, minutes = sizes[0]
        lines.append(
            f"This full build ran {jobs} jobs in {minutes:.1f} runner-minutes "
            f"(ceilings {RUN_JOBS_CEILING} and {RUNNER_MINUTES_CEILING}, medians over {len(sizes)} full builds)."
        )
        if over is not None:
            body = ceiling_report(over, run)
            lines += ["", f"### {ceiling_title()}", "", body]
            if post:
                lines += ["", file_report(gh, issues, ceiling_title(), body, now)]
    else:
        lines.append("Not a green full-scope build, so its job count and runner-minutes are not held to the ceilings.")
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--repo", required=True)
    parser.add_argument("--run", required=True, type=int)
    parser.add_argument("--window", type=int, default=WINDOW)
    parser.add_argument("--post", action="store_true")
    args = parser.parse_args(argv)
    sys.stdout.write(report(Gh(args.repo), args.run, args.window, args.post))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
