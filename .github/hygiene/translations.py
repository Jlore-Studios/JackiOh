#!/usr/bin/env python3
"""The weekly hand-over of each language's new and changed words to the night bot (#9617,
.github/workflows/translations.yml).

  live          the tags of the languages players can pick, one a line, English left out: what the client's
                LOCALES (apps/web/src/i18n/i18n.ts) does not mark `hidden`
  file FOLDER   for each of those, reads FOLDER/<tag>.txt, what `cargo jackioh translations --lang <tag>`
                printed, and opens the language's issue, rewrites the one still waiting, or closes it when
                nothing is missing or outdated any more

A language has one open issue at most, known by the marker in its description and by its author, so a
retitled one is still found and nobody else's is touched. One that a run or a person has taken, or whose
bot pull request is open, is left alone. Labels go on only as an issue opens: a rewrite adds none, so it
never queues an issue again. Standard library only; GitHub through the `gh` CLI, as `GH_TOKEN` and `REPO`
say. `DRY_RUN=true` opens, rewrites and closes nothing.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any, NamedTuple

REPO_ROOT = Path(__file__).resolve().parents[2]
LOCALES_FILE = REPO_ROOT / "apps/web/src/i18n/i18n.ts"
#: The generated union of every language's tag, which LOCALES has an entry for each of.
TAGS_FILE = REPO_ROOT / "apps/web/src/wire/generated/Locale.ts"
TEMPLATE = Path(__file__).with_name("translations.md")
ENGLISH = "en"

LABELS = ("patch", "bot:build", "difficulty:medium", "priority:low")
#: The bot labels of an issue still waiting for its build. Any other `bot:` or `squishy:` label says a run
#: holds it, its pull request is open or it is blocked (bot/README.md, Labels).
WAITING = {"bot:build", "bot:needs-plan", "bot:planned", "bot:waiting"}
#: The labels that hand an issue to people.
PEOPLES = {"human", "human required"}
#: Who opens these issues: the workflow's own token.
AUTHOR = "github-actions[bot]"
MARKER = re.compile(r"<!-- weekly-translations:([A-Za-z-]+) -->")
#: The issue a bot's pull request is for, by its branch.
BOT_BRANCH = re.compile(r"(?:bot|squishy)/issue-(\d+)")
#: The night bot's plan, which it keeps at the end of the description (bot/go/internal/issueplan).
PLAN = re.compile(r"<!-- jackioh-bot:plan -->.*?(?:<!-- /jackioh-bot:plan -->|\Z)", re.S)
#: GitHub refuses a description over 65,536 characters.
BODY_LIMIT = 65_000
#: The list's share of it, which leaves room for the plan the night bot adds.
LIST_LIMIT = 30_000

ENTRY = re.compile(r'^  (?:"([^"]+)"|([A-Za-z-]+)): \{', re.M)
NAME = re.compile(r'\bname: "([^"]+)"')
HIDDEN = re.compile(r"\bhidden: true\b")
UP_TO_DATE = "{tag}: nothing missing or outdated"
COUNTS = re.compile(r"(?P<tag>[A-Za-z-]+): (?:no file yet; )?(?P<missing>\d+) missing \(.*; (?P<missing_words>\d+) words\),"
                    r" (?P<outdated>\d+) outdated \((?P<outdated_words>\d+) words\), \d+ leftover")


class Batch(NamedTuple):
    """What a language lacks or has out of date."""

    entries: int
    words: int
    lines: list[str]


def live(locales: str, tags: str) -> dict[str, str]:
    """Each language players can pick but English, by tag, with its name. An error when LOCALES cannot be
    read whole, so that a change to how it is written stops the run rather than skips a language."""
    table = re.search(r"^export const LOCALES = \{\n(.*?)^\} as const", locales, re.S | re.M)
    if not table:
        raise ValueError(f"no LOCALES in {LOCALES_FILE.name}")
    text = re.sub(r"^\s*//.*\n", "", table.group(1), flags=re.M)
    heads = list(ENTRY.finditer(text))
    ends = [head.start() for head in heads[1:]] + [len(text)]
    entries = {head.group(1) or head.group(2): text[head.end():end] for head, end in zip(heads, ends)}
    known = set(re.findall(r'"([^"]+)"', tags.split("export type Locale", 1)[-1]))
    if not known or set(entries) != known:
        raise ValueError(f"LOCALES in {LOCALES_FILE.name} reads as {sorted(entries)}, not {sorted(known)}")
    found = {}
    for tag, entry in entries.items():
        name = NAME.search(entry)
        if not name:
            raise ValueError(f"{tag} has no name in LOCALES")
        if tag != ENGLISH and not HIDDEN.search(entry):
            found[tag] = name.group(1)
    return found


def batch(tag: str, listing: str) -> Batch:
    """What `cargo jackioh translations --lang <tag>` printed. Leftover entries need no translator, so they
    make no batch."""
    head, _, rest = listing.partition("\n")
    if head == UP_TO_DATE.format(tag=tag):
        return Batch(0, 0, [])
    counts = COUNTS.fullmatch(head)
    if not counts or counts["tag"] != tag:
        raise ValueError(f"{tag}: cannot read the counts in {head!r}")
    lines = [line.strip() for line in rest.splitlines() if line.startswith(("  missing ", "  outdated "))]
    entries = int(counts["missing"]) + int(counts["outdated"])
    if len(lines) != entries:
        raise ValueError(f"{tag}: {entries} entries counted and {len(lines)} listed")
    return Batch(entries, int(counts["missing_words"]) + int(counts["outdated_words"]), lines)


def fenced(lines: list[str], limit: int) -> str:
    """The list as a code block, cut at a line to fit `limit` characters."""
    fence = "`" * max(3, 1 + max((len(run) for run in re.findall(r"`+", "\n".join(lines))), default=0))
    shown, size = [], 0
    for line in lines:
        size += len(line) + 1
        if size > limit:
            break
        shown.append(line)
    text = "\n".join([f"{fence}text", *shown, fence])
    left = len(lines) - len(shown)
    return text + (f"\n\n…and {left} more, cut to fit an issue: the command lists them all." if left else "")


def title(name: str, tag: str) -> str:
    return f"Patch: {name} ({tag}) catches up with the game's new and changed words"


def description(tag: str, name: str, found: Batch, template: str, run_url: str, plan: str = "") -> str:
    """The issue's description, its plan kept."""
    values = {"marker": f"<!-- weekly-translations:{tag} -->", "name": name, "tag": tag, "entries": f"{found.entries:,}",
              "words": f"{found.words:,}", "run": run_url}
    text = template
    for key, value in values.items():
        text = text.replace(f"<!-- {key} -->", value)
    after = f"\n\n{plan}\n" if plan else ""
    # 100: the fences and the line that says what was cut.
    room = min(LIST_LIMIT, BODY_LIMIT - len(text) - len(after) - 100)
    return text.replace("<!-- list -->", fenced(found.lines, room)).rstrip() + (after or "\n")


def gh(*args: str, body: dict[str, Any] | None = None) -> Any:
    """`gh api`, its answer parsed; `body` goes in as JSON."""
    if body is not None:
        args = (*args, "--input", "-")
    done = subprocess.run(["gh", "api", *args], input=json.dumps(body) if body is not None else None, check=True,
                          stdout=subprocess.PIPE, text=True)
    return json.loads(done.stdout)


def every(path: str) -> list[dict[str, Any]]:
    """Every page of a list."""
    return [item for page in gh("--paginate", "--slurp", path) for item in page]


def language_of(issue: dict[str, Any]) -> str | None:
    """The language a weekly issue is for; None for any other issue."""
    marker = MARKER.search(issue.get("body") or "")
    return marker.group(1) if marker and issue["user"]["login"] == AUTHOR else None


def open_issues(repo: str) -> dict[str, dict[str, Any]]:
    """The open weekly issue of each language that has one. A list, not a search: GitHub's search finds a
    new issue only a while after it opened."""
    found: dict[str, dict[str, Any]] = {}
    for issue in every(f"repos/{repo}/issues?state=open&creator={AUTHOR.replace('[', '%5B').replace(']', '%5D')}"
                       "&sort=created&direction=desc&per_page=100"):
        tag = language_of(issue)
        if tag and "pull_request" not in issue:
            found[tag] = issue
    return found


def in_review(repo: str) -> dict[str, int]:
    """The open bot pull request for a language's weekly issue, whether or not that issue is still open."""
    found = {}
    for pull in every(f"repos/{repo}/pulls?state=open&per_page=100"):
        branch = BOT_BRANCH.fullmatch(pull["head"]["ref"])
        tag = language_of(gh(f"repos/{repo}/issues/{branch.group(1)}")) if branch else None
        if tag:
            found[tag] = pull["number"]
    return found


def taken(issue: dict[str, Any]) -> str | None:
    """The label that says a run or a person has the issue."""
    names = sorted(label["name"] for label in issue["labels"])
    return next((name for name in names if name in PEOPLES
                 or (name.startswith(("bot:", "squishy:")) and name not in WAITING)), None)


def hand_over(repo: str, languages: dict[str, str], batches: dict[str, Batch], template: str, run_url: str, *,
              dry_run: bool) -> list[str]:
    """Opens, rewrites or closes each language's issue, and says what it did, a line a language."""
    issues, pulls = open_issues(repo), in_review(repo)
    would = "(dry run) would have " if dry_run else ""
    said = []
    for tag, name in languages.items():
        found, issue = batches[tag], issues.get(tag)
        size = f"{found.entries:,} entries, {found.words:,} words"
        if tag in pulls:
            said.append(f"{tag}: {size}; left alone, #{pulls[tag]} is open for it")
        elif issue and (label := taken(issue)):
            said.append(f"{tag}: {size}; #{issue['number']} left alone, it is `{label}`")
        elif issue and not found.entries:
            if not dry_run:
                gh("-X", "POST", f"repos/{repo}/issues/{issue['number']}/comments", body={
                    "body": f"Nothing is missing or outdated in {name} any more ([the weekly run]({run_url})), so"
                            " this closes.\n\n---\n_Posted by `.github/workflows/translations.yml`._"})
                gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}",
                   body={"state": "closed", "state_reason": "completed"})
            said.append(f"{tag}: up to date; {would}closed #{issue['number']}")
        elif not found.entries:
            said.append(f"{tag}: up to date, no issue")
        elif issue:
            plan = PLAN.search(issue["body"])
            text = description(tag, name, found, template, run_url, plan.group(0) if plan else "")
            if not dry_run:
                gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}", body={"body": text})
            said.append(f"{tag}: {size}; {would}rewritten #{issue['number']}, which still waits")
        else:
            text = description(tag, name, found, template, run_url)
            number = "an issue"
            if not dry_run:
                number = "#{}".format(gh("-X", "POST", f"repos/{repo}/issues", body={
                    "title": title(name, tag), "body": text, "labels": list(LABELS)})["number"])
            said.append(f"{tag}: {size}; {would}opened {number}")
    return said


def main(argv: list[str]) -> int:
    languages = live(LOCALES_FILE.read_text(encoding="utf-8"), TAGS_FILE.read_text(encoding="utf-8"))
    if argv == ["live"]:
        print("\n".join(languages))
    elif len(argv) == 2 and argv[0] == "file":
        batches = {tag: batch(tag, (Path(argv[1]) / f"{tag}.txt").read_text(encoding="utf-8")) for tag in languages}
        for line in hand_over(os.environ["REPO"], languages, batches, TEMPLATE.read_text(encoding="utf-8"),
                              os.environ.get("RUN_URL", ""), dry_run=os.environ.get("DRY_RUN", "false") == "true"):
            print(f"- {line}")
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
