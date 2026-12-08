#!/usr/bin/env python3
"""The paths that conflict most when the bots merge `main` into their pull requests (#6050).

Reads the bots' journals (`<issue>.md` on `_bot-journal`, one section per run) and counts, over a
window of days, every merge row that left conflicts ("conflicts in N file(s): a, b"), by path: how
many merges each path was conflicted in, and in how many items' pull requests. It also counts the
revise runs by the reason their row gives ("revise the pull request (conflict)"), so the issue's
acceptance, conflicts under half of revisions, is read from the same count each time.

    python3 bot/conflicted_paths.py --since 2026-11-08            # the journals on origin/_bot-journal
    python3 bot/conflicted_paths.py --dir <journals> --since ...   # a directory of <issue>.md files

The merge row lists git's conflicts after Mergiraf, before the resolvers in `.harness/config.json`
(`bot/go/internal/resolve`), so a path a resolver settles still counts here: the count says where the
conflicts are, the resolve rows say what the harness settled of them.
"""

from __future__ import annotations

import argparse
import collections
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

#: A run's section header: `## 2026-10-15 20:27 UTC · revise #989 · ...`.
HEADER = re.compile(r"^## (\d{4}-\d\d-\d\d) \d\d:\d\d UTC · (\w+) #(\d+)")
#: A merge row that left conflicts; the list is cut with "…" when it is long.
MERGE = re.compile(r"\| merge \|.*?conflicts in (\d+) file\(s\): ([^|]*)\|")
#: A revise run's row and the reason it gives.
REVISE = re.compile(r"\| revise \(.*?revise the pull request \(([\w-]+)\)")

#: How many paths the report lists unless told otherwise; the issue asks for the top twenty.
TOP = 20
#: The journals' branch.
JOURNAL_REF = "origin/_bot-journal"


@dataclass
class Count:
    merges: int = 0
    revisions: collections.Counter = field(default_factory=collections.Counter)
    paths: collections.Counter = field(default_factory=collections.Counter)
    items: dict = field(default_factory=lambda: collections.defaultdict(set))
    cut: int = 0

    def add(self, item: str, text: str, since: str) -> None:
        date = kind = None
        for line in text.splitlines():
            header = HEADER.match(line)
            if header:
                date, kind = header.group(1), header.group(2)
                continue
            if date is None or date < since:
                continue
            revise = REVISE.search(line)
            if kind == "revise" and revise:
                self.revisions[revise.group(1)] += 1
            merge = MERGE.search(line)
            if not merge:
                continue
            self.merges += 1
            listed = merge.group(2).strip()
            if listed.endswith("…"):
                self.cut += 1
                # The last name may be cut off mid-path: drop it.
                listed = listed[:-1].rsplit(", ", 1)[0]
            for path in (p.strip() for p in listed.split(", ")):
                if path:
                    self.paths[path] += 1
                    self.items[path].add(item)

    def report(self, top: int) -> str:
        total = sum(self.revisions.values())
        conflict = self.revisions["conflict"]
        share = f"{100 * conflict / total:.0f}%" if total else "none"
        reasons = ", ".join(f"{k} {n}" for k, n in self.revisions.most_common())
        lines = [
            f"{self.merges} merges of `main` left conflicts ({self.cut} lists cut short).",
            f"{total} revise runs: {reasons}; conflicts {share}.",
            "",
            "| # | merges | items | path |",
            "| ---: | ---: | ---: | --- |",
        ]
        for rank, (path, n) in enumerate(self.paths.most_common(top), 1):
            lines.append(f"| {rank} | {n} | {len(self.items[path])} | `{path}` |")
        return "\n".join(lines)


def journals_at(ref: str) -> dict[str, str]:
    names = subprocess.run(["git", "ls-tree", "--name-only", ref], check=True, capture_output=True, text=True)
    out = {}
    for name in names.stdout.split():
        if name.endswith(".md"):
            shown = subprocess.run(["git", "show", f"{ref}:{name}"], check=True, capture_output=True)
            out[name] = shown.stdout.decode("utf-8", "replace")
    return out


def journals_in(directory: Path) -> dict[str, str]:
    return {p.name: p.read_text("utf-8", "replace") for p in sorted(directory.glob("*.md"))}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--since", required=True, help="the first day counted, YYYY-MM-DD (UTC)")
    parser.add_argument("--dir", type=Path, help="a directory of journals instead of the branch")
    parser.add_argument("--ref", default=JOURNAL_REF, help=f"the journals' ref (default {JOURNAL_REF})")
    parser.add_argument("--top", type=int, default=TOP)
    args = parser.parse_args(argv)
    count = Count()
    journals = journals_in(args.dir) if args.dir else journals_at(args.ref)
    for name, text in journals.items():
        count.add(name, text, args.since)
    print(count.report(args.top))
    return 0


if __name__ == "__main__":
    sys.exit(main())
