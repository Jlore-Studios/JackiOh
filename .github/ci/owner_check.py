#!/usr/bin/env python3
"""The two owners' daily check (#6036): which guarded workflow's scheduled run was skipped.

    python3 .github/ci/owner_check.py --repo <owner/name> [--post]

Every job of a guarded workflow opens with an `if:` on PIPELINE_OWNER or RELEASE_LINE_OWNER
(infra/README.md, The two owners), so where a variable reads `false` the run ends as skipped: no
runner, no failure, no issue. That is right in a copy of this repository and silent here, where a
variable set to `false` by mistake (a Terraform apply gone wrong, a hand in the settings) stops every
deploy, promotion or bot run without a word. owner-check.yml runs this daily; it only reads, and
carries no guard itself, since it must run when a variable reads `false`.

A workflow is lost when all three hold:

- its newest finished scheduled run ended as skipped;
- an earlier scheduled run of it did something (ended any way in DID), so this repository ran it
  once: a copy that set the variables to `false` from the start has no such run, and nothing is filed
  there;
- no issue of this check, open or closed, was opened since that earlier run: a person who was told
  and closed the issue has ruled (the pipeline moved, a switch was turned off on purpose).

It prints a Markdown report for the job's summary. With --post it files one issue for a person
(LABELS, assigned to ASSIGNEES as it opens, #6078), naming each lost workflow, its variable and what the variable reads now; while one is open
it comments there only for a workflow the thread does not name yet. One open at a time.

The workflows and their variables are read from .github/workflows/ in the working directory: a
workflow with a `schedule:` whose jobs name a variable in GUARD. bot/go/tests/pipeline_owner_test.go
holds every workflow to its guard. Python's standard library only; bot/tests/test_owner_check.py
tests it.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any, Callable

VARIABLES = ("PIPELINE_OWNER", "RELEASE_LINE_OWNER")
GUARD = re.compile(r"vars\.(%s) != 'false'" % "|".join(VARIABLES))
SCHEDULE = re.compile(r"(?m)^  schedule:\s*$")
# Every way a run can end but skipped: a workflow with one of these ran here.
DID = ("success", "failure", "cancelled", "timed_out", "startup_failure", "action_required", "neutral", "stale")
TITLE = "CI: a guarded workflow's scheduled run was skipped"
LABELS = ("human", "priority:high")
# Marks what this script posted, and names the workflows a post covers.
MARKER = "<!-- owner-check: %s -->"
MARKED = re.compile(r"<!-- owner-check: ([^>]*?) -->")
FOOTER = "_Posted by `.github/ci/owner_check.py` (`.github/workflows/owner-check.yml`)._"
# How many issues or comments one request asks for, GitHub's most.
PAGE = 100

Api = Callable[[str], Any]


def gh(*args: str) -> str:
    return subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout


def guarded(directory: Path) -> dict[str, list[str]]:
    """{workflow file: the variables its jobs are guarded on}, for each with a `schedule:`."""
    out = {}
    for path in sorted(directory.glob("*.yml")):
        text = path.read_text(encoding="utf-8")
        variables = sorted(set(GUARD.findall(text)))
        if variables and SCHEDULE.search(text):
            out[path.name] = variables
    return out


def newest(api: Api, repo: str, workflow: str, status: str) -> dict[str, Any] | None:
    """The workflow's newest scheduled run with that status, or None."""
    runs = api(f"repos/{repo}/actions/workflows/{workflow}/runs?event=schedule&status={status}&per_page=1")
    runs = runs.get("workflow_runs") or []
    return runs[0] if runs else None


def skipped_since(api: Api, repo: str, workflow: str) -> dict[str, Any] | None:
    """None unless the workflow's newest finished scheduled run was skipped and an earlier one did
    something; then {skipped: that newest run, ran: the newest that did something}."""
    last = newest(api, repo, workflow, "completed")
    if last is None or last.get("conclusion") != "skipped":
        return None
    did = [run for run in (newest(api, repo, workflow, how) for how in DID) if run is not None]
    if not did:
        return None
    return {"skipped": last, "ran": max(did, key=lambda run: run["created_at"])}


def lost(api: Api, repo: str, workflows: dict[str, list[str]]) -> list[dict[str, Any]]:
    out = []
    for name, variables in workflows.items():
        found = skipped_since(api, repo, name)
        if found is not None:
            out.append({"workflow": name, "variables": variables, **found})
    return out


def reads(variable: str, env: dict[str, str]) -> str:
    value = env.get(variable, "")
    return "reads `true`" if value == "true" else f"reads `{value}`" if value else "is not set"


def row(item: dict[str, Any], env: dict[str, str]) -> str:
    variables = "; ".join(f"`{v}` {reads(v, env)}" for v in item["variables"])
    return (f"| `{item['workflow']}` | {variables} | [{item['ran']['created_at'][:10]}]({item['ran']['html_url']})"
            f" ({item['ran'].get('conclusion')}) | [{item['skipped']['created_at'][:10]}]({item['skipped']['html_url']}) |")


def table(items: list[dict[str, Any]], env: dict[str, str]) -> str:
    return "\n".join(["| Workflow | Its variable, now | Last scheduled run that ran | Newest, skipped |", "|---|---|---|---|"]
                     + [row(item, env) for item in items])


def report(items: list[dict[str, Any]], checked: int, env: dict[str, str]) -> str:
    if not items:
        return f"No guarded workflow's scheduled run was skipped ({checked} checked)."
    return f"{len(items)} of {checked} guarded scheduled workflows were skipped:\n\n{table(items, env)}"


def body(items: list[dict[str, Any]], env: dict[str, str], run_url: str) -> str:
    off = sorted({v for item in items for v in item["variables"] if env.get(v) == "false"})
    why = (f"{' and '.join(f'`{v}`' for v in off)} "
           f"{'reads' if len(off) == 1 else 'read'} `false` in this repository's Actions variables, so every job "
           "guarded on it skips: apply `infra/github.tf` (infra/README.md, The two owners), or set it to `true` by "
           "hand in Settings -> Secrets and variables -> Actions -> Variables."
           if off else
           "Neither variable reads `false` now, so either one was turned off and back on, and the runs below were "
           "missed, or a workflow's own condition skipped it: open the skipped run.")
    return "\n".join([
        "These workflows' newest scheduled run ended as skipped, though each ran here before: nothing they do (a "
        "deploy, a promotion, a bot's run, an alert) has happened since, and no other issue says so "
        f"([the check's run]({run_url}), #6036).", "", table(items, env), "", why, "",
        "If this repository no longer owns them (the pipeline moved), close this: the check files nothing more for "
        "a workflow until it runs here again.", "",
        MARKER % " ".join(item["workflow"] for item in items), "", "---", FOOTER])


def post(repo: str, items: list[dict[str, Any]], env: dict[str, str], run_url: str,
         issues: list[dict[str, Any]], comments: Callable[[int], list[str]], *, dry_run: bool,
         run: Callable[..., str] = gh) -> str:
    """Files `items`: `issues` are this check's, open and closed, as {number, state, created_at, body};
    `comments(number)` are an open one's comment bodies."""
    if not items:
        return "nothing to file"
    mine = [i for i in issues if i["title"] == TITLE]
    still_open = [i for i in mine if i["state"] == "open"]
    if still_open:
        number = still_open[0]["number"]
        named = set()
        for text in [still_open[0].get("body") or "", *comments(number)]:
            for names in MARKED.findall(text):
                named.update(names.split())
        new = [item for item in items if item["workflow"] not in named]
        if not new:
            return f"#{number} is open and names every one, so nothing new is filed"
        text = "\n".join(["Skipped since, too:", "", table(new, env), "",
                          MARKER % " ".join(item["workflow"] for item in new), "", "---", FOOTER])
        if not dry_run:
            run("issue", "comment", str(number), "--repo", repo, "--body", text)
        return f"{'(dry run) would comment' if dry_run else 'commented'} on #{number}: " + \
            ", ".join(item["workflow"] for item in new)
    told = max((i["created_at"] for i in mine), default="")
    fresh = [item for item in items if item["ran"]["created_at"] > told]
    if not fresh:
        return "a person closed this check's issue since each last ran, so nothing is filed"
    if dry_run:
        return f"(dry run) would open {TITLE!r}, labelled {', '.join(LABELS)}:\n\n{body(items, env, run_url)}"
    args = ["issue", "create", "--repo", repo, "--title", TITLE, "--body", body(items, env, run_url)]
    for label in LABELS:
        args += ["--label", label]
    args += assignees()
    return f"opened {run(*args).strip()}"


def assignees() -> list[str]:
    """`gh issue create`'s flag that assigns the issue as it opens (#6078): the people the repository
    variable HUMAN_ALERT_ASSIGNEES lists, which owner-check.yml hands over as ASSIGNEES. None when it
    lists nobody: scripts/waiting.py's daily list assigns them once it does."""
    who = os.environ.get("ASSIGNEES", "").strip()
    return ["--assignee", who] if who else []


def filed(repo: str, run: Callable[..., str] = gh) -> list[dict[str, Any]]:
    """The issues whose title holds this check's, open and closed; `post` keeps the exact ones."""
    title = TITLE.replace('"', '\\"')
    found = json.loads(run("api", "--method", "GET", "search/issues", "-f",
                           f'q=repo:{repo} is:issue in:title "{title}"', "-f", f"per_page={PAGE}"))
    return found.get("items") or []


def comment_bodies(repo: str, number: int, run: Callable[..., str] = gh) -> list[str]:
    """An issue's comments, every page: `--slurp` makes one array of the pages, and gh refuses a `--jq`
    beside it, so the bodies are picked here."""
    pages = json.loads(run("api", "--paginate", "--slurp", f"repos/{repo}/issues/{number}/comments?per_page={PAGE}"))
    return [comment.get("body") or "" for page in pages for comment in page]


def main(argv: list[str], run: Callable[..., str] = gh) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--repo", required=True)
    parser.add_argument("--post", action="store_true")
    parser.add_argument("--workflows", default=".github/workflows")
    args = parser.parse_args(argv)
    env = {v: os.environ.get(v, "") for v in VARIABLES}

    def api(path: str) -> Any:
        return json.loads(run("api", path))

    workflows = guarded(Path(args.workflows))
    items = lost(api, args.repo, workflows)
    print(report(items, len(workflows), env))
    if items:
        print()
        print(post(args.repo, items, env, os.environ.get("RUN_URL", ""), filed(args.repo, run),
                   lambda number: comment_bodies(args.repo, number, run), dry_run=not args.post, run=run))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
