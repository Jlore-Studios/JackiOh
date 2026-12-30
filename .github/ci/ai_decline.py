#!/usr/bin/env python3
"""What ai-decline.yml does around `cargo jackioh compare-ai` (#10154): whom the AI plays, what the run says,
and the issue of a decline.

    python3 .github/ci/ai_decline.py opponent
        the version to play: the newest in shipped.json whose commit is at least MIN_AGE_HOURS old.
    python3 .github/ci/ai_decline.py report --log run.log --exit <compare-ai's exit code> --out <dir>
        prints the run's summary, and writes <dir>/issue.md when there is something to file: today's AI shown to
        be worse, or a game that was not clean. Exits 1 when the command ended with no verdict.
    python3 .github/ci/ai_decline.py file --repo <owner/name> --body issue.md
        opens the issue and hands it to the night bot, or comments on the open one.

Why a day old, and not shipped.json's last entry, compare-ai's own default: each merged card change ships a
version, a dozen a day, so the last one is hours old and holds nearly every change the AI had that day. A run a
day against the last release of the day before leaves no change out.

Nothing here closes the issue. Tomorrow's opponent already holds today's decline, so a later run that shows no
difference does not say it was mended.

Python's standard library, `git` and `gh`; bot/tests/test_ai_decline.py tests it.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Callable

ROOT = Path(__file__).resolve().parents[2]
SHIPPED = "crates/cards/patches/shipped.json"
# The time between two scheduled runs (ai-decline.yml's cron).
MIN_AGE_HOURS = 24
TITLE = "Patch: the AI plays worse than its last release, or broke a game"
LABELS = ("patch", "difficulty:hard")
# Who mends it: the night bot (.harness/config.json's bot_login), queued by its label.
BOT_LOGIN = "jgoetzmann-bot"
QUEUE_LABEL = "bot:build"
# The most of the command's words a summary or an issue holds; an issue's limit is 65,536 characters.
QUOTED_CHARS = 20_000

# compare-ai's own words (crates/tools/src/compare_ai.rs, which the test holds these to).
VERDICT = re.compile(r"^\[compare-ai\] verdict: (.+)$", re.M)
BETTER, WORSE, SAME, NOT_COMPARED = "better", "worse", "no difference shown", "not compared"
UNCLEAN = "games not clean"
# Its count of the deals played, a line each.
PROGRESS = re.compile(r"^compare-ai: \d+ of \d+ deals played\n", re.M)

HEADINGS = {
    BETTER: "Better: the AI beats its older self",
    WORSE: "Worse: the AI loses to its older self",
    SAME: "No difference shown",
    NOT_COMPARED: "NOT COMPARED: no game was played, and this is no pass",
}

Run = Callable[..., str]


def command(*args: str) -> str:
    done = subprocess.run(args, capture_output=True, text=True, cwd=ROOT)
    if done.returncode != 0:
        raise SystemExit(f"{' '.join(args[:3])} failed: {done.stderr.strip()[-400:]}")
    return done.stdout


def opponent(shipped: list[dict[str, str]], committed: Callable[[str], int], now: float) -> str:
    """The newest version whose commit is old enough; the oldest there is when none is."""
    for release in reversed(shipped):
        if now - committed(release["commit"]) >= MIN_AGE_HOURS * 3600:
            return release["version"]
    return shipped[0]["version"]


def commit_time(commit: str) -> int:
    return int(command("git", "show", "-s", "--format=%ct", commit))


def fenced(text: str) -> str:
    """The text in a fence nothing in it can close."""
    return "~~~text\n" + text.replace("~~~", "~ ~ ~") + "\n~~~"


def report(log: str, code: int, run_url: str) -> tuple[str, str | None, bool]:
    """The run's summary, the issue's text when there is one to file, and whether the command came to a verdict."""
    said = PROGRESS.sub("", log).strip()
    if len(said) > QUOTED_CHARS:
        half = QUOTED_CHARS // 2
        said = f"{said[:half]}\n…\n{said[-half:]}"
    verdicts = VERDICT.findall(log)
    verdict = verdicts[-1] if verdicts else None
    unclean = code != 0 and UNCLEAN in log
    # A verdict and an exit code that disagree are no verdict.
    if verdict not in HEADINGS or (code != 0) != (verdict == WORSE or unclean):
        return f"## The comparison broke before a verdict (exit {code})\n\n{fenced(said)}\n", None, False
    headings = [HEADINGS[verdict]] + (["a game was not clean"] if unclean else [])
    summary = f"## {'; '.join(headings)}\n\n{fenced(said)}\n"
    if verdict == NOT_COMPARED:
        summary += ("\nTo compare it all the same, add the fix file the lines above name "
                    "(`crates/tools/README.md`, The AI against an older AI).\n")
    if code == 0:
        return summary, None, True
    found = []
    if verdict == WORSE:
        found.append(
            "**The AI got worse.** An equal AI reads worse about once in 40 runs, so first play more deals, on the "
            "commit the first line names: `cargo jackioh compare-ai --against <the older version> --deals 800`. If it "
            "holds, find the change among the commits to `crates/ai/` between the two (`git log <older commit>..<commit> "
            "-- crates/ai`) and mend it; the same command then no longer says worse. If it does not hold, say so with "
            "the numbers and close this.")
    if unclean:
        found.append(
            "**A game was not clean**: a refused move, a crash, a fallback or a log that does not fold to its end. "
            "Each line above names its deal and which AI sat where. Mend it when today's AI or the engine is at fault.")
    body = "\n\n".join([
        f"[The scheduled comparison]({run_url}) of today's AI with an older release's (#10154, R10153001) said:",
        fenced(said), *found,
        "It holds back no deploy. No later run closes this: each plays a newer release, which has this decline in it.",
        "---\n_Posted by `.github/workflows/ai-decline.yml`._"])
    return summary, body + "\n", True


def file(run: Run, repo: str, body: str) -> str:
    """Opens the issue, or comments on the open one, and says which."""
    listed = json.loads(run("gh", "issue", "list", "--repo", repo, "--state", "open", "--search",
                            f'in:title "{TITLE}" author:app/github-actions', "--json", "number,title"))
    already = [issue["number"] for issue in listed if issue["title"] == TITLE]
    if already:
        run("gh", "issue", "comment", str(already[0]), "--repo", repo, "--body", body)
        return f"Commented on #{already[0]}."
    labels = [arg for label in LABELS for arg in ("--label", label)]
    url = run("gh", "issue", "create", "--repo", repo, "--title", TITLE, *labels, "--body", body).strip()
    # Apart, so an issue that cannot be handed over still stands.
    run("gh", "issue", "edit", url.rsplit("/", 1)[-1], "--repo", repo, "--add-assignee", BOT_LOGIN,
        "--add-label", QUEUE_LABEL)
    return f"Opened {url} and handed it to the night bot."


def main(argv: list[str], run: Run = command) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    todo = parser.add_subparsers(dest="todo", required=True)
    todo.add_parser("opponent")
    one = todo.add_parser("report")
    one.add_argument("--log", required=True, type=Path)
    one.add_argument("--exit", required=True, type=int)
    one.add_argument("--out", required=True, type=Path)
    one = todo.add_parser("file")
    one.add_argument("--repo", required=True)
    one.add_argument("--body", required=True, type=Path)
    args = parser.parse_args(argv)
    if args.todo == "opponent":
        shipped = json.loads((ROOT / SHIPPED).read_text(encoding="utf-8"))
        print(opponent(shipped, commit_time, time.time()))
        return 0
    if args.todo == "file":
        print(file(run, args.repo, args.body.read_text(encoding="utf-8")))
        return 0
    log = args.log.read_text(encoding="utf-8", errors="replace")
    summary, body, compared = report(log, args.exit, os.environ.get("RUN_URL", ""))
    print(summary)
    if body is not None:
        args.out.mkdir(parents=True, exist_ok=True)
        (args.out / "issue.md").write_text(body, encoding="utf-8")
    return 0 if compared else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
