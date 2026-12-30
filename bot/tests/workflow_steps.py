"""Runs one step of a workflow as its runner would, against stand-ins for `curl` and `gh`, so a
workflow that only GitHub can run is still held to what it does with each answer.

A stand-in is a Python script on PATH. `curl` answers from the files of a folder, by the first of the
routes its URL contains, in curl's `-w '\\n%{http_code}'` form; `gh` answers `issue list` with the
open issue's number or nothing, records every `issue create`, and takes a closed issue off the list."""

from __future__ import annotations

import json
import os
import re
import stat
import subprocess
import tempfile
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]

CURL = r'''#!/usr/bin/env python3
import json, os, sys
routes = json.load(open(os.environ["STUB_ROUTES"]))
url = next(arg for arg in sys.argv[1:] if arg.startswith("http"))
with open(os.environ["STUB_CALLS"], "a") as calls:
    calls.write(json.dumps({"tool": "curl", "url": url, "args": sys.argv[1:]}) + "\n")
for part, answer in routes:
    if part in url:
        sys.stdout.write(answer["body"] + "\n" + str(answer.get("status", 200)))
        sys.exit(0)
sys.stdout.write("{}\n404")
'''

GH = r'''#!/usr/bin/env python3
import json, os, subprocess, sys
args = sys.argv[1:]
with open(os.environ["STUB_CALLS"], "a") as calls:
    calls.write(json.dumps({"tool": "gh", "args": args}) + "\n")
state = os.environ["STUB_ISSUES"]
issues = json.load(open(state)) if os.path.exists(state) else []
def flag(name):
    return args[args.index(name) + 1] if name in args else None
if args[:2] == ["issue", "list"] and "body" in (flag("--json") or "").split(","):
    # A step that reads the bodies: its own --jq runs over the open issues, as gh runs it.
    listed = [issue for issue in issues if issue.get("state") != "closed"]
    sys.exit(subprocess.run(["jq", "-c", flag("--jq")], input=json.dumps(listed), text=True).returncode)
elif args[:2] == ["issue", "close"]:
    for issue in issues:
        if issue["number"] == int(args[2]):
            issue.update(state="closed", comment=flag("--comment"))
    json.dump(issues, open(state, "w"))
elif args[:2] == ["issue", "list"]:
    # The step's own --jq picks the number: PREFIX or TITLE in the environment says which issue.
    prefix, title = os.environ.get("PREFIX"), os.environ.get("TITLE")
    for issue in issues:
        if (prefix and issue["title"].startswith(prefix)) or (title and issue["title"] == title):
            print(issue["number"])
            break
elif args[:2] == ["issue", "create"]:
    issue = {"number": 100 + len(issues), "title": flag("--title"), "label": flag("--label"), "body": flag("--body")}
    issues.append(issue)
    json.dump(issues, open(state, "w"))
    print(f"https://github.com/acme/game/issues/{issue['number']}")
else:
    sys.stderr.write("unexpected gh " + " ".join(args) + "\n")
    sys.exit(2)
'''


def workflow(name):
    return (REPO_ROOT / ".github" / "workflows" / name).read_text(encoding="utf-8")


def workflow_env(text):
    """The workflow's own `env:` block: each `NAME: value` line, quotes taken off."""
    block = re.search(r"(?m)^env:\n((?:  .*\n|\n)+)", text)
    found = re.findall(r'(?m)^  ([A-Z][A-Z0-9_]*): "?([^"\n]*)"?$', block.group(1)) if block else []
    return dict(found)


def step_script(text, name):
    """The `run: |` script of the step named `name`, its indentation taken off."""
    start = text.index(f"      - name: {name}\n")
    run = text.index("        run: |\n", start) + len("        run: |\n")
    lines = []
    for line in text[run:].split("\n"):
        if line.strip() and not line.startswith("          "):
            break
        lines.append(line[10:])
    return "\n".join(lines)


class Runner:
    """A temporary runner: `run` plays a step's script and returns what it did."""

    def __init__(self):
        self.dir = tempfile.TemporaryDirectory(prefix="workflow-step-")
        root = Path(self.dir.name)
        self.bin = root / "bin"
        self.bin.mkdir()
        for tool, source in (("curl", CURL), ("gh", GH)):
            path = self.bin / tool
            path.write_text(source, encoding="utf-8")
            path.chmod(path.stat().st_mode | stat.S_IXUSR)
        self.root = root
        self.temp = root / "temp"
        self.temp.mkdir()
        self.summary = root / "summary.md"
        self.calls = root / "calls.jsonl"
        self.issues = root / "issues.json"
        self.routes = root / "routes.json"

    def close(self):
        self.dir.cleanup()

    def stub(self, tool, source):
        """Puts a stand-in for `tool` on the step's PATH: `source` is its script, shebang included."""
        path = self.bin / tool
        path.write_text(source, encoding="utf-8")
        path.chmod(path.stat().st_mode | stat.S_IXUSR)

    def data_branch(self):
        """A bare repository standing in for GitHub's, for .github/ci/pipeline_data.py: its path."""
        remote = self.root / "data.git"
        if not remote.exists():
            subprocess.run(["git", "init", "-q", "--bare", str(remote)], check=True)
        return str(remote)

    def open_issue(self, title, body=""):
        issues = json.loads(self.issues.read_text()) if self.issues.exists() else []
        issues.append({"number": 100 + len(issues), "title": title, "label": "human", "body": body})
        self.issues.write_text(json.dumps(issues))

    def created(self):
        return json.loads(self.issues.read_text()) if self.issues.exists() else []

    def called(self, tool):
        if not self.calls.exists():
            return []
        return [call for call in map(json.loads, self.calls.read_text().splitlines()) if call["tool"] == tool]

    def run(self, script, env, routes=()):
        """Plays `script` under bash as a runner's step: (exit code, stdout and stderr, the summary)."""
        self.routes.write_text(json.dumps([[part, answer] for part, answer in routes]))
        self.summary.write_text("")
        full = {
            "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}", "HOME": os.environ.get("HOME", "/tmp"),
            "RUNNER_TEMP": str(self.temp), "GITHUB_STEP_SUMMARY": str(self.summary), "GITHUB_OUTPUT": str(self.temp / "output"),
            "STUB_ROUTES": str(self.routes), "STUB_CALLS": str(self.calls), "STUB_ISSUES": str(self.issues),
            "REPO": "acme/game", "GH_TOKEN": "stub", **env,
        }
        result = subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
                                env=full, capture_output=True, text=True, cwd=REPO_ROOT)
        return result.returncode, result.stdout + result.stderr, self.summary.read_text()
