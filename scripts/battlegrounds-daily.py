#!/usr/bin/env python3
"""What battlegrounds.yml asks of GitHub (#9956): the days of games it has kept, and its one issue.

    python3 scripts/battlegrounds-daily.py days --repo <owner/name> --run <id> --keep <days> --out <dir>
        <dir>/days/<date>-<run number>/ for this run and the newest runs before it that count, <days> of
        them in all, each with the games it saved, and <dir>/figures.json, the report before this one's.
        With --trial, this run's games alone and main's newest figures.
    python3 scripts/battlegrounds-daily.py issue --repo <owner/name> --figures figures.json --text issue.md
        opens, rewrites, reopens or closes the issue, and says which.

`cargo jackioh battlegrounds daily` reads the first's folder and writes the second's files.

A day's games are its run's artifacts (GAMES), and only a run that counts leaves any: the daily one, and one
started by hand on main with neither input. A run that measures a branch names its own TRIAL. The runs asked for
are main's own, by name, branch, event and repository, so a fork whose branch is called main adds none.

The issue is the one this script marks (MARK), the Actions token's own. It is opened when something is outside
the targets, its text replaced each day (which tells nobody), and closed when nothing is; it opens again when
something is. One a person closed stays closed until something is outside that was not when they closed it.

Python's standard library and `gh`, whose token is in GH_TOKEN; crates/tools/tests/battlegrounds_daily.rs
tests it.
"""

import argparse
import json
import re
import subprocess
from pathlib import Path

WORKFLOW = "battlegrounds.yml"
GAMES = "battlegrounds-games-"
# A measured branch's, by a name no later day looks for.
TRIAL = "battlegrounds-trial-"
FIGURES = "battlegrounds-figures"
EVENTS = ("schedule", "workflow_dispatch")
AUTHOR = "github-actions[bot]"
TITLE = "Patch: Battlegrounds cards and comps that are out of line"
# `tracking` keeps the bots from building it (docs/issues-and-patches.md, Labels).
LABELS = ["patch", "tracking"]
MARK = re.compile(r"<!-- battlegrounds-daily: (\[.*\]) -->")
PAGE = 100


def gh(*args, put=None):
    done = subprocess.run(["gh", *args], input=put, capture_output=True, text=True)
    if done.returncode != 0:
        raise SystemExit(f"gh {args[0]} {args[1]} failed: {done.stderr.strip()[-400:]}")
    return done.stdout


def api(path, method="GET", body=None):
    args = ["api", "-X", method, path]
    if body is None:
        return json.loads(gh(*args))
    return json.loads(gh(*args, "--input", "-", put=json.dumps(body)))


def kept(repo, run):
    """The names of a run's artifacts that have not expired."""
    found = api(f"repos/{repo}/actions/runs/{run['id']}/artifacts?per_page={PAGE}")["artifacts"]
    return [one["name"] for one in found if not one["expired"]]


def download(repo, run, name, into):
    into.mkdir(parents=True, exist_ok=True)
    gh("run", "download", str(run["id"]), "--repo", repo, "--name", name, "--dir", str(into))


def before(repo, run):
    """main's runs older than `run`, the newest first."""
    listed = api(f"repos/{repo}/actions/workflows/{WORKFLOW}/runs?branch=main&per_page={PAGE}")["workflow_runs"]
    own = [one for one in listed
           if one["event"] in EVENTS and one["head_branch"] == "main" and one["run_number"] < run["run_number"]
           and (one["head_repository"] or {}).get("full_name", "").lower() == repo.lower()]
    return sorted(own, key=lambda one: one["run_number"], reverse=True)


def days(repo, run_id, keep, out, trial):
    run = api(f"repos/{repo}/actions/runs/{run_id}")
    figures = False

    def take(one, games):
        folder = out / "days" / f"{one['created_at'][:10]}-{one['run_number']}"
        for name in games:
            download(repo, one, name, folder)
        print(f"{folder.name}: {len(games)} file(s) of games")

    own = TRIAL if trial else GAMES
    games = [name for name in kept(repo, run) if name.startswith(own)]
    if not games:
        raise SystemExit("this run saved no games")
    take(run, games)
    held = 1
    for one in before(repo, run):
        if figures and (trial or held >= keep):
            break
        names = kept(repo, one)
        games = [name for name in names if name.startswith(GAMES)]
        if not trial and games and held < keep:
            take(one, games)
            held += 1
        if not figures and FIGURES in names:
            download(repo, one, FIGURES, out)
            figures = True


def marked(repo):
    """The issue this script keeps, or None."""
    creator = AUTHOR.replace("[", "%5B").replace("]", "%5D")
    found, page = [], 1
    while True:
        batch = api(f"repos/{repo}/issues?state=all&labels=tracking&creator={creator}&per_page={PAGE}&page={page}")
        found += [one for one in batch if one["user"]["login"] == AUTHOR and "pull_request" not in one
                  and MARK.search(one["body"] or "")]
        if len(batch) < PAGE:
            break
        page += 1
    if not found:
        return None
    # Only the issue's own answer says who closed it.
    return api(f"repos/{repo}/issues/{max(one['number'] for one in found)}")


def issue(repo, figures, text):
    outside = sorted({one["what"] for one in json.loads(figures.read_text(encoding="utf-8"))["outside"]})
    # No name may end the comment.
    mark = json.dumps(outside).replace("-", "\\u002d")
    body = f"{text.read_text(encoding='utf-8').rstrip()}\n\n<!-- battlegrounds-daily: {mark} -->\n"
    now = marked(repo)
    if now is None:
        if not outside:
            return "Nothing is outside the targets, and no issue says otherwise."
        made = api(f"repos/{repo}/issues", "POST", {"title": TITLE, "body": body, "labels": LABELS})
        return f"Opened #{made['number']}."
    path, name = f"repos/{repo}/issues/{now['number']}", f"#{now['number']}"
    if now["state"] == "open":
        if outside:
            api(path, "PATCH", {"body": body})
            return f"Rewrote {name}."
        api(path, "PATCH", {"body": body, "state": "closed", "state_reason": "completed"})
        return f"Nothing is outside the targets any more: closed {name}."
    if not outside:
        return f"Nothing is outside the targets, and {name} is closed."
    by = (now.get("closed_by") or {}).get("login")
    seen = json.loads(MARK.search(now["body"]).group(1))
    if by != AUTHOR and set(outside) <= set(seen):
        return f"A person closed {name} knowing of all that is outside, so it stays closed."
    api(path, "PATCH", {"body": body, "state": "open"})
    return f"Opened {name} again."


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    todo = parser.add_subparsers(dest="todo", required=True)
    one = todo.add_parser("days")
    one.add_argument("--repo", required=True)
    one.add_argument("--run", required=True, type=int)
    one.add_argument("--keep", required=True, type=int)
    one.add_argument("--out", required=True, type=Path)
    one.add_argument("--trial", action="store_true")
    one = todo.add_parser("issue")
    one.add_argument("--repo", required=True)
    one.add_argument("--figures", required=True, type=Path)
    one.add_argument("--text", required=True, type=Path)
    args = parser.parse_args()
    if args.todo == "days":
        days(args.repo, args.run, args.keep, args.out, args.trial)
    else:
        print(issue(args.repo, args.figures, args.text))


if __name__ == "__main__":
    main()
