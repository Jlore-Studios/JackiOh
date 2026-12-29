#!/usr/bin/env python3
"""`gh` for battlegrounds_daily.rs: GitHub's answers from $GH_WORLD/world.json, and what was asked in $GH_WORLD/asked."""

import json
import os
import sys
from pathlib import Path

WORLD = Path(os.environ["GH_WORLD"])
world = json.loads((WORLD / "world.json").read_text())
args = sys.argv[1:]


def asked(line):
    with open(WORLD / "asked", "a") as log:
        log.write(line + "\n")


def flag(name):
    return args[args.index(name) + 1]


def answer(value):
    print(json.dumps(value))


if args[:2] == ["run", "download"]:
    into = Path(flag("--dir"))
    asked(f"download {args[2]} {flag('--name')}")
    (into / f"{flag('--name')}.of-{args[2]}").write_text("a file")
    sys.exit()

assert args[:2] == ["api", "-X"], args
method, path = args[2], args[3].split("?")[0].removeprefix("repos/o/r/")
if method != "GET":
    change = json.load(sys.stdin)
    asked(f"{method} {path} {json.dumps(change)}")
    if method == "POST":
        answer({"number": 9, **change})
    else:
        answer({**world["issues"][0], **change})
elif path == "actions/workflows/battlegrounds.yml/runs":
    assert "branch=main" in args[3]
    answer({"workflow_runs": world["runs"][1:]})
elif path.endswith("/artifacts"):
    run = path.split("/")[2]
    names = world["artifacts"].get(run, [])
    answer({"artifacts": [{"name": name.removeprefix("gone "), "expired": name.startswith("gone ")} for name in names]})
elif path.startswith("actions/runs/"):
    answer(next(run for run in world["runs"] if str(run["id"]) == path.split("/")[2]))
elif path == "issues":
    answer(world["issues"])
else:
    answer(next(one for one in world["issues"] if path == f"issues/{one['number']}"))
