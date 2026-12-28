#!/usr/bin/env python3
"""The super run's standing findings: a name and an age for each report-only failure (#6077).

The report-only jobs of `.github/workflows/super.yml` (fuzz, the AI's gates, the daily tests,
coverage, the notebooks) hold neither staging nor production, so until this nothing said how long
one of their findings had stood: six issues in a row reported one red fuzz seed, each handed to the
night bot as a new planning run. A finding now has a key that lasts from one run to the next
(scripts/failures.py writes them into each job's `findings.json`; a job that failed with none is
its own finding, `job <name>`), and the issue titled FINDINGS_TITLE holds one table of them, which
each run that ran those jobs updates in place:

    python3 scripts/findings.py update --body <the issue's body> --failures <dir> --jobs <tsv> \
        --failed <names> --run-id <id> --date <YYYY-MM-DD> --runs-url <…/actions/runs> --out <json>

  --body      the body of the newest issue with that title, open or closed, or no file: the table
              is read back from the state it holds, so a successor issue carries the ages on
  --failures  the run's downloaded `failures-*` artifacts: a folder each, or a lone one's files in <dir> itself,
              where actions/download-artifact puts them
  --jobs      this attempt's jobs, a line each: `<conclusion>\\t<name>`
  --failed    the report-only jobs that ended badly, a name a line

It writes {"section", "standing", "new", "unhanded", "cleared", "untracked", "oldest_days"}:
`section` is the table with its state, which super.yml's `report` puts in the issue's body.

The rules (`update`):
  - a finding seen again keeps its first run and counts one more;
  - one not seen leaves after CLEAR_AFTER_RUNS runs running in which its job ran and it was not
    among that job's findings. A run in which its job was skipped or cancelled, or failed and left
    no list (it never reached its tests) or a cut one, says nothing about it;
  - a new one is marked new, and `unhanded` lists the findings nobody was handed yet: the report
    hands the issue to the night bot only for those, so a successor issue that carries only
    findings already handed over is no new planning run. `handed` marks them once it has.
  - at most FINDINGS_KEPT are kept, the oldest first; the rest are counted, not tracked.

`python3 scripts/findings.py handed --body <file>` prints that body with every finding marked
handed over. `python3 scripts/findings.py line …` prints the run's one line for the data branch the
alerts use (#6009): its date, commit, whether the gating half passed, how many findings stand and
the oldest one's age in days.

After how many days a standing finding holds a promotion: never (the owners' call on #6077 step 5,
2026-12-18, recorded in super.yml's header), and nothing reads `oldest_days` to hold anything.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import date
from pathlib import Path

#: A finding leaves the table once this many runs running did not see it (#6077).
CLEAR_AFTER_RUNS = 3
#: The most findings the table keeps: about 450 characters each, table row and state together,
#: inside an issue body's 65,536.
FINDINGS_KEPT = 100
#: The file each job's keys are in, beside failures.json (scripts/failures.py KEYS_FILE).
KEYS_FILE = "findings.json"

START = "<!-- findings:start -->"
END = "<!-- findings:end -->"
STATE = re.compile(r"<!-- findings-state: (.*?) -->", re.S)


def read_state(body: str) -> list[dict]:
    """The findings an issue's body holds, or none: a body with no state starts the table afresh."""
    m = STATE.search(body or "")
    if not m:
        return []
    try:
        state = json.loads(m.group(1))
    except ValueError:
        return []
    found = state.get("findings") if isinstance(state, dict) else None
    return [f for f in found or [] if isinstance(f, dict) and isinstance(f.get("key"), str)]


def job_key(job: str) -> str:
    """The key of a job that failed with no finding of its own name."""
    return f"job {job}"


def seen_in(failures: Path, failed: list[str]) -> tuple[dict[str, list[str]], set[str], set[str]]:
    """This run's findings by job, the jobs that left a list, and those whose list was cut."""
    lists: dict[str, dict] = {}
    if failures.is_dir():
        for path in sorted([*failures.glob(KEYS_FILE), *failures.glob(f"*/{KEYS_FILE}")]):
            try:
                doc = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if isinstance(doc, dict) and isinstance(doc.get("job"), str) and isinstance(doc.get("keys"), list):
                lists[doc["job"]] = doc
    seen: dict[str, list[str]] = {}
    for job in failed:
        keys = [k for k in lists.get(job, {}).get("keys", []) if isinstance(k, str) and k]
        seen[job] = keys or [job_key(job)]
    listed = {job for job in failed if lists.get(job, {}).get("keys")}
    cut = {job for job in failed if lists.get(job, {}).get("more")}
    return seen, listed, cut


def update(prior: list[dict], seen: dict[str, list[str]], jobs: dict[str, str], listed: set[str], cut: set[str],
           run: int, day: str) -> dict:
    """The table after a run: `findings`, and the keys `new`, `cleared` and left `untracked`."""
    by_key = {f["key"]: dict(f) for f in prior}
    new: list[str] = []
    now: dict[str, str] = {}
    for job, keys in seen.items():
        for k in keys:
            now.setdefault(k, job)
    for k, job in now.items():
        f = by_key.get(k)
        if f is None:
            by_key[k] = {"key": k, "job": job, "first": [day, run], "last": [day, run], "runs": 1, "missed": 0,
                         "handed": False}
            new.append(k)
        else:
            f.update(job=job, last=[day, run], runs=int(f.get("runs", 1)) + 1, missed=0)
    cleared: list[str] = []
    for k, f in list(by_key.items()):
        if k in now:
            continue
        if not_seen(f.get("job", ""), jobs, listed, cut):
            f["missed"] = int(f.get("missed", 0)) + 1
            if f["missed"] >= CLEAR_AFTER_RUNS:
                cleared.append(k)
                del by_key[k]
    findings = sorted(by_key.values(), key=lambda f: (f["first"][0], f["first"][1], f["key"]))
    untracked = [f["key"] for f in findings[FINDINGS_KEPT:]]
    findings = findings[:FINDINGS_KEPT]
    return {"findings": findings, "new": [k for k in new if k not in untracked], "cleared": cleared,
            "untracked": untracked}


def not_seen(job: str, jobs: dict[str, str], listed: set[str], cut: set[str]) -> bool:
    """Whether a run says a finding of `job` is gone, when it was not among the run's findings."""
    if not jobs:
        return False  # the run's jobs could not be read
    how = jobs.get(job)
    if how is None or how == "success":
        return True  # the job passed, or the run has no such job any more
    # It failed: only a whole list of what it found says this one was not among them.
    return how == "failure" and job in listed and job not in cut


def days_between(first: str, day: str) -> int:
    return (date.fromisoformat(day) - date.fromisoformat(first)).days


def oldest_days(findings: list[dict], day: str) -> int | None:
    return max((days_between(f["first"][0], day) for f in findings), default=None)


def render(findings: list[dict], new: list[str], untracked: int, day: str, runs_url: str) -> str:
    """The section of the issue's body: the table a person reads, and the state the next run reads."""
    def seen(at: list) -> str:
        return f"{at[0]}, [run {at[1]}]({runs_url}/{at[1]})"

    def note(f: dict) -> str:
        if f["key"] in new:
            return "new"
        missed = int(f.get("missed", 0))
        return f"not seen in {missed} run(s)" if missed else ""

    lines = [START]
    if findings:
        oldest = findings[0]["first"][0]
        lines += [
            f"**{len(findings)} standing finding(s)**, the oldest first seen {oldest}, {days_between(oldest, day)} day(s) "
            f"before {day}. One leaves once {CLEAR_AFTER_RUNS} runs running did not see it. `scripts/findings.py` "
            "keeps this table from run to run, so an edit here is overwritten.",
            "",
            "| Finding | Job | First seen | Last seen | Runs seen in | |",
            "|---|---|---|---|---|---|",
        ]
        lines += [f"| `{f['key']}` | {str(f.get('job', '')).replace('|', '/')} | {seen(f['first'])} | {seen(f['last'])} "
                  f"| {f.get('runs', 1)} | {note(f)} |" for f in findings]
        if untracked:
            lines += ["", f"… and {untracked} more this run, not tracked: the table keeps {FINDINGS_KEPT}, the oldest first."]
    else:
        lines.append("No finding stands.")
    lines += ["", state_comment(findings), END]
    return "\n".join(lines)


def state_comment(findings: list[dict]) -> str:
    state = json.dumps({"v": 1, "findings": findings}, ensure_ascii=False, separators=(",", ":"))
    # Nothing in the state can close the comment it is in.
    state = state.replace("<", "\\u003c").replace(">", "\\u003e")
    return f"<!-- findings-state: {state} -->"


def mark_handed(body: str) -> str:
    """The body with every finding marked handed over; the table a person reads stays as it is."""
    findings = read_state(body)
    for f in findings:
        f["handed"] = True
    comment = state_comment(findings)
    return STATE.sub(lambda _: comment, body, count=1)


def run_line(day: str, run: int, sha: str, halves: str, gating: str, standing: int | None, oldest: int | None) -> str:
    """A run's line for the data branch: the gating half's result is `passed`, `failed` or `not run`."""
    return json.dumps({"date": day, "run": run, "commit": sha, "halves": halves, "gating": gating,
                       "findings": standing, "oldest_days": oldest}, separators=(",", ":"))


def read(path: str | None) -> str:
    return Path(path).read_text(encoding="utf-8") if path and Path(path).is_file() else ""


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    up = commands.add_parser("update")
    up.add_argument("--body")
    up.add_argument("--failures", type=Path, required=True)
    up.add_argument("--jobs", required=True)
    up.add_argument("--failed", required=True)
    up.add_argument("--run-id", type=int, required=True)
    up.add_argument("--date", required=True)
    up.add_argument("--runs-url", required=True)
    up.add_argument("--out", required=True)
    handed = commands.add_parser("handed")
    handed.add_argument("--body", required=True)
    line = commands.add_parser("line")
    line.add_argument("--date", required=True)
    line.add_argument("--run-id", type=int, required=True)
    line.add_argument("--commit", required=True)
    line.add_argument("--halves", required=True)
    line.add_argument("--gating", required=True, choices=["passed", "failed", "not run"])
    line.add_argument("--result", help="`update`'s --out, when this run updated the table")
    args = parser.parse_args(argv)

    if args.command == "update":
        failed = [name for name in read(args.failed).split("\n") if name.strip()]
        jobs: dict[str, str] = {}
        for row in read(args.jobs).split("\n"):
            how, _, name = row.partition("\t")
            if name:
                jobs[name] = how
        seen, listed, cut = seen_in(args.failures, failed)
        after = update(read_state(read(args.body)), seen, jobs, listed, cut, args.run_id, args.date)
        findings = after["findings"]
        result = {
            "section": render(findings, after["new"], len(after["untracked"]), args.date, args.runs_url),
            "standing": len(findings),
            "new": after["new"],
            "unhanded": [f["key"] for f in findings if not f.get("handed")],
            "cleared": after["cleared"],
            "untracked": len(after["untracked"]),
            "oldest_days": oldest_days(findings, args.date),
            "clear_after": CLEAR_AFTER_RUNS,
        }
        Path(args.out).write_text(json.dumps(result, ensure_ascii=False), encoding="utf-8")
        print(f"{len(findings)} standing, {len(after['new'])} new, {len(after['cleared'])} cleared")
        return 0
    if args.command == "handed":
        print(mark_handed(read(args.body)))
        return 0
    standing = oldest = None
    if args.result and Path(args.result).is_file():
        result = json.loads(read(args.result))
        standing, oldest = result["standing"], result["oldest_days"]
    print(run_line(args.date, args.run_id, args.commit, args.halves, args.gating, standing, oldest))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
