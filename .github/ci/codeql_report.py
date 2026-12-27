#!/usr/bin/env python3
"""CodeQL's report (#9289): one issue for each new high-severity code scanning alert.

    python3 .github/ci/codeql_report.py --repo <owner/name>

codeql.yml runs this after its scans. It reads the open CodeQL alerts on `main` and files those that
are all of:

- critical or high by security severity (SEVERITIES);
- new: first seen at CUTOFF or later, so the backlog open when this shipped is never filed;
- not in test code, by GitHub's own classification of the file (TEST);
- not filed yet: no issue the workflows opened, open or closed, holds the alert's marker. Only their
  own issues count, since anyone may open one here with a marker in it and hide an alert.

Each is an issue of its own, queued for the night bot (BOT_LABELS): its model job reads the alert with its
own token and keeps it to itself (bot/README.md, Code scanning alerts). More than CAP in one run are one
issue that links them all, for a person (PERSON_LABELS) to sort.

The repository, its issues and its runs' logs and summaries are public, and the alerts are not. So
this writes an alert's number, its severity and its link, which only people with write access can
open, and nothing else of it: no rule, path, line, message or snippet, in an issue or in what it
prints. `new_alerts` keeps the number and the severity alone, so nothing after it holds the rest, and
a failed request prints its status, never its answer.

Python's standard library only; bot/tests/test_codeql_report.py tests it.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from typing import Any, Callable, NamedTuple

TOOL = "CodeQL"
REF = "refs/heads/main"
SEVERITIES = ("critical", "high")
# GitHub's classification of an alert in test code.
TEST = "test"
# When an alert must have been first seen to be new. Every scan to 2026-12-25 11:00 UTC is the backlog:
# the last before this shipped, codeql.yml's first, ended at 10:54.
CUTOFF = "2026-12-25T11:00:00Z"
# The most alerts one run files as issues of their own.
CAP = 10
# The most alerts one issue links, so its body stays under GitHub's 65,536 characters; the next run files
# the rest.
LISTED = 300
BOT_LABELS = ("architecture", "bot:build")
PERSON_LABELS = ("architecture", "human")
# Who opens these issues: codeql.yml's GITHUB_TOKEN, as REST's `user.login`.
AUTHOR = "github-actions[bot]"
# Marks an issue with an alert it is about.
MARKER = "<!-- codeql-alert: %d -->"
MARKED = re.compile(r"<!-- codeql-alert: (\d+) -->")
# How many alerts or issues one request asks for, GitHub's most.
PAGE = 100

Run = Callable[..., str]


class Alert(NamedTuple):
    number: int
    severity: str


def gh(*args: str) -> str:
    done = subprocess.run(["gh", *args], capture_output=True, text=True)
    if done.returncode != 0:
        status = re.search(r"HTTP \d+", done.stderr)
        raise SystemExit(f"gh {args[0]} failed ({status.group(0) if status else f'exit {done.returncode}'})")
    return done.stdout


def pages(run: Run, path: str) -> list[dict[str, Any]]:
    """Every page of a REST list, as one list."""
    return [item for page in json.loads(run("api", "--paginate", "--slurp", path)) for item in page]


def open_alerts(run: Run, repo: str) -> list[dict[str, Any]]:
    return pages(run, f"repos/{repo}/code-scanning/alerts?tool_name={TOOL}&state=open&ref={REF}&per_page={PAGE}")


def filed(run: Run, repo: str) -> set[int]:
    """The alerts an issue is about, open or closed. Read from the issue list and not from search, whose
    index is minutes behind; each issue is newer than CUTOFF, so older ones are not asked for."""
    creator = AUTHOR.replace("[", "%5B").replace("]", "%5D")
    issues = pages(run, f"repos/{repo}/issues?state=all&creator={creator}&since={CUTOFF}&per_page={PAGE}")
    return {int(number) for issue in issues if issue["user"]["login"] == AUTHOR
            for number in MARKED.findall(issue.get("body") or "")}


def new_alerts(alerts: list[dict[str, Any]], already: set[int]) -> list[Alert]:
    """The alerts to file, oldest first, and of each only what may be public."""
    found = []
    for alert in alerts:
        severity = alert["rule"].get("security_severity_level")
        classes = (alert.get("most_recent_instance") or {}).get("classifications") or []
        if (severity in SEVERITIES and alert["created_at"] >= CUTOFF and TEST not in classes
                and alert["number"] not in already):
            found.append(Alert(int(alert["number"]), severity))
    return sorted(found)


def link(repo: str, alert: Alert) -> str:
    return f"{os.environ.get('GITHUB_SERVER_URL', 'https://github.com')}/{repo}/security/code-scanning/{alert.number}"


def issue_text(repo: str, alerts: list[Alert], run_url: str) -> tuple[str, str]:
    """The title and the body of the issue about `alerts`."""
    if len(alerts) == 1:
        [alert] = alerts
        title = f"Patch: fix code scanning alert {alert.number} ({alert.severity} severity)"
        opening = f"CodeQL's daily scan of `main` found a new {alert.severity}-severity alert:"
    else:
        counts = ", ".join(f"{n} {s}" for s in SEVERITIES if (n := sum(a.severity == s for a in alerts)))
        title = f"Patch: fix {len(alerts)} new code scanning alerts ({counts})"
        opening = f"CodeQL's daily scan of `main` found {len(alerts)} new alerts ({counts}):"
    return title, "\n".join([
        opening, "",
        *(f"- [Alert {a.number}]({link(repo, a)}), {a.severity}" for a in alerts), "",
        "Only people with write access can open an alert, and this issue is public: do not write here what is wrong "
        "or where until the fix is on `main`.", "",
        "Fix each alert, or dismiss it there with a reason, then close this. An alert is filed once, so closing this is final.", "",
        *(MARKER % a.number for a in alerts), "", "---",
        f"_Filed by `.github/ci/codeql_report.py` ([the scan's run]({run_url}), #9289)._"])


def assignees() -> list[str]:
    """`gh issue create`'s flag that assigns the issue as it opens (#6078): the people the repository
    variable HUMAN_ALERT_ASSIGNEES lists, which codeql.yml hands over as ASSIGNEES."""
    who = os.environ.get("ASSIGNEES", "").strip()
    return ["--assignee", who] if who else []


def report(run: Run, repo: str, run_url: str) -> list[str]:
    """Files the new alerts, and says what it filed, a line each."""
    alerts = new_alerts(open_alerts(run, repo), filed(run, repo))
    if not alerts:
        return ["No new critical or high alert to file."]
    groups = [[alert] for alert in alerts] if len(alerts) <= CAP else [alerts[:LISTED]]
    lines = []
    for group in groups:
        title, body = issue_text(repo, group, run_url)
        many = len(group) > 1
        labels = [arg for label in (PERSON_LABELS if many else BOT_LABELS) for arg in ("--label", label)]
        who = assignees() if many else []
        url = run("issue", "create", "--repo", repo, "--title", title, "--body", body, *labels, *who)
        lines.append(f"Opened {url.strip()} for {len(group)} new alert(s).")
    if len(alerts) > LISTED:
        lines.append("The next run files the rest.")
    return lines


def main(argv: list[str], run: Run = gh) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--repo", required=True)
    args = parser.parse_args(argv)
    print("\n".join(report(run, args.repo, os.environ.get("RUN_URL", ""))))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
