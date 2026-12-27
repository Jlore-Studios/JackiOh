#!/usr/bin/env python3
"""The scope of ci.yml's run on a push to `main` (#3564): what only main's run leaves behind, and, once in
each BACKSTOP_HOURS, the pieces the merge-queue build of the same commit did not run (#9544).

    python3 .github/ci/main_scope.py <every> <queue> <changed> <passed> <now>

prints the `changes` job's scope, one `<line>=<value>` a line for $GITHUB_OUTPUT, the same lines a
pull request's scope has, from four files and the time:

    every    `sh scripts/ci-scope.sh` with no arguments: every line ci.yml reads, each `true`
    queue    the `ci-scope` artifact of the merge-queue build of this very commit, when that build
             passed: the lines its `changes` job wrote. Missing when there is none (a push that did
             not come through the queue) or it could not be read.
    changed  the files changed since the newest commit of main whose push run ran, one a line.
             Missing when that could not be worked out.
    passed   the `createdAt` of main's recent push runs that passed, one a line. Missing when it could
             not be read.
    now      the time, as `createdAt` writes it (2026-12-27T10:03:19Z).

The queue lands a pull request by moving main to the commit it built, so a build that passed tested
this very tree. A piece it ran (`full` and the piece's own line exactly `true`) is `false` here: run
again, it could only flake, and the flakes #3564 counted on main were mostly pieces the queue had just
passed.

What the queue's scope left out runs here only as the backstop for a scoping mistake (on 2026-11-06 the
queue skipped `bot selftest` and main's run of it found the break). It runs when no push run created in the
current window of BACKSTOP_HOURS, counted from midnight UTC, has passed: so once a window, again after a
failure, and on every push when `passed` cannot be read. On each of 61 pushes it was most of 109
runner-minutes, for pieces the commit's own scope says nothing in it reaches (#9544).

A line in ALWAYS stays `true` whatever the build ran, for what only main's run leaves: the release
binaries' cache entries, and the deploy rehearsal's image and layer cache when the commit changes what the
image is built from. Then, so the
scope is one a pull request could have: `db` is any of its suites' lines, `web_promote` is `false`
once `web` is (its job needs `web`; super.yml runs both promotion tests daily), `full` is any
line's, and `bot` is `false` only when the build ran it.

The last line printed is not a scope line: `after_queue` is `true` only when the scope above came
from a merge-queue build that passed, and `false` whenever everything runs. ci.yml's runner gate
reads it (#6039): a push run the queue's build has already proven holds few jobs and does not wait
its turn behind pull requests' full runs; a direct push, and a run of everything, wait as before.

The `changed` file's range starts at the newest commit of main whose push run ran, not at the newest
whose merge-queue build passed: the range asks what main's own run last saved caches for, and only a
push run saves them (.github/actions/setup), so the staging promotion's taking a queue-built commit
before its push run ends (#6039) changes nothing here.

Everything runs, every line `true`, when there is no such build, when anything is missing, or when
a file in RUN_ALL changed: the Rust and pnpm caches are saved from main alone
(.github/actions/setup), so a change to what keys them needs main to run every job once, or every
pull request would start cold; and a change to the CI itself gets one full run on main.

Python's standard library only, as on GitHub's runners; bot/tests/test_ci_main_scope.py tests it.
"""

import fnmatch
import re
import sys
from datetime import datetime
from pathlib import Path

#: A changed file that runs everything on main, and why (fnmatch patterns; `*` crosses `/`).
RUN_ALL = (
    ("Cargo.lock", "it keys the Rust cache"),
    ("Cargo.toml", "it keys the Rust cache"),
    ("*/Cargo.toml", "it keys the Rust cache"),
    ("rust-toolchain.toml", "it keys the Rust cache"),
    (".cargo/*", "it keys the Rust cache"),
    ("pnpm-lock.yaml", "it keys the pnpm cache"),
    (".github/*", "the CI itself changed"),
)

#: What the queue's build left out runs on main once in each window of this many hours (a divisor of 24).
BACKSTOP_HOURS = 6

#: What the server's image is built from (fnmatch patterns): the Dockerfile and what it copies.
IMAGE_INPUTS = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/*", "wrangler.jsonc")

#: A line main runs even when the queue's build ran it, why, and the files that must have changed since
#: main's last run for it (None: whatever changed): what its jobs leave behind is kept only from main's
#: runs, so the build's own run of it cannot stand in.
ALWAYS = (
    ("db_deploy", "the deploy rehearsal's `deploy-image` artifact is what a deploy loads "
                  "(scripts/server-image.sh, step 2), and only `main` writes the image's layer cache; "
                  "without them a deploy builds the image from a cold cache. A commit that changes none of "
                  "the image's inputs deploys the image the registry already holds (step 1)", IMAGE_INPUTS),
    ("jackioh_build", "`rust (release build jackioh)` saves the binary under the key of its sources "
                      "(.github/ci/release_key.py), which every run restores, and a pull request's `rust "
                      "(base build)` and the fuzz slice restore as their base; a run can read a cache only "
                      "from its base branch, so the queue's build of the commit cannot save it for them", None),
    ("server_build", "`rust (release build jackioh-server)` saves its binary the same way, for e2e smoke", None),
)

#: The lines worked out from the others, never from the queue's own.
DERIVED = ("full", "db")

LINE = re.compile(r"^([a-z0-9_]+)=([a-z]*)$")


def read(path):
    """A file of `<line>=<value>` rows as {line: value}, or None when it cannot be read."""
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    lines = {}
    for row in text.splitlines():
        match = LINE.match(row.strip())
        if match:
            lines[match.group(1)] = match.group(2)
    return lines


def files(path):
    """A file of paths, one a line, or None when it cannot be read."""
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    return [row.strip() for row in text.splitlines() if row.strip()]


#: Not a scope line: whether the scope came from a merge-queue build that passed (the runner gate
#: reads it, #6039).
AFTER_QUEUE = "after_queue"


def everything(every, why):
    lines = {name: "true" for name in every}
    lines["bot"] = "true"
    return lines, why


def doubt(queue, changed):
    """Why everything runs, or None when the queue's build of this commit decides the scope."""
    if queue is None:
        return "no merge-queue build of this commit passed and kept its scope, so everything runs"
    if changed is None:
        return "what changed since main's last run could not be read, so everything runs"
    for path in changed:
        for pattern, why in RUN_ALL:
            if fnmatch.fnmatchcase(path, pattern):
                return f"{path} changed since main's last run ({why}), so everything runs"
    return None


def window(moment):
    """The backstop's window a `createdAt` falls in: its day, and which BACKSTOP_HOURS of it."""
    at = datetime.strptime(moment, "%Y-%m-%dT%H:%M:%SZ")
    return at.date(), at.hour // BACKSTOP_HOURS


def backstop_due(passed, now):
    """Whether no push run of main created in `now`'s window has passed; a doubt says it is due."""
    try:
        return passed is None or window(now) not in {window(moment) for moment in passed}
    except ValueError:
        return True


def scope(every, queue, changed, passed=None, now=""):
    """main's lines and why, from `every` ({line: value}, main's own scope: every line), `queue`
    ({line: value} or None), `changed` ([path] or None), `passed` ([createdAt] or None) and `now`."""
    why = doubt(queue, changed)
    if why is not None:
        return everything(every, why)

    built = queue.get("full") == "true"
    due = backstop_due(passed, now)
    always = {name for name, _, inputs in ALWAYS if inputs is None or any(
        fnmatch.fnmatchcase(path, pattern) for path in changed for pattern in inputs)}
    own = {}
    for name in every:
        if name not in DERIVED:
            ran = built and queue.get(name) == "true"
            own[name] = "true" if name in always or (due and not ran) else "false"
    if own.get("web") == "false" and "web_promote" in own:
        own["web_promote"] = "false"
    db = any(value == "true" for name, value in own.items() if name.startswith("db_"))
    full = any(value == "true" for value in own.values())

    lines = {}
    for name in every:
        if name == "full":
            lines[name] = "true" if full else "false"
        elif name == "db":
            lines[name] = "true" if db else "false"
        else:
            lines[name] = own[name]
    lines["bot"] = "true" if due and queue.get("bot") != "true" else "false"

    ran = [name for name, value in lines.items() if value == "false" and name not in DERIVED
           and queue.get(name) == "true"]
    left = [name for name, value in lines.items()
            if value == "true" and name not in DERIVED and name not in always]
    skipped = (f"what it skipped runs here ({' '.join(left) or 'nothing'})" if due else
               f"what it skipped passed on main within the last {BACKSTOP_HOURS} hours")
    why = (f"the merge-queue build of this commit passed; what it ran is not run again "
           f"({' '.join(ran) or 'nothing'}), {skipped}, "
           f"and what main always runs does ({' '.join(sorted(always & set(lines)))})")
    return lines, why


def main(argv):
    if len(argv) != 6:
        print("usage: main_scope.py <every> <queue> <changed> <passed> <now>", file=sys.stderr)
        return 2
    every = read(argv[1])
    if not every:
        print(f"main-scope: {argv[1]} holds no lines (scripts/ci-scope.sh printed none)", file=sys.stderr)
        return 1
    queue, changed = read(argv[2]), files(argv[3])
    lines, why = scope(every, queue, changed, files(argv[4]), argv[5])
    print(f"main-scope: {why}", file=sys.stderr)
    for name, value in lines.items():
        print(f"{name}={value}")
    print(f"{AFTER_QUEUE}={'true' if doubt(queue, changed) is None else 'false'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
