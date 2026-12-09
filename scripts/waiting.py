#!/usr/bin/env python3
"""The open issues a workflow opened that wait on a person, oldest first (#6078).

    python3 scripts/waiting.py --issues issues.json --people "ann,bo" --plan plan.json > list.md

spec-fold.yml's daily job runs it. Two "could not open" alerts sat 7.3 and 4.8 days with nobody
named (#3872, #5711) and a dead token's issue five days with both people named (#5667): nothing
listed what waited, and nothing said so again. This lists them and says so twice.

`--issues` is `gh issue list --json number,title,url,createdAt,author,labels,assignees,comments` for
the open issues labelled `human` or `human required`. One waits here when the Actions app opened it
(its author is a bot: a person's own issue, and one a bot account opened in a run of its own, are
not a workflow's). The list goes to stdout as Markdown, oldest first, and `--plan` gets what the
job does next:

    {"waiting": [{"number", "title", "url", "days", "assignees"}],
     "assign": [{"number", "login"}],      an issue nobody is assigned to gets the people
     "comments": [{"number", "body"}]}     one comment as an issue passes each of NUDGE_DAYS

A comment carries a hidden mark for its day count, so each is posted once, and an issue first seen
past both gets the later one alone.

A known ceiling: an issue's wait is counted from the day it opened, not the day it was labelled for a
person, so one a bot worked on before it stopped reads up to that long too old. The label's own
time is in the issue's timeline (`labeled` events): read it there when a day's error matters.
"""

from __future__ import annotations

import argparse
import datetime
import json
import pathlib
import sys

#: The labels that say an issue waits on a person.
LABELS = ("human", "human required")
#: The days waited at which an issue says so again, once each (#6078's two numbers).
NUDGE_DAYS = (2, 5)
#: The hidden mark a comment for a day count carries.
MARK = "<!-- waiting: {days} -->"
SECONDS_A_DAY = 86400


def parse_time(text: str) -> datetime.datetime:
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))


def waits(issue: dict) -> bool:
    """Whether a workflow opened this issue and it is labelled for a person."""
    labelled = any(label.get("name") in LABELS for label in issue.get("labels") or [])
    return labelled and bool((issue.get("author") or {}).get("is_bot"))


def waiting(issues: list[dict], now: datetime.datetime) -> list[dict]:
    """The issues that wait, oldest first, each with the whole days it has waited."""
    found = []
    for issue in issues:
        if not waits(issue):
            continue
        days = int((now - parse_time(issue["createdAt"])).total_seconds() // SECONDS_A_DAY)
        found.append({**issue, "days": max(days, 0)})
    return sorted(found, key=lambda issue: (issue["createdAt"], issue["number"]))


def logins(text: str) -> list[str]:
    """The logins a list holds, commas or spaces between them."""
    return [login for login in text.replace(",", " ").split() if login]


def due(issue: dict) -> int | None:
    """The day count this issue is said again for today: the largest of NUDGE_DAYS it has passed,
    unless that one, or a later one, was said already."""
    passed = [days for days in NUDGE_DAYS if issue["days"] >= days]
    if not passed:
        return None
    said = "\n".join(comment.get("body") or "" for comment in issue.get("comments") or [])
    if any(MARK.format(days=days) in said for days in NUDGE_DAYS if days >= passed[-1]):
        return None
    return passed[-1]


def plan(issues: list[dict], now: datetime.datetime, people: list[str]) -> dict:
    listed, assign, comments = [], [], []
    for issue in waiting(issues, now):
        names = [who["login"] for who in issue.get("assignees") or []]
        if not names:
            assign += [{"number": issue["number"], "login": login} for login in people]
            names = list(people)
        listed.append({"number": issue["number"], "title": issue["title"], "url": issue.get("url", ""),
                       "days": issue["days"], "assignees": names})
        days = due(issue)
        if days is None:
            continue
        who = " ".join(f"@{name}" for name in names) or "Nobody is assigned, and `HUMAN_ALERT_ASSIGNEES` lists nobody:"
        comments.append({"number": issue["number"], "body": "\n".join([
            f"{who} this has waited on a person for {issue['days']} days, since {issue['createdAt'][:10]}.",
            "",
            "`spec-fold.yml`'s daily run lists every issue a workflow opened that waits on one, oldest first, "
            f"and says so here once at {NUDGE_DAYS[0]} days and once at {NUDGE_DAYS[1]} (#6078).",
            "",
            MARK.format(days=days),
        ])})
    return {"waiting": listed, "assign": assign, "comments": comments}


def render(listed: list[dict]) -> str:
    if not listed:
        return "### No issue a workflow opened waits on a person\n"
    rows = [f"### {len(listed)} issue(s) a workflow opened wait on a person, oldest first", "",
            "| Days | Issue | Assigned to |", "| ---: | --- | --- |"]
    for issue in listed:
        title = issue["title"].replace("|", "/")
        who = ", ".join(f"@{name}" for name in issue["assignees"]) or "**nobody**"
        rows.append(f"| {issue['days']} | [#{issue['number']}]({issue['url']}) {title} | {who} |")
    return "\n".join(rows) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--issues", required=True, type=pathlib.Path)
    parser.add_argument("--people", default="", help="HUMAN_ALERT_ASSIGNEES: who an unassigned issue gets")
    parser.add_argument("--plan", required=True, type=pathlib.Path)
    parser.add_argument("--now", default="", help="an ISO time, for the tests; the clock otherwise")
    args = parser.parse_args(argv)
    now = parse_time(args.now) if args.now else datetime.datetime.now(datetime.timezone.utc)
    made = plan(json.loads(args.issues.read_text(encoding="utf-8")), now, logins(args.people))
    args.plan.write_text(json.dumps(made, indent=2) + "\n", encoding="utf-8")
    sys.stdout.write(render(made["waiting"]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
