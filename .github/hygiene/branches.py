#!/usr/bin/env python3
"""The weekly hygiene run's branch survey, the branches it deletes by itself, its issues, the code
audit's issue, and the deletions a person ticks (.github/workflows/hygiene.yml, code-audit.yml,
hygiene-delete.yml).

  survey                             every branch, its pull requests, what its bot name points at and
                                     the workflow files it holds
  prune SURVEY                       delete the branches SURVEY calls safe (`candidate`), mark them
                                     deleted in SURVEY and print each with how to restore it (#6056)
  report SURVEY                      what the run deleted, and the stale branches left as checkboxes,
                                     for a person to tick
  skills                             each skill's size, what loads it and its lines settled for
                                     SETTLED_DAYS, read from git, as the `skills` issue's table
  issue KIND TEMPLATE REPORT GUIDE   open the week's `files` issue for the night bot (hygiene.yml), the
                                     `code` audit for the night bot (code-audit.yml), the week's
                                     `instructions` issue for Squishy, or the week's `skills` issue
                                     for a person, unless that kind's last one is open
  delete ISSUE                       delete the branches ticked in that issue, after surveying again

A branch is safe to delete when nothing live uses it and deleting it loses nothing that cannot come
back. Its last commit is at least STALE_DAYS old. It is not infrastructure. No open pull request has
it as head, and the issue or pull request its bot name points at is closed. And either a closed or
merged pull request's head is its tip (that page restores it), or the default branch holds every commit
on it. A commit pushed after its pull request closed is on no pull request's page, so such a branch is
not safe on its pull request alone. The weekly run deletes those by itself (`prune`): only those.
Anything else that is stale has commits the default branch lacks and no pull request holds, so it
cannot come back once deleted: it is listed for a person, and goes only when a person ticks it
(`delete`), whatever its age. Standard
library only; GitHub through the `gh` CLI, as `GH_TOKEN` and `REPO` say. `DRY_RUN=true` opens, deletes
and edits nothing.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from typing import Any, Callable
from urllib.parse import quote

STALE_DAYS = 14
#: Branches no sweep touches, whatever their age: the deploy, the bots' state, the pipeline's figures
#: (`_pipeline-data`, .github/ci/pipeline_data.py) and the brag skill's launch videos (`_brag`, no pull
#: request), each named with a leading `_` so GitHub lists them first (#3652).
KEEP = {"_production", "_staging", "_brag", "_bot-state", "_bot-journal", "_bot-usage", "_squishy-state",
        "_squishy-journal", "_pipeline-data"}
#: What a bot's branch name points at (bot/README.md): its issue, or the pull request a cut-off
#: revision left its work for.
NAMED = re.compile(r"(?:bot|squishy)/(?:issue-(?P<issue>\d+)|old/issue-(?P<old>\d+)-.+"
                   r"|oneshot-(?P<oneshot>\d+)/.+|wip/(?P<pr>\d+))")
TITLE = "Architecture: weekly hygiene"
#: Each issue's title before its date: the three a week opens, so each cleanup is a pull request of its
#: own (#888, #6044), and the code audit code-audit.yml opens every three days (#900, #2142).
KINDS = {"files": f"{TITLE}, dead files and archives", "instructions": f"{TITLE}, agent instructions",
         "skills": f"{TITLE}, skills",
         "code": "Patch: audit the codebase for dead code, duplicates and zombie routes"}
#: A ticked checkbox in the branch section, its branch the first code span; a struck one no longer matches.
TICKED = re.compile(r"^\s*- \[[xX]\] `([^`]+)`", re.M)
LABELS = ("architecture", "difficulty:hard", "bot:build", "person merges")
#: Each kind's labels: the night bot's queue (`bot:build`), but for the agent instructions, which go to
#: Squishy (`squishy:build`), the one issue a workflow hands it, since it otherwise takes only what a
#: person hands it (#3676); and the skills, a person's from the start: `human` keeps every bot off them
#: and no bot plans them (#6044). Squishy's config excepts `.claude/skills/` (#3676), but Claude Code's
#: guard on `.claude/` refused that write the one time a bot's run tried it (#5782).
KIND_LABELS = {"files": LABELS, "code": LABELS,
               "instructions": ("architecture", "difficulty:hard", "squishy:build", "person merges"),
               "skills": ("architecture", "difficulty:medium", "human")}
#: The label that keeps every bot off an issue: one that carries it waits on a person.
HUMAN = "human"
#: Where the skills live, from the repository's root.
SKILLS_DIR = ".claude/skills"
#: A skill's line is settled once no commit has touched it for this many days (#6044).
SETTLED_DAYS = 60
#: How many of the files that cite a skill its row names; the rest are counted.
CITERS_SHOWN = 4
#: The issue body's limit is 65,536 characters; the report gives way first.
REPORT_LIMIT = 30_000
#: The most branches one run deletes by itself; the rest wait a week. Far above a week's stale
#: branches (49 candidates on 2026-12-08, after months unpruned), so only a fault in the rule meets it.
PRUNE_LIMIT = 100
#: Where a branch's workflow files are: a workflow GitHub still lists with no file on the default
#: branch may have its file on one (#6056).
WORKFLOWS_DIR = ".github/workflows"
#: Branches one page of the survey's query asks for, and the fewest it falls back to. Each branch reads
#: its tip's workflow tree and its pull requests; a hundred a page was taken for the cause of the
#: weekly run's first failed survey (2026-12-16, run 49767416394, #6035), which the dry run of 12-18
#: (run 50263020881) showed was a tip with no workflow directory (`missing_trees_only`). A refused page
#: is asked again at half the size, the smaller size kept for the pages after it, and only a refusal at
#: PAGE_MIN stops the run.
PAGE_SIZE = 25
PAGE_MIN = 5

QUERY = """
query($owner: String!, $name: String!, $first: Int!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: "refs/heads/", first: $first, after: $endCursor) {
      pageInfo { hasNextPage endCursor }
      nodes {
        name
        target { ... on Commit { oid committedDate messageHeadline
          file(path: "WORKFLOWS_DIR") { object { ... on Tree { entries { name } } } } } }
        associatedPullRequests(first: 10, states: [OPEN, CLOSED, MERGED]) {
          nodes { number state title headRefOid }
        }
      }
    }
  }
}""".replace("WORKFLOWS_DIR", WORKFLOWS_DIR)


def named(name: str) -> int | None:
    """The issue or pull request number a bot's branch name points at, if it is one."""
    m = NAMED.fullmatch(name)
    return int(next(g for g in m.groups() if g)) if m else None


def classify(branch: dict[str, Any], *, default: str, protected: set[str], now: datetime,
             ahead: Callable[[str], int | None]) -> tuple[str, str]:
    """(`keep`, `list` or `candidate`, why). `ahead(name)` is how many commits the branch has that
    the default branch lacks, or None when unknown; it is asked only for a stale branch whose tip is
    no pull request's head (#6056: one pushed to after its pull request closed holds commits that
    page does not restore)."""
    name = branch["name"]
    if name == default or name in protected or name in KEEP:
        return "keep", "infrastructure"
    prs = branch.get("prs") or []
    if any(pr["state"] == "OPEN" for pr in prs):
        return "keep", "an open pull request"
    if branch.get("named_state") == "open":
        return "keep", "the issue or pull request its name points at is open"
    if branch.get("named_state") is None and named(name) is not None:
        return "keep", "what its name points at could not be read"
    age = now - datetime.fromisoformat(branch["date"].replace("Z", "+00:00"))
    if age < timedelta(days=STALE_DAYS):
        return "keep", f"a commit in the last {STALE_DAYS} days"
    if any(pr.get("headRefOid") == branch["sha"] for pr in prs):
        return "candidate", "a closed or merged pull request's head is its tip; that page restores it"
    if ahead(name) == 0:
        return "candidate", "the default branch holds every commit on it"
    if prs:
        return "list", "commits pushed after its pull request closed, which the default branch does not have"
    return "list", "no pull request, and commits the default branch does not have"


def workflow_files(commit: dict[str, Any]) -> list[str]:
    """The files under WORKFLOWS_DIR at a branch's tip, as the survey's query returns them."""
    tree = ((commit.get("file") or {}).get("object") or {}).get("entries") or []
    return sorted(entry["name"] for entry in tree)


def gh(*args: str) -> str:
    return subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout


def git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def gh_json(*args: str) -> Any:
    return json.loads(gh(*args))


def missing_trees_only(stdout: str | None) -> dict[str, Any] | None:
    """The page's refs when gh failed only because some tips have no WORKFLOWS_DIR, else None. GitHub
    answers a `file(path:)` that resolves to nothing with a NOT_FOUND error beside the data, and gh then
    exits 1 with the whole answer on stdout; that refused every survey from 2026-12-16 on (runs
    49767416394 and 50263020881, #6035), whatever the page size. Such a tip's `file` is null: it holds
    no workflow file. Any other error is a refusal."""
    try:
        answer = json.loads(stdout or "")
        refs = answer["data"]["repository"]["refs"]
    except (ValueError, KeyError, TypeError):
        return None
    errors = answer.get("errors") or []
    if not refs or not errors:
        return None
    if all(e.get("type") == "NOT_FOUND" and (e.get("path") or [None])[-1] == "file" for e in errors):
        return refs
    return None


def ref_nodes(owner: str, name: str, run: Callable[..., str] = gh) -> list[dict[str, Any]]:
    """Every branch the survey's query returns, a page at a time. A tip with no WORKFLOWS_DIR is no
    refusal (`missing_trees_only`). A refused page is asked again at half its size, down to PAGE_MIN; a
    refusal there stops the run, naming what gh said, since `gh` keeps a failed call's message out of
    the log (#6035)."""
    nodes: list[dict[str, Any]] = []
    cursor, size = None, PAGE_SIZE
    while True:
        args = ["api", "graphql", "-f", f"query={QUERY}", "-F", f"owner={owner}", "-F", f"name={name}",
                "-F", f"first={size}"]
        if cursor:
            args += ["-F", f"endCursor={cursor}"]
        try:
            refs = json.loads(run(*args))["data"]["repository"]["refs"]
        except subprocess.CalledProcessError as err:
            refs = missing_trees_only(err.stdout)
            if refs is None:
                said = " ".join(part.strip() for part in (err.stderr, err.stdout) if part and part.strip())
                if size <= PAGE_MIN:
                    raise RuntimeError(f"the branch survey's query was refused at {size} branches a page:"
                                       f" {said or 'gh said nothing'}") from err
                print(f"the branch survey's query was refused at {size} branches a page, asking for"
                      f" {max(PAGE_MIN, size // 2)}: {said or 'gh said nothing'}", file=sys.stderr)
                size = max(PAGE_MIN, size // 2)
                continue
        nodes += refs["nodes"]
        if not refs["pageInfo"]["hasNextPage"]:
            return nodes
        cursor = refs["pageInfo"]["endCursor"]


def survey(repo: str, now: datetime) -> dict[str, Any]:
    owner, name = repo.split("/", 1)
    default = gh_json("api", f"repos/{repo}", "--jq", "{d: .default_branch}")["d"]
    pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/branches?protected=true&per_page=100")
    protected = {branch["name"] for page in pages for branch in page}
    branches = []
    for node in ref_nodes(owner, name):
        commit = node.get("target") or {}
        branches.append({"name": node["name"], "sha": commit.get("oid", ""),
                         "date": commit.get("committedDate", "1970-01-01T00:00:00Z"),
                         "headline": commit.get("messageHeadline", ""),
                         "workflows": workflow_files(commit),
                         "prs": node["associatedPullRequests"]["nodes"]})
    for branch in branches:
        number = named(branch["name"])
        if number is not None:
            try:
                branch["named_state"] = gh_json("api", f"repos/{repo}/issues/{number}",
                                                "--jq", "{s: .state}")["s"]
            except subprocess.CalledProcessError:
                branch["named_state"] = None

    def ahead(branch_name: str) -> int | None:
        try:
            return int(gh("api", f"repos/{repo}/compare/{quote(default, safe='')}..."
                                 f"{quote(branch_name, safe='')}", "--jq", ".ahead_by").strip())
        except (subprocess.CalledProcessError, ValueError):
            return None

    for branch in branches:
        branch["bucket"], branch["why"] = classify(branch, default=default, protected=protected,
                                                   now=now, ahead=ahead)
    return {"repo": repo, "default": default, "at": now.isoformat(), "branches": branches}


def pr_cell(branch: dict[str, Any]) -> str:
    return ", ".join(f"#{pr['number']} ({pr['state'].lower()})" for pr in branch.get("prs") or []) or "none"


def commit_cell(branch: dict[str, Any]) -> str:
    headline = branch["headline"].replace("|", "\\|")[:70]
    return f"{branch['date'][:10]} `{branch['sha'][:7]}` {headline}"


def tally(data: dict[str, Any]) -> str:
    """How many branches the survey kept and why, deleted, and left for a person: every branch that
    remains is in one of these counts (#6056)."""
    kept: dict[str, int] = {}
    for b in data["branches"]:
        if b["bucket"] == "keep":
            kept[b["why"]] = kept.get(b["why"], 0) + 1
    count = {bucket: sum(1 for b in data["branches"] if b["bucket"] == bucket)
             for bucket in ("deleted", "candidate", "list")}
    parts = [f"{n} kept for {why}" for why, n in sorted(kept.items(), key=lambda kv: -kv[1])]
    parts += [f"{count['deleted']} deleted by this run", f"{count['candidate']} safe to delete and still here",
              f"{count['list']} for a person to decide"]
    return f"{len(data['branches'])} branches surveyed on {data['at'][:10]}: " + "; ".join(parts) + "."


def restore_cell(branch: dict[str, Any]) -> str:
    return f"`git push origin {branch['sha']}:refs/heads/{branch['name']}`"


def report(data: dict[str, Any]) -> str:
    """The branch section of the dead-files issue: what the run deleted, and what is left for a person
    to tick, never the builder's."""
    deleted = [b for b in data["branches"] if b["bucket"] == "deleted"]
    safe = [b for b in data["branches"] if b["bucket"] == "candidate"]
    listed = [b for b in data["branches"] if b["bucket"] == "list"]
    lines = [f"For a person, not the builder. {tally(data)} The rule is in `.github/hygiene/branches.py`: the run"
             " deletes by itself only a branch whose tip a pull request page restores or whose every commit main"
             " holds. To remove another, tick it, then comment `/delete-branches`: `hygiene-delete.yml` surveys"
             " again, deletes each ticked branch the rule does not keep, strikes it here and replies with its"
             " sha.", ""]
    if deleted:
        lines += [f"**Deleted by this run ({len(deleted)}).** Its pull request page restores its tip, or main"
                  " holds every commit on it.", "", "| Branch | Last commit | Pull requests | Restore with |",
                  "|---|---|---|---|"]
        lines += [f"| `{b['name']}` | {commit_cell(b)} | {pr_cell(b)} | {restore_cell(b)} |" for b in deleted]
        lines.append("")
    if safe:
        lines += [f"**Safe to delete, and still here ({len(safe)}).** The run did not delete these (a dry run,"
                  " its limit for one week, or the reason beside each).", ""]
        lines += [f"- [ ] `{b['name']}` · {commit_cell(b)} · {pr_cell(b)}"
                  + (f" · {b['kept_because']}" if b.get("kept_because") else "") for b in safe]
        lines.append("")
    if listed:
        lines += [f"**Have commits main lacks ({len(listed)}).** No pull request holds them, so a deleted one"
                  " cannot come back: the run never deletes these. Tick one only once nobody wants its work.", ""]
        lines += [f"- [ ] `{b['name']}` · {commit_cell(b)}"
                  + (f" · {pr_cell(b)}, closed before its last push" if b.get("prs") else "") for b in listed]
    text = "\n".join(lines)
    if len(text) > REPORT_LIMIT:
        text = text[:REPORT_LIMIT] + "\n\n_The list was cut short; the run's survey artifact has all of it._"
    return text


def prune(repo: str, data: dict[str, Any], *, dry_run: bool, run: Callable[..., str] = gh) -> str:
    """Deletes the branches the survey calls `candidate`, and no other, at most PRUNE_LIMIT a run, and
    marks each `deleted` in `data`. One that moved since the survey stays. A dry run deletes nothing."""
    candidates = [b for b in data["branches"] if b["bucket"] == "candidate"]
    if dry_run:
        return f"A dry run: {len(candidates)} branches are safe to delete, and none was deleted."
    deleted = []
    for branch in candidates[:PRUNE_LIMIT]:
        ref = f"repos/{repo}/git/refs/heads/{quote(branch['name'], safe='/')}"
        try:
            now_at = run("api", ref.replace("/git/refs/", "/git/ref/", 1), "--jq", ".object.sha").strip()
            if now_at != branch["sha"]:
                branch["kept_because"] = "it moved since the survey"
                continue
            run("api", "-X", "DELETE", ref)
        except subprocess.CalledProcessError as exc:
            branch["kept_because"] = (exc.stderr or "").strip()[:120] or "the API refused"
            continue
        branch["bucket"] = "deleted"
        deleted.append(branch)
    for branch in candidates[PRUNE_LIMIT:]:
        branch["kept_because"] = f"over this run's limit of {PRUNE_LIMIT}"
    lines = [f"Deleted {len(deleted)} of the {len(candidates)} branches that were safe to delete."]
    if deleted:
        lines += ["", "| Branch | Restore with |", "|---|---|"]
        lines += [f"| `{b['name']}` | {restore_cell(b)} |" for b in deleted]
    return "\n".join(lines)


def to_delete(ticked: list[str], data: dict[str, Any]) -> tuple[list[dict[str, Any]], list[tuple[str, str]]]:
    """The ticked branches a fresh survey still lets go, and why each other ticked one stays."""
    found = {b["name"]: b for b in data["branches"]}
    go, skipped = [], []
    for name in dict.fromkeys(ticked):
        branch = found.get(name)
        if branch is None:
            skipped.append((name, "it is already gone"))
        elif branch["bucket"] == "deleted":
            skipped.append((name, "it is already gone"))
        elif branch["bucket"] == "keep":
            skipped.append((name, f"the rule keeps it now: {branch['why']}"))
        else:
            go.append(branch)
    return go, skipped


def strike(body: str, names: list[str]) -> str:
    """The issue body with each deleted branch's checkbox struck, so it is not ticked twice."""
    for name in names:
        body = re.sub(rf"^(\s*- \[[xX]\] )`{re.escape(name)}`(.*)$",
                      lambda m: f"{m.group(1)}~~`{name}`~~ deleted{m.group(2)}", body, count=1, flags=re.M)
    return body


def delete_ticked(repo: str, number: int, now: datetime, *, dry_run: bool) -> str:
    body = gh_json("issue", "view", str(number), "--repo", repo, "--json", "body")["body"]
    ticked = TICKED.findall(body)
    if not ticked:
        return "No branch is ticked, so nothing was deleted."
    go, skipped = to_delete(ticked, survey(repo, now))
    deleted = []
    for branch in go:
        try:
            if not dry_run:
                gh("api", "-X", "DELETE", f"repos/{repo}/git/refs/heads/{quote(branch['name'], safe='/')}")
            deleted.append(branch)
        except subprocess.CalledProcessError as exc:
            skipped.append((branch["name"], (exc.stderr or "").strip()[:120] or "the API refused"))
    lines = [f"Deleted {len(deleted)} of the {len(dict.fromkeys(ticked))} ticked branches"
             f"{' (a dry run: nothing was deleted)' if dry_run else ''}."]
    if deleted:
        lines += ["", "| Branch | Restore with |", "|---|---|"]
        lines += [f"| `{b['name']}` | {restore_cell(b)} |" for b in deleted]
    if skipped:
        lines += ["", "Kept:"] + [f"- `{name}`: {why}" for name, why in skipped]
    reply = "\n".join(lines) + "\n\n---\n_Posted by `.github/workflows/hygiene-delete.yml`._"
    if not dry_run:
        if deleted:
            gh("issue", "edit", str(number), "--repo", repo, "--body", strike(body, [b["name"] for b in deleted]))
        gh("issue", "comment", str(number), "--repo", repo, "--body", reply)
    return reply


def open_issue(repo: str, kind: str, template: str, report: str, guidance: str, run_url: str,
               today: str, *, dry_run: bool) -> str:
    """Opens the week's issue of `kind`, or says why not: one of each kind is open at a time, since
    its builder reads only the issue body, never a workflow's comment."""
    prefix = KINDS[kind]
    still_open = gh_json("issue", "list", "--repo", repo, "--state", "open", "--search",
                         f'in:title "{prefix}"', "--json", "number,title")
    still_open = [i for i in still_open if i["title"].startswith(prefix)]
    if still_open:
        return f"#{still_open[0]['number']} is still open, so no new {kind} issue this time"
    body = (template.replace("<!-- run -->", run_url).replace("<!-- branches -->", report)
            .replace("<!-- skills -->", report)
            .replace("<!-- guidance -->", guidance.strip() or "_The guidance step gave nothing this week._"))
    title = f"{prefix}, {today}"
    if dry_run:
        return f"(dry run) would open {title!r}, labelled {', '.join(KIND_LABELS[kind])}:\n\n{body}"
    args = ["issue", "create", "--repo", repo, "--title", title, "--body", body]
    for label in KIND_LABELS[kind]:
        args += ["--label", label]
    if HUMAN in KIND_LABELS[kind]:
        args += assignees()
    return f"opened {gh(*args).strip()}"


def assignees() -> list[str]:
    """`gh issue create`'s flag that assigns an issue for a person as it opens (#6078): the people the
    repository variable HUMAN_ALERT_ASSIGNEES lists, which the workflow's step hands over as ASSIGNEES.
    None when it lists nobody: the issue opens unassigned, and spec-fold.yml's daily list of what waits
    on a person (scripts/waiting.py) assigns them once the variable is set."""
    who = os.environ.get("ASSIGNEES", "").strip()
    return ["--assignee", who] if who else []


def description(skill_md: str) -> str:
    """A SKILL.md's frontmatter `description`, folded onto one line: the words that load the skill."""
    lines = skill_md.split("\n")
    if not lines or lines[0].strip() != "---":
        return ""
    out: list[str] = []
    for line in lines[1:]:
        if line.strip() == "---":
            break
        if out and line[:1] in (" ", "\t"):
            out.append(line.strip())
        elif out:
            break
        elif line.startswith("description:"):
            first = line.removeprefix("description:").strip()
            out.append("" if first in (">", "|", ">-", "|-") else first)
    return " ".join(w for w in out if w).strip().strip('"')


def measure_skills(now: datetime, run: Callable[..., str] = git) -> list[dict[str, Any]]:
    """Each skill under SKILLS_DIR at HEAD: its files' bytes and lines, its description, the files
    outside it that cite it, and how many of its lines no commit has touched for SETTLED_DAYS."""
    cutoff = (now - timedelta(days=SETTLED_DAYS)).timestamp()
    files: dict[str, list[str]] = {}
    for path in run("ls-tree", "-r", "--name-only", "HEAD", "--", f"{SKILLS_DIR}/").split():
        name = path.removeprefix(f"{SKILLS_DIR}/").split("/")[0]
        files.setdefault(name, []).append(path)
    skills = []
    for name, paths in sorted(files.items()):
        if f"{SKILLS_DIR}/{name}/SKILL.md" not in paths:
            continue
        size = lines = settled = 0
        for path in paths:
            text = run("show", f"HEAD:{path}")
            size += len(text.encode("utf-8"))
            lines += len(text.splitlines())
            times = re.findall(r"^committer-time (\d+)$", run("blame", "--line-porcelain", "HEAD", "--", path),
                               re.M)
            settled += sum(1 for t in times if int(t) <= cutoff)
        try:
            cited = run("grep", "-l", "-F", f"skills/{name}", "HEAD").split()
        except subprocess.CalledProcessError:
            cited = []
        citers = sorted(c.removeprefix("HEAD:") for c in cited
                        if not c.removeprefix("HEAD:").startswith(f"{SKILLS_DIR}/{name}/"))
        skills.append({"name": name, "files": len(paths), "bytes": size, "lines": lines, "settled": settled,
                       "description": description(run("show", f"HEAD:{SKILLS_DIR}/{name}/SKILL.md")),
                       "citers": citers})
    return skills


def skills_report(skills: list[dict[str, Any]]) -> str:
    """The skills issue's table: what a person needs to judge each skill (#6044)."""
    if not skills:
        return f"No skill is under `{SKILLS_DIR}/`."
    lines = [f"| Skill | Files | Bytes | Lines | Unchanged {SETTLED_DAYS} days | Cited by | Loaded when |",
             "|---|---|---|---|---|---|---|"]
    for s in skills:
        shown = ", ".join(f"`{c}`" for c in s["citers"][:CITERS_SHOWN])
        more = len(s["citers"]) - CITERS_SHOWN
        cited = (f"{shown} and {more} more" if more > 0 else shown) or "nothing"
        when = s["description"].replace("|", "\\|") or "_no description_"
        lines.append(f"| `{s['name']}` | {s['files']} | {s['bytes']:,} | {s['lines']:,} | "
                     f"{s['settled']:,} of {s['lines']:,} | {cited} | {when} |")
    return "\n".join(lines)


def read(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main(argv: list[str]) -> int:
    repo = os.environ.get("REPO", "")
    dry_run = os.environ.get("DRY_RUN", "false") == "true"
    command, *rest = argv
    if command == "survey":
        print(json.dumps(survey(repo, datetime.now(timezone.utc)), indent=1))
    elif command == "skills":
        print(skills_report(measure_skills(datetime.now(timezone.utc))))
    elif command == "prune":
        data = json.loads(read(rest[0]))
        print(prune(repo, data, dry_run=dry_run))
        with open(rest[0], "w", encoding="utf-8") as f:
            json.dump(data, f, indent=1)
    elif command == "report":
        print(report(json.loads(read(rest[0]))))
    elif command == "issue":
        print(open_issue(repo, rest[0], read(rest[1]), read(rest[2]), read(rest[3]),
                         os.environ.get("RUN_URL", ""), datetime.now(timezone.utc).date().isoformat(),
                         dry_run=dry_run))
    elif command == "delete":
        print(delete_ticked(repo, int(rest[0]), datetime.now(timezone.utc), dry_run=dry_run))
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
