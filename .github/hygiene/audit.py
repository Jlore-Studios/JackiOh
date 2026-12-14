#!/usr/bin/env python3
"""The weekly hygiene run's report (.github/workflows/hygiene.yml, #6035): what the pipeline's dead
weight looks like this week, for a person to read (#5997, #6001). It is no task: the run's two task
issues, which a bot turns into pull requests, are branches.py's, and this is never folded into them.

  gather SURVEY            the week's facts as JSON: the registered workflows and their files, every
                           run of the last WEEK by workflow, event and how it ended, the scheduled
                           workflows' last green run, the branches that hold a workflow's file and the
                           stale ones (from `branches.py survey`'s SURVEY), and the `cargo jackioh` and
                           server subcommands and HTTP routes nothing in the tree calls
  report AUDIT [PREVIOUS]  the report: each section's items that PREVIOUS (last week's AUDIT) did not
                           list, and a count of the ones it did
  summary AUDIT            every item and every workflow's runs
  issue AUDIT [PREVIOUS]   open the report as `Architecture: weekly hygiene, report, <date>`
                           (`human`, assigned to HUMAN_ALERT_ASSIGNEES' people as
                           it opens, #6078)

The report goes to the run's summary every week. Whether it is also an issue of its own is the owners'
pick (#6035): hygiene.yml opens one only where the repository variable HYGIENE_REPORT_ISSUE is `true`.
Each section lists only what is new since last week's report and counts what is unchanged, so it is
short when nothing moved; last week's facts are the `survey` artifact of the run before. Nothing here
deletes anything: a subcommand or a route with no caller is for a person to rule on (CLAUDE.md rule 13,
#6055). Standard library only; GitHub through the `gh` CLI, as `GH_TOKEN` and `REPO` say, and the tree
from the working directory. `DRY_RUN=true` opens nothing.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from collections import Counter
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, Callable, Iterable
from urllib.parse import quote

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branches  # noqa: E402  (the branch rule and its report, beside this file)

#: How far back the audit looks at runs, and how long a scheduled workflow may go without a green run.
WEEK = timedelta(days=7)
#: The newest runs of the week read per workflow: its breakdown by event, and whether any did something.
SAMPLE = 100
#: The Actions API counts no further than this for a query filtered by `created` (`total_count` stops
#: there), so a window that reaches it is split in two until each half counts, down to `MIN_WINDOW`.
#: Listing every run instead would take over a thousand calls a week, past the token's hourly limit.
COUNT_CAP = 2500
MIN_WINDOW = timedelta(minutes=10)
#: How a run ends when it never did anything: every job skipped, or GitHub refused it before one started.
NEVER_DID = ("skipped", "startup_failure")
#: Every other way a run can end; a workflow with one of these this week did something.
DID = ("success", "failure", "cancelled", "timed_out", "action_required", "neutral", "stale")
#: Scheduled runs read back to find the newest that was not skipped.
SCHEDULED_LOOKBACK = 20
#: The report's title as an issue, before its date; hygiene-delete.yml answers no comment on it, since
#: it holds no box to tick.
TITLE = f"{branches.TITLE}, report"
LABELS = ("architecture", "human")
#: The issue body's limit is 65,536 characters; each section's new items give way first.
SECTION_LIMIT = 9_000

#: The tree the caller scan reads: code and configuration, never Markdown (a mention is not a call).
CODE = re.compile(r"\.(rs|ts|tsx|js|mjs|cjs|py|go|sh|ya?ml|toml|tf|html)$|(^|/)(Dockerfile[^/]*|package\.json"
                  r"|Makefile)$")
#: A file larger than this is generated or data, not a caller.
CODE_MAX_BYTES = 1_000_000
#: Where a caller is only a test: listed beside the item, but it does not count as a caller.
TEST_PATH = re.compile(r"(^|/)(tests?|e2e|cypress|__tests__|testdata|fixtures)/|\.(test|spec|cy)\.\w+$"
                       r"|_test\.go$|(^|/)test_[^/]*\.py$")
COMMENT = re.compile(r"^\s*(//|/\*|\*|#|--)")
ROUTE = re.compile(r'\(\s*"(GET|POST|PUT|PATCH|DELETE)",\s*"(/[^"]*)"')
#: Where each kind of entry point is defined; a caller inside its own crate is its implementation or
#: its tests, not a caller; its Dockerfile, beside them, is one.
TOOLS_MAIN, TOOLS_CRATE = "crates/tools/src/main.rs", re.compile(r"^crates/tools/(src|tests|benches)/")
SERVER_MAIN, SERVER_APP = "crates/server/src/main.rs", "crates/server/src/app.rs"
SERVER_CRATE = re.compile(r"^crates/server/(src|tests|benches)/")


def iso(at: datetime) -> str:
    return at.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def gh(*args: str) -> str:
    return subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout


def gh_json(*args: str) -> Any:
    return json.loads(gh(*args))


# ---- the runs ------------------------------------------------------------------------------------------

Total = Callable[[str], int]


def count(start: datetime, end: datetime, total: Total) -> int:
    """How many runs were created from `start` to `end`, splitting the window while the API's count stops
    at its cap. `total(created)` is `total_count` of one query filtered by `created=…`."""
    n = total(f"{iso(start)}..{iso(end)}")
    if n < COUNT_CAP or end - start <= MIN_WINDOW:
        return n
    mid = start + (end - start) / 2
    return count(start, mid, total) + count(mid + timedelta(seconds=1), end, total)


def runs_api(repo: str, wf_id: int, query: str, jq: str) -> Any:
    return gh_json("api", f"repos/{repo}/actions/workflows/{wf_id}/runs?{query}", "--jq", jq)


def total_of(repo: str, wf_id: int, extra: str = "") -> Total:
    return lambda created: runs_api(repo, wf_id, f"per_page=1&created={quote(created, safe='')}{extra}",
                                    ".total_count")


RUN_JQ = "{id, e: .event, s: .status, c: .conclusion, at: .created_at, url: .html_url}"


def ended(run: dict[str, Any]) -> str:
    """How a run ended, or its status while it has not."""
    return run.get("c") or run.get("s") or "unknown"


def breakdown(runs: Iterable[dict[str, Any]]) -> dict[str, dict[str, int]]:
    """{event: {how it ended: runs}}."""
    out: dict[str, Counter[str]] = {}
    for run in runs:
        out.setdefault(run["e"], Counter())[ended(run)] += 1
    return {event: dict(counts.most_common()) for event, counts in sorted(out.items())}


def breakdown_cell(by_event: dict[str, dict[str, int]]) -> str:
    return "; ".join(f"{event} " + ", ".join(f"{how} {n:,}" for how, n in hows.items())
                     for event, hows in by_event.items())


def did_nothing(sample: list[dict[str, Any]], did: Callable[[str], bool]) -> bool:
    """Whether every run of the week skipped every job or failed before one started: none of the newest
    (`sample`) did anything, and `did(conclusion)` finds no older run of the week that ended any other
    way. Asked only when the sample holds nothing else, so most workflows cost one call."""
    if not sample:
        return False
    if any(run.get("s") != "completed" or run.get("c") not in NEVER_DID for run in sample):
        return False
    return not any(did(conclusion) for conclusion in DID)


def scheduled(text: str) -> bool:
    """Whether a workflow file starts on a schedule."""
    return re.search(r"(?m)^\s+schedule:\s*$", text) is not None


def not_green(history: list[dict[str, Any]], green: dict[str, Any] | None, since: str) -> dict[str, Any] | None:
    """Why a scheduled workflow has not been green for a week, or None: its newest finished scheduled run
    that was not skipped (`history`, newest first, of any date) did not succeed, and neither did any since
    `since` (`green`, its newest successful scheduled run, if any)."""
    latest = next((run for run in history if run.get("s") == "completed" and run.get("c") != "skipped"), None)
    if latest is None or latest.get("c") == "success" or (green is not None and green["at"] >= since):
        return None
    return {"latest": latest, "green": green}


# ---- the callers ---------------------------------------------------------------------------------------

def kebab(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "-", name).lower()


def subcommands(main_rs: str) -> list[str]:
    """The clap subcommands of a `main.rs`'s `enum Command`, as typed on the command line."""
    m = re.search(r"enum Command \{(.*?)\n\}", main_rs, re.S)
    return [kebab(v) for v in re.findall(r"^\s{4}([A-Z]\w*)\s*[(,{]", m.group(1), re.M)] if m else []


def routes(app_rs: str) -> list[tuple[str, str]]:
    return list(dict.fromkeys(ROUTE.findall(app_rs)))


def segments(path: str) -> list[str]:
    return path.split("?", 1)[0].split("#", 1)[0].rstrip(".,;:").split("/")[1:]


def route_score(route: str, used: str) -> int | None:
    """How closely a path the code builds matches a route, or None when it is not that route. A segment
    the two spell alike, or a `${…}` (or an empty last segment the code appends to) against a `:param`,
    scores 2; a literal against a `:param` scores 1, and a `${…}` against a literal 0, so the route that
    names a segment beats the one that takes it as a parameter."""
    want, got = segments(route), segments(used)
    if len(want) != len(got):
        return None
    score = 0
    for w, g in zip(want, got):
        param, built = w.startswith(":"), g in ("", ":p")
        if w == g or (param and built):
            score += 2
        elif param:
            score += 1
        elif not built:
            return None
    return score


def built_path(token: str) -> str:
    """A path as the code spells it, with each `/${…}` segment as `:p` and what a template appends to a
    segment (`${query}`, a `?…`) dropped."""
    return re.sub(r"/\$\{[^}/]*\}?", "/:p", token).split("$", 1)[0]


def route_key(path: str, methods: list[str]) -> str:
    return f"{path} ({', '.join(methods)})"


def scan(files: dict[str, str], tools: list[str], server: list[str], served: list[tuple[str, str]]
         ) -> list[dict[str, Any]]:
    """Each subcommand and route with no caller outside its own crate but a test, with the tests that
    call it. `files` is {path: text} of the tree's code. A route counts as called when the code names its
    path, whatever the method: a client's wrapper (`spendRequest`, a path held in a constant) hides which
    method it sends, so a route served by several methods is called as soon as one is."""
    items: dict[str, dict[str, Any]] = {}
    for cmd in tools:
        items[f"cargo jackioh {cmd}"] = {"crate": TOOLS_CRATE, "calls": set(), "tests": set()}
    for cmd in server:
        items[f"jackioh-server {cmd}"] = {"crate": SERVER_CRATE, "calls": set(), "tests": set()}
    by_path: dict[str, list[str]] = {}
    for method, path in served:
        by_path.setdefault(path, []).append(method)
    for path, methods in by_path.items():
        items[route_key(path, methods)] = {"crate": SERVER_CRATE, "calls": set(), "tests": set()}
    tool_re = {c: re.compile(rf"\bjackioh(?:-tools)?\b[^\n]{{0,60}}?(?<![\w-]){re.escape(c)}(?![\w-])", re.I)
               for c in tools}
    server_re = {c: re.compile(rf"jackioh-server\b[^\n]{{0,60}}?(?<![\w-]){re.escape(c)}(?![\w-])", re.I)
                 for c in server}
    roots = sorted({segments(path)[0] for _, path in served})
    path_re = re.compile(r"/(?:%s)(?![\w-])[^\s\"'`]*" % "|".join(map(re.escape, roots))) if roots else None

    def credit(key: str, path: str) -> None:
        item = items[key]
        if item["crate"].search(path):
            return
        item["tests" if TEST_PATH.search(path) else "calls"].add(path)

    files = {path: text for path, text in files.items() if CODE.search(path)}
    for path, text in files.items():
        for line in text.split("\n"):
            if COMMENT.match(line):
                continue
            if "jackioh" in line.lower():
                for cmd, rx in tool_re.items():
                    if rx.search(line):
                        credit(f"cargo jackioh {cmd}", path)
                for cmd, rx in server_re.items():
                    if rx.search(line):
                        credit(f"jackioh-server {cmd}", path)
            if path_re is None or "/" not in line:
                continue
            for m in path_re.finditer(line):
                used = built_path(m.group(0))
                scores = {p: route_score(p, used) for p in by_path}
                scores = {p: s for p, s in scores.items() if s is not None}
                if not scores:
                    continue
                best = max(scores.values())
                for p, s in scores.items():
                    if s == best:
                        credit(route_key(p, by_path[p]), path)
    # A path built on a variable that holds its stem (`${base}/enter`, `base` being `/api/lobbies/${code}`,
    # or `lobbyPath(code, "enter")`): called where one file names both the stem before its first `:param`
    # and the tail after its last, as a path or a string.
    for p, methods in by_path.items():
        item = items[route_key(p, methods)]
        if item["calls"] or ":" not in p:
            continue
        stem, tail = p.split(":", 1)[0], p.rsplit(":", 1)[1].partition("/")[2]
        if not tail:
            continue
        tail_re = re.compile(rf"""/{re.escape(tail)}(?![\w-])|["'`]{re.escape(tail)}["'`]""")
        for path, text in files.items():
            if stem in text and tail_re.search(text):
                credit(route_key(p, methods), path)
    return [{"key": key, "tests": sorted(item["tests"])} for key, item in items.items() if not item["calls"]]


def tree(root: Path) -> dict[str, str]:
    out = {}
    for path in ls_files(root):
        file = root / path
        if not CODE.search(path) or not file.is_file() or file.stat().st_size > CODE_MAX_BYTES:
            continue
        try:
            out[path] = file.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
    return out


def ls_files(root: Path) -> list[str]:
    return subprocess.run(["git", "ls-files"], cwd=root, check=True, capture_output=True,
                          text=True).stdout.splitlines()


def no_callers(root: Path) -> list[dict[str, Any]]:
    def read(rel: str) -> str:
        return (root / rel).read_text(encoding="utf-8")
    return scan(tree(root), subcommands(read(TOOLS_MAIN)), subcommands(read(SERVER_MAIN)),
                routes(read(SERVER_APP)))


# ---- gathering -----------------------------------------------------------------------------------------

def weekly(repo: str, wf: dict[str, Any], now: datetime) -> None:
    """A workflow's week: how many runs, the newest `SAMPLE` by event and how they ended, and whether it
    did nothing; for one that did nothing, every run of the week counted by event and how it ended."""
    start = now - WEEK
    created = quote(f"{iso(start)}..{iso(now)}", safe="")
    page = runs_api(repo, wf["id"], f"per_page={SAMPLE}&created={created}",
                    f"{{t: .total_count, r: [.workflow_runs[] | {RUN_JQ}]}}")
    sample = page["r"]
    wf["runs"] = page["t"] if page["t"] < COUNT_CAP else count(start, now, total_of(repo, wf["id"]))
    wf["by_event"] = breakdown(sample)
    wf["sampled"] = len(sample) < wf["runs"]
    wf["never_did"] = did_nothing(sample, lambda how: total_of(repo, wf["id"], f"&status={how}")(
        f"{iso(start)}..{iso(now)}") > 0)
    if wf["never_did"]:
        exact = {event: {how: count(start, now, total_of(repo, wf["id"], f"&event={event}&status={how}"))
                         for how in NEVER_DID} for event in wf["by_event"]}
        exact = {event: {how: n for how, n in hows.items() if n} for event, hows in exact.items()}
        rest = wf["runs"] - sum(n for hows in exact.values() for n in hows.values())
        if rest > 0:
            exact["other events"] = {"skipped or startup_failure": rest}
        wf["by_event"], wf["sampled"] = exact, False


def gather(repo: str, survey: dict[str, Any], root: Path, now: datetime) -> dict[str, Any]:
    workflows = []
    page = 1
    while True:
        batch = gh_json("api", f"repos/{repo}/actions/workflows?per_page=100&page={page}",
                        "--jq", "[.workflows[] | {id, name, path, state}]")
        workflows += batch
        if len(batch) < 100:
            break
        page += 1
    since = iso(now - WEEK)
    for wf in workflows:
        file = root / wf["path"]
        wf["file"] = wf["path"].startswith(".github/") and file.is_file()
        wf["branches"] = [] if wf["file"] else holders(wf["path"], survey.get("branches", []))
        wf["scheduled"] = wf["file"] and scheduled(file.read_text(encoding="utf-8"))
        weekly(repo, wf, now)
        wf["not_green"] = None
        if wf["scheduled"] and wf["state"] == "active":
            history = runs_api(repo, wf["id"], f"event=schedule&per_page={SCHEDULED_LOOKBACK}",
                               f"[.workflow_runs[] | {RUN_JQ}]")
            green = runs_api(repo, wf["id"], "event=schedule&status=success&per_page=1",
                             "[.workflow_runs[] | {at: .created_at, url: .html_url}]")
            wf["not_green"] = not_green(history, green[0] if green else None, since)
    return {"repo": repo, "at": iso(now), "since": iso(now - WEEK), "workflows": workflows,
            "branches": [b for b in survey.get("branches", []) if b.get("bucket") in ("candidate", "list")],
            "callers": no_callers(root)}


def holders(path: str, surveyed: list[dict[str, Any]]) -> list[str]:
    """The branches that still hold a workflow's file (#6056): a workflow is registered from any branch
    that pushes its file, and stays listed after the file is gone from the default branch."""
    directory, _, name = path.rpartition("/")
    if directory != branches.WORKFLOWS_DIR:
        return []
    return sorted(b["name"] for b in surveyed if name in (b.get("workflows") or []) and b.get("bucket") != "deleted")


# ---- the sections --------------------------------------------------------------------------------------

def sections(data: dict[str, Any]) -> list[dict[str, Any]]:
    """Each section's heading, what it lists, and its items as {key, line}."""
    wfs = data["workflows"]
    out = [
        {"id": "no-file", "title": "Workflows registered with no file on main",
         "what": "GitHub still lists these, though `main` has no file for them: a workflow is registered from"
                 " any branch that pushes its file. Each names the branches that still hold the file; a person"
                 " decides whether to delete its runs, which is what takes it off the list (#6031).",
         "items": [{"key": wf["path"], "line": no_file_line(wf)}
                   for wf in wfs if not wf["file"] and wf["path"].startswith(".github/")]},
        {"id": "never-did", "title": "Workflows whose every run this week did nothing",
         "what": "Every run of the week skipped every job or failed before one started (by event, and how"
                 " each ended).",
         "items": [{"key": wf["path"], "line": f"- `{wf['path']}`: {wf['runs']:,} runs: "
                                              f"{breakdown_cell(wf['by_event'])}"}
                   for wf in wfs if wf["file"] and wf["never_did"]]},
        {"id": "not-green", "title": "Scheduled workflows not green for a week",
         "what": "No scheduled run succeeded in the last week, and the newest that ran did not.",
         "items": [{"key": wf["path"], "line": not_green_line(wf)} for wf in wfs if wf.get("not_green")]},
        {"id": "branches", "title": "Stale branches",
         "what": f"No push for {branches.STALE_DAYS} days and no open pull request, and still here: the run"
                 " deletes by itself only a branch whose tip a pull request page restores or whose every commit"
                 " main holds. The week's dead-files issue lists these as boxes to tick.",
         "items": [{"key": b["name"], "line": branch_line(b)} for b in data["branches"]]},
        {"id": "callers", "title": "Subcommands and routes with no caller in the tree",
         "what": "Nothing outside its own crate but a test calls these (Markdown is not read). That is no"
                 " proof they are dead: an operator, an outside monitor or an old client may call them, so a"
                 " person rules on each before anything is removed (CLAUDE.md rule 13, #6055). The scan is"
                 " a heuristic: a path built at run time reads as uncalled.",
         "items": [{"key": c["key"], "line": callers_line(c)} for c in data["callers"]]},
    ]
    return out


def not_green_line(wf: dict[str, Any]) -> str:
    why = wf["not_green"]
    latest, green = why["latest"], why.get("green")
    last = f"last green scheduled run [{green['at'][:10]}]({green['url']})" if green else "never green on a schedule"
    return f"- `{wf['path']}`: {last}; the newest, [{latest['at'][:10]}]({latest['url']}), {latest.get('c')}"


def no_file_line(wf: dict[str, Any]) -> str:
    held = wf.get("branches") or []
    where = "its file is on " + ", ".join(f"`{name}`" for name in held) if held else "its file is on no branch"
    return f"- `{wf['path']}` ({wf['name']}, {wf['state']}), {wf['runs']:,} runs this week; {where}"


def branch_line(b: dict[str, Any]) -> str:
    """No checkbox: the boxes `hygiene-delete.yml` reads are the dead-files issue's."""
    if b.get("prs") and b["bucket"] == "list":
        tail = f" · {branches.pr_cell(b)}, closed before its last push, and commits main lacks: a person decides"
    elif b.get("prs"):
        tail = f" · {branches.pr_cell(b)}"
    elif b["bucket"] == "list":
        tail = " · no pull request, and commits main lacks: a person decides"
    else:
        tail = " · no pull request; main holds every commit"
    return f"- `{b['name']}` · {branches.commit_cell(b)}{tail}"


def callers_line(item: dict[str, Any]) -> str:
    tests = item["tests"]
    if not tests:
        return f"- `{item['key']}`"
    shown = ", ".join(f"`{t}`" for t in tests[:3])
    more = f" and {len(tests) - 3} more" if len(tests) > 3 else ""
    return f"- `{item['key']}` (tests: {shown}{more})"


def listed(data: dict[str, Any]) -> dict[str, list[str]]:
    """{section: the keys of what it lists}: what the next week's report reads back from this one."""
    return {s["id"]: [i["key"] for i in s["items"]] for s in sections(data)}


def render(data: dict[str, Any], previous: dict[str, Any] | None, run_url: str) -> str:
    """The report: each section's items last week's facts (`previous`) did not list, and a count of the
    ones they did."""
    before_all = listed(previous) if previous is not None else None
    since = f"the report of {previous['at'][:10]}" if previous is not None else ""
    lines = [f"The weekly hygiene report ([this week's run]({run_url})): for a person to read, not a task for a"
             " bot. Each section lists only what is new since " +
             (since if previous is not None else "last week's report (this is the first, so all of it)") +
             " and counts what is unchanged; the run's summary has everything. Nothing here deletes"
             " anything.", ""]
    for s in sections(data):
        before = set((before_all or {}).get(s["id"], []))
        now = [i["key"] for i in s["items"]]
        new = [i for i in s["items"] if i["key"] not in before]
        kept = len(s["items"]) - len(new)
        gone = len(before - set(now))
        lines += [f"## {s['title']}", ""]
        if new:
            lines += [s["what"], ""]
            body = "\n".join(i["line"] for i in new)
            if len(body) > SECTION_LIMIT:
                body = body[:SECTION_LIMIT].rsplit("\n", 1)[0] + "\n- _…cut short; the run's summary has all._"
            lines += [f"**New ({len(new)}).**", "", body, ""]
        counts = [f"{kept} unchanged since {since}" if previous is not None and kept else "",
                  f"{gone} gone" if gone else ""]
        counts = [c for c in counts if c]
        tally = "; ".join(counts)
        if not new:
            lines += [f"Nothing new{'; ' + tally if tally else ''}.", ""]
        elif tally:
            lines += [f"{tally[0].upper()}{tally[1:]}.", ""]
    lines += ["---", "_Written by `.github/workflows/hygiene.yml` (`.github/hygiene/audit.py`)._"]
    return "\n".join(lines)


def summary(data: dict[str, Any]) -> str:
    lines = [f"## Every workflow's runs, {data['since'][:10]} to {data['at'][:10]}", "",
             f"By event and how they ended: every run for a workflow that did nothing, else its newest {SAMPLE}"
             " (marked _newest_).", "",
             "| Workflow | File on main | Runs | By event, and how they ended |", "|---|---|---|---|"]
    for wf in sorted(data["workflows"], key=lambda w: -w["runs"]):
        cell = breakdown_cell(wf["by_event"]) or "—"
        lines.append(f"| `{wf['path']}` | {'yes' if wf['file'] else 'no'} | {wf['runs']:,} | "
                     f"{'_newest_ ' if wf.get('sampled') else ''}{cell} |")
    for s in sections(data):
        lines += ["", f"## {s['title']} ({len(s['items'])})", ""] + [i["line"] for i in s["items"]]
    return "\n".join(lines)


# ---- the issue -----------------------------------------------------------------------------------------

def open_issue(repo: str, data: dict[str, Any], previous: dict[str, Any] | None, run_url: str, today: str, *,
               dry_run: bool) -> str:
    """The report as an issue of its own, for a person: `human`, so no bot plans it, and assigned to
    the people the workflow hands over (branches.assignees, #6078)."""
    body = render(data, previous, run_url)
    title = f"{TITLE}, {today}"
    if dry_run:
        return f"(dry run) would open {title!r}, labelled {', '.join(LABELS)}:\n\n{body}"
    args = ["issue", "create", "--repo", repo, "--title", title, "--body", body]
    for label in LABELS:
        args += ["--label", label]
    args += branches.assignees()
    return f"opened {gh(*args).strip()}"


def load(path: str | None) -> dict[str, Any] | None:
    """An AUDIT file, or None when there is none (the first week, or a run whose artifact expired)."""
    if not path or not Path(path).is_file():
        return None
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except ValueError:
        return None
    return data if isinstance(data, dict) and "workflows" in data else None


def main(argv: list[str]) -> int:
    repo = os.environ.get("REPO", "")
    dry_run = os.environ.get("DRY_RUN", "false") == "true"
    now = datetime.now(timezone.utc)
    command, *rest = argv or [""]
    if command == "gather":
        survey = json.loads(Path(rest[0]).read_text(encoding="utf-8")) if rest else {}
        print(json.dumps(gather(repo, survey, Path.cwd(), now), indent=1))
    elif command == "summary":
        print(summary(json.loads(Path(rest[0]).read_text(encoding="utf-8"))))
    elif command == "report":
        print(render(json.loads(Path(rest[0]).read_text(encoding="utf-8")), load(rest[1] if len(rest) > 1 else None),
                     os.environ.get("RUN_URL", "")))
    elif command == "issue":
        print(open_issue(repo, json.loads(Path(rest[0]).read_text(encoding="utf-8")),
                         load(rest[1] if len(rest) > 1 else None), os.environ.get("RUN_URL", ""),
                         now.date().isoformat(), dry_run=dry_run))
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
