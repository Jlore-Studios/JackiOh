"""A lookup by title of an issue the automation hands to the night bot matches only the issues the
automation itself opened.

A workflow step that finds its open issue by title, then comments on it, closes it, retitles it or
queues it for the night bot (`bot:build`), acts on whichever issue carries that title. So each such
lookup carries the search qualifier of the identity that opens those issues: the Actions token's
`author:app/github-actions` (the login `github-actions[bot]`). And each step or script that makes one
runs `gh` with that token, so the qualifier names the identity that really opens the issue. The scan
covers:

- every `run:` step under .github/workflows/ that queues an issue for the night bot: each of its
  title lookups;
- every other title lookup, in a workflow or in a shell script under scripts/, training/ or
  .github/actions/, of a title such a step hands over. For example, scripts/promote-staging.sh's
  freeze reads super.yml's daily issue.

Two runs against a `gh` stand-in then show the restriction at work. super.yml's `open_issue`, and
the report steps of promote-production.yml and releases.yml, pass over an issue that someone else
opened under the same title."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from dataclasses import dataclass, field
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
#: Where the shell scripts the workflows run live.
SCRIPT_DIRS = ("scripts", "training", ".github/actions")
#: The night bot's queue label: a step that adds it hands an issue over.
HAND_OVER = "bot:build"
#: The Actions token (GITHUB_TOKEN), as a step's env gives it, and the search qualifier of the
#: issues it opens.
ACTIONS_TOKEN = "${{ github.token }}"
ACTIONS_AUTHOR = "author:app/github-actions"


@dataclass
class Step:
    """One step of a workflow: where it starts, its whole text, its env and its run script."""

    file: str
    line: int
    text: str
    env: dict[str, str] = field(default_factory=dict)
    script: str = ""


def indent(line: str) -> int:
    return len(line) - len(line.lstrip(" "))


def workflow_steps(name: str, text: str) -> list[Step]:
    """Every step of every job in a workflow's text."""
    lines = text.split("\n")
    found: list[Step] = []
    i = 0
    while i < len(lines):
        head = re.match(r"^( *)steps:\s*$", lines[i])
        if not head:
            i += 1
            continue
        base = len(head.group(1))
        j = i + 1
        item = None
        start = None
        while j < len(lines):
            line = lines[j]
            if line.strip() and indent(line) <= base:
                break
            if item is None and line.lstrip().startswith("- "):
                item = indent(line)
            if item is not None and indent(line) == item and line.lstrip().startswith("- "):
                if start is not None:
                    found.append(parse_step(name, start, lines[start:j], item))
                start = j
            j += 1
        if start is not None:
            found.append(parse_step(name, start, lines[start:j], item))
        i = j
    return found


def parse_step(name: str, start: int, lines: list[str], item: int) -> Step:
    """A step from its lines, the first of which is its `- ` at column `item`."""
    step = Step(file=name, line=start + 1, text="\n".join(lines))
    key = item + 2
    k = 0
    while k < len(lines):
        line = lines[k]
        body = line[key:] if indent(line) >= key else line.lstrip()
        if k == 0:
            body = line[item + 2:]
        if (k == 0 or indent(line) == key) and body.startswith("env:"):
            k += 1
            while k < len(lines) and (not lines[k].strip() or indent(lines[k]) > key):
                pair = re.match(r"^ *([A-Za-z_][A-Za-z0-9_]*): *(.*)$", lines[k])
                if pair and not lines[k].lstrip().startswith("#"):
                    step.env[pair.group(1)] = unquote(pair.group(2))
                k += 1
            continue
        run = re.match(r"^run: *(.*)$", body) if (k == 0 or indent(line) == key) else None
        if run:
            if run.group(1).strip() in ("|", "|-", ">", ">-"):
                block = []
                k += 1
                while k < len(lines) and (not lines[k].strip() or indent(lines[k]) > key):
                    block.append(lines[k])
                    k += 1
                cut = min((indent(b) for b in block if b.strip()), default=0)
                step.script = "\n".join(b[cut:] for b in block)
                continue
            step.script = run.group(1)
        k += 1
    return step


def unquote(value: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


@dataclass
class Lookup:
    """One `gh issue list` by title: where it is, its search string and its title's expression."""

    where: str
    search: str
    title: str

    def restricted(self) -> bool:
        return re.search(rf"(^|\s){re.escape(ACTIONS_AUTHOR)}(\s|$)", self.search) is not None


def lookups(where: str, script: str) -> list[Lookup]:
    """Every `gh issue list` in a shell script that searches by title."""
    logical = re.sub(r"\\\n", " ", script)
    found = []
    for number, line in enumerate(logical.split("\n"), 1):
        for call in re.finditer(r"gh issue list\b(.*)$", line):
            rest = call.group(1)
            quoted = re.search(r"--search\s+\"((?:[^\"\\]|\\.)*)\"", rest)
            search = quoted.group(1).replace('\\"', '"') if quoted else ""
            if not quoted:
                single = re.search(r"--search\s+'([^']*)'", rest)
                search = single.group(1) if single else ""
            if "in:title" not in search:
                continue
            title = re.search(r'in:title\s+"([^"]*)"', search)
            found.append(Lookup(f"{where}, logical line {number}", search, title.group(1) if title else search))
    return found


def assignments(script: str) -> dict[str, list[str]]:
    """Each name a shell script gives a value: `NAME=value`, `export NAME=value` and the defaults
    `: "${NAME:=value}"`, every value it is given."""
    found: dict[str, list[str]] = {}
    for line in script.split("\n"):
        default = re.match(r'^\s*: "\$\{([A-Za-z_][A-Za-z0-9_]*):=(.*)\}"\s*(#.*)?$', line)
        plain = re.match(r"^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)=(\"[^\"]*\"|'[^']*'|[^\s;]+)\s*(#.*)?$", line)
        match = default or plain
        if match:
            found.setdefault(match.group(1), []).append(unquote(match.group(2)))
    return found


def resolve(expression: str, names: dict[str, list[str]], depth: int = 0) -> set[str]:
    """The values a title's expression can take: `$NAME` and `${NAME}` through `names`, as often as
    a value names another; an expression it cannot follow stands for itself."""
    whole = re.fullmatch(r"\$\{?([A-Za-z_][A-Za-z0-9_]*)\}?", expression)
    if not whole or depth > 5 or whole.group(1) not in names:
        return {expression}
    values: set[str] = set()
    for value in names[whole.group(1)]:
        values |= resolve(value, names, depth + 1)
    return values


def step_names(step: Step) -> dict[str, list[str]]:
    names = {key: [value] for key, value in step.env.items()}
    for key, values in assignments(step.script).items():
        names.setdefault(key, []).extend(values)
    return names


def findings(workflows: dict[str, str], scripts: dict[str, str]) -> list[str]:
    """What breaks the rule in these workflows and scripts: one line each, empty when none does."""
    out: list[str] = []
    every = [step for name, text in sorted(workflows.items()) for step in workflow_steps(name, text)]
    handing = [step for step in every if HAND_OVER in step.text]
    handed: set[str] = set()
    for step in handing:
        names = step_names(step)
        for key, value in step.env.items():
            if key.endswith("TITLE"):
                handed.add(value)
        for lookup in lookups(f"{step.file} line {step.line}", step.script):
            handed |= {t for t in resolve(lookup.title, names) if not t.startswith("$")}

    def token(step: Step, why: str) -> None:
        if step.env.get("GH_TOKEN") != ACTIONS_TOKEN:
            out.append(
                f"{step.file} line {step.line}: {why}, so its GH_TOKEN must be {ACTIONS_TOKEN}, the identity "
                f"`{ACTIONS_AUTHOR}` names (it is {step.env.get('GH_TOKEN', 'unset')!r}); a step on another "
                "token matches that token's login instead")

    for step in every:
        names = step_names(step)
        hands = step in handing
        for lookup in lookups(f"{step.file} line {step.line}", step.script):
            titles = resolve(lookup.title, names)
            if not hands and not titles & handed:
                continue
            if not lookup.restricted():
                why = "queues an issue for the night bot" if hands else f"looks up {sorted(titles & handed)}, a title handed to the night bot"
                out.append(f"{lookup.where}: this step {why}, but its lookup `--search \"{lookup.search}\"` "
                           f"matches an issue anyone opened: add `{ACTIONS_AUTHOR}`")
            token(step, "it looks up an issue the night bot is handed")

    for name, text in sorted(scripts.items()):
        names = assignments(text)
        for lookup in lookups(name, text):
            titles = resolve(lookup.title, names)
            if not titles & handed:
                continue
            if not lookup.restricted():
                out.append(f"{lookup.where}: it looks up {sorted(titles & handed)}, a title handed to the night bot, "
                           f"but `--search \"{lookup.search}\"` matches an issue anyone opened: add `{ACTIONS_AUTHOR}`")
            runners = [step for step in every if name in step.script]
            if not runners:
                out.append(f"{name}: no workflow step runs it, so the token its lookup's `{ACTIONS_AUTHOR}` assumes is unknown")
            for step in runners:
                token(step, f"it runs {name}, whose lookup is restricted to `{ACTIONS_AUTHOR}`")
    return list(dict.fromkeys(out))


def tree() -> tuple[dict[str, str], dict[str, str]]:
    workflows = {f".github/workflows/{p.name}": p.read_text(encoding="utf-8") for p in sorted(WORKFLOWS.glob("*.yml"))}
    scripts = {}
    for folder in SCRIPT_DIRS:
        for path in sorted((REPO_ROOT / folder).rglob("*.sh")):
            scripts[str(path.relative_to(REPO_ROOT))] = path.read_text(encoding="utf-8")
    return workflows, scripts


class ScanTests(unittest.TestCase):
    def test_every_lookup_of_an_issue_the_night_bot_is_handed_matches_only_the_automations_own(self):
        workflows, scripts = tree()
        self.assertEqual(findings(workflows, scripts), [])

    def test_the_scan_sees_the_steps_and_scripts_it_is_about(self):
        # Steps that queue an issue for the night bot, and the freeze's lookup of the daily issue:
        # a parser that found none would pass everything.
        workflows, scripts = tree()
        handing = {(s.file, s.env.get("GH_TOKEN")) for name, text in workflows.items()
                   for s in workflow_steps(name, text) if HAND_OVER in s.text and lookups(name, s.script)}
        files = {file for file, _ in handing}
        for name in ("super.yml", "promote-production.yml", "promote-staging.yml", "releases.yml"):
            self.assertIn(f".github/workflows/{name}", files)
        freeze = [lookup for lookup in lookups("promote-staging.sh", scripts["scripts/promote-staging.sh"])
                  if "GATE_TITLE" in lookup.title]
        self.assertEqual(len(freeze), 1)
        self.assertTrue(freeze[0].restricted())
        self.assertEqual(len(lookups("super.yml", step_named(workflows, "super.yml", "open, update or close the issue").script)), 3)

    def test_a_lookup_that_loses_its_restriction_is_named(self):
        workflows, scripts = tree()
        for name, old in (
            (".github/workflows/super.yml", 'in:title \\"$1\\" author:app/github-actions'),
            (".github/workflows/promote-production.yml", 'in:title \\"$TITLE\\" author:app/github-actions'),
            (".github/workflows/releases.yml", 'in:title \\"$TITLE\\" author:app/github-actions'),
            (".github/workflows/promote-staging.yml", 'in:title \\"$TITLE\\" author:app/github-actions'),
        ):
            with self.subTest(name):
                self.assertEqual(workflows[name].count(old), 1, old)
                changed = dict(workflows, **{name: workflows[name].replace(old, old.split(" author:")[0])})
                said = findings(changed, scripts)
                self.assertEqual(len(said), 1, said)
                self.assertIn(name, said[0])
                self.assertIn("queues an issue for the night bot", said[0])
        old = 'in:title \\"$GATE_TITLE\\" author:app/github-actions'
        script = scripts["scripts/promote-staging.sh"]
        self.assertEqual(script.count(old), 1)
        said = findings(workflows, dict(scripts, **{"scripts/promote-staging.sh": script.replace(" author:app/github-actions", "")}))
        self.assertEqual(len(said), 1, said)
        self.assertIn("scripts/promote-staging.sh", said[0])
        self.assertIn("CI: daily super run failed", said[0])

    def test_a_step_on_another_token_is_named(self):
        workflows, scripts = tree()
        name = ".github/workflows/releases.yml"
        text = workflows[name]
        start = text.index("      - name: open, update or close the issue\n")
        old = "          GH_TOKEN: ${{ github.token }}\n"
        at = text.index(old, start)
        changed = text[:at] + "          GH_TOKEN: ${{ secrets.BOT_GITHUB_TOKEN }}\n" + text[at + len(old):]
        said = findings(dict(workflows, **{name: changed}), scripts)
        self.assertTrue(said)
        self.assertTrue(all(name in line and "GH_TOKEN" in line for line in said), said)

    def test_a_new_hand_over_step_with_a_bare_lookup_is_named(self):
        workflows, scripts = tree()
        added = """name: added
on: workflow_dispatch
jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - name: report
        env:
          GH_TOKEN: ${{ github.token }}
          TITLE: "CI: something failed"
        run: |
          open=$(gh issue list --repo "$REPO" --state open --search "in:title \\"$TITLE\\"" \\
            --json number --jq '.[0].number // empty')
          gh issue edit "$open" --add-label "bot:build"
"""
        said = findings(dict(workflows, **{".github/workflows/added.yml": added}), scripts)
        self.assertEqual(len(said), 1, said)
        self.assertIn(".github/workflows/added.yml", said[0])


def step_named(workflows: dict[str, str], file: str, name: str) -> Step:
    """The one step of .github/workflows/<file> named `name`."""
    path = f".github/workflows/{file}"
    found = [s for s in workflow_steps(path, workflows[path]) if s.text.split("\n", 1)[0].strip() == f"- name: {name}"]
    assert len(found) == 1, f"{path} has {len(found)} steps named {name!r}"
    return found[0]


#: gh against $STUB_ISSUES, a JSON list of {"number", "title", "author", "state", "assignees",
#: "labels", "comments"}: `issue list` honours `in:title "..."` (as words in the title, as GitHub's
#: search does), `author:<login>` and --state, and runs --jq through the real jq; an issue the
#: stand-in creates is the Actions token's, `app/github-actions`. Every call is logged.
STUB_GH = r'''#!/usr/bin/env python3
import json, os, re, subprocess, sys
args = sys.argv[1:]
path = os.environ["STUB_ISSUES"]
issues = json.load(open(path))
with open(os.environ["STUB_LOG"], "a") as log:
    log.write(json.dumps(args) + "\n")
def flag(name, many=False):
    found = [args[i + 1] for i, a in enumerate(args) if a == name]
    return found if many else (found[0] if found else None)
def out(data):
    jq = flag("--jq")
    if jq is None:
        print(json.dumps(data)); return
    r = subprocess.run(["jq", "-r", jq], input=json.dumps(data), capture_output=True, text=True)
    if r.returncode:
        sys.stderr.write(r.stderr); sys.exit(1)
    sys.stdout.write(r.stdout)
def find(n):
    return next(i for i in issues if i["number"] == int(n))
if args[:2] == ["issue", "list"]:
    search = flag("--search") or ""
    words = re.search(r'in:title "([^"]*)"', search).group(1)
    author = re.search(r'(?:^|\s)author:(\S+)', search)
    state = flag("--state") or "open"
    out([{"number": i["number"], "title": i["title"], "state": i["state"].upper(), "updatedAt": "2026-12-01T00:00:00Z"}
         for i in issues
         if words in i["title"] and state in ("all", i["state"]) and (author is None or i["author"] == author.group(1))])
elif args[:2] == ["issue", "view"]:
    out({"assignees": [{"login": a} for a in find(args[2])["assignees"]]})
elif args[:2] == ["issue", "comment"]:
    find(args[2])["comments"].append(flag("--body"))
elif args[:2] == ["issue", "close"]:
    find(args[2])["state"] = "closed"
elif args[:2] == ["issue", "edit"]:
    issue = find(args[2])
    issue["assignees"] += flag("--add-assignee", True)
    issue["labels"] += flag("--add-label", True)
elif args[:2] == ["issue", "create"]:
    number = 100 + len(issues)
    issues.append({"number": number, "title": flag("--title"), "author": "app/github-actions", "state": "open",
                   "assignees": [], "labels": [], "comments": [flag("--body")]})
    print("https://github.com/acme/game/issues/%d" % number)
else:
    sys.stderr.write("stub gh: unsupported %s\n" % args); sys.exit(2)
json.dump(issues, open(path, "w"))
'''


def issue(number: int, title: str, author: str) -> dict:
    return {"number": number, "title": title, "author": author, "state": "open", "assignees": [], "labels": [], "comments": []}


@unittest.skipUnless(shutil.which("jq"), "the stand-in runs the steps' --jq through jq")
class StandInTests(unittest.TestCase):
    """The steps themselves, against a `gh` that answers as GitHub's search does."""

    def setUp(self):
        self.dir = Path(tempfile.mkdtemp(prefix="alert-author-"))
        self.addCleanup(shutil.rmtree, self.dir)
        (self.dir / "bin").mkdir()
        (self.dir / "bin" / "gh").write_text(STUB_GH)
        (self.dir / "bin" / "gh").chmod(0o755)
        self.workflows, _ = tree()

    def run_script(self, script: str, issues: list[dict], env: dict[str, str]) -> tuple[str, list[dict], list[list[str]]]:
        (self.dir / "issues.json").write_text(json.dumps(issues))
        (self.dir / "log").write_text("")
        result = subprocess.run(
            ["bash", "--noprofile", "--norc", "-c", script], capture_output=True, text=True, cwd=REPO_ROOT,
            env={"PATH": f"{self.dir / 'bin'}{os.pathsep}{os.environ['PATH']}", "HOME": os.environ.get("HOME", "/tmp"),
                 "STUB_ISSUES": str(self.dir / "issues.json"), "STUB_LOG": str(self.dir / "log"), **env})
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        calls = [json.loads(line) for line in (self.dir / "log").read_text().splitlines()]
        return result.stdout, json.loads((self.dir / "issues.json").read_text()), calls

    def test_super_open_issue_passes_over_an_issue_someone_else_opened(self):
        step = step_named(self.workflows, "super.yml", "open, update or close the issue")
        function = re.search(r"(?ms)^open_issue\(\) \{\n.*?^\}\n", step.script)
        self.assertIsNotNone(function)
        title = step.env["DAILY_TITLE"]
        script = "set -euo pipefail\n" + function.group(0) + 'open_issue "$WANTED"\n'
        env = {"REPO": "acme/game", "WANTED": title}
        said, _, _ = self.run_script(script, [issue(7, title, "someone")], env)
        self.assertEqual(said.strip(), "")
        said, _, _ = self.run_script(script, [issue(7, title, "someone"), issue(8, title, "app/github-actions")], env)
        self.assertEqual(said.strip(), "8")

    def report(self, file: str, outcome: dict[str, str], issues: list[dict]) -> tuple[list[dict], list[list[str]]]:
        step = step_named(self.workflows, file, "open, update or close the issue")
        env = {key: value for key, value in step.env.items() if "${{" not in value}
        env.update({"REPO": "acme/game", "RUN_URL": "https://github.com/acme/game/actions/runs/1", **outcome})
        _, after, calls = self.run_script("set -euo pipefail\n" + step.script, issues, env)
        return after, calls

    def test_a_failed_runs_report_never_takes_over_an_issue_someone_else_opened(self):
        for file, outcome, title_key in (
            ("promote-production.yml", {"PROMOTE": "failure", "DEPLOY": "skipped"}, "PROMOTION_TITLE"),
            ("releases.yml", {"PUBLISH": "failure"}, "TITLE"),
        ):
            with self.subTest(file):
                title = step_named(self.workflows, file, "open, update or close the issue").env[title_key]
                after, calls = self.report(file, outcome, [issue(7, title, "someone")])
                outsider = next(i for i in after if i["number"] == 7)
                self.assertEqual((outsider["comments"], outsider["labels"], outsider["assignees"], outsider["state"]), ([], [], [], "open"))
                self.assertFalse([c for c in calls if c[:2] != ["issue", "list"] and c[2:3] == ["7"]], calls)
                opened = [i for i in after if i["number"] != 7]
                self.assertEqual(len(opened), 1)
                self.assertEqual(opened[0]["title"], title)
                self.assertIn(HAND_OVER, opened[0]["labels"])

                # The automation's own open issue is still the one it comments on and hands over.
                after, _ = self.report(file, outcome, [issue(7, title, "someone"), issue(8, title, "app/github-actions")])
                own = next(i for i in after if i["number"] == 8)
                self.assertEqual(len(own["comments"]), 1)
                self.assertIn(HAND_OVER, own["labels"])
                self.assertEqual(len(after), 2)

    def test_a_passing_run_closes_only_the_automations_own_issue(self):
        file = "promote-production.yml"
        title = step_named(self.workflows, file, "open, update or close the issue").env["PROMOTION_TITLE"]
        after, _ = self.report(file, {"PROMOTE": "success", "DEPLOY": "success"},
                               [issue(7, title, "someone"), issue(8, title, "app/github-actions")])
        self.assertEqual({i["number"]: i["state"] for i in after}, {7: "open", 8: "closed"})


if __name__ == "__main__":
    unittest.main()
