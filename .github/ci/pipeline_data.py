#!/usr/bin/env python3
"""The pipeline's data branch (#6009, #6020): the figures the alerts and the gather lane measure each
day, kept where they can be read without the Actions API, as `_bot-usage` keeps the bots' usage.

    python3 .github/ci/pipeline_data.py rows <path>    merge the rows on stdin (a JSON array of objects,
                                                      each with `day` and `site`) into the JSON file
                                                      <path>, a row a (day, site), newest fields winning
    python3 .github/ci/pipeline_data.py lines <path>   append the JSON lines on stdin to <path>, each
                                                      once: a line the file already holds is left out
    python3 .github/ci/pipeline_data.py put <path>     replace <path> with the JSON value on stdin, a
                                                      list that is read whole each day: an unchanged
                                                      value makes no commit
    python3 .github/ci/pipeline_data.py read <path>    print <path> from the branch; nothing if it or
                                                      the branch is not there yet

The branch is `_pipeline-data` (PIPELINE_DATA_BRANCH), an orphan this script creates on its first
write. Its files:

    hosts/usage.json          cf-spend.yml's and db-size.yml's rows, one a day a site: `database_mb`,
                              `awake_hours` and `disk_io_percent` for `production` and `staging`,
                              `egress_gb` for `organization` (Supabase bills egress to the organization)
                              and `usage_dollars` for `account` (Cloudflare's bill carries no site).
                              A day's row is merged, so a second run the same day changes nothing, and
                              rows older than ROWS_KEPT_DAYS before the newest are dropped.
    gather/<YYYY-MM>.jsonl    the gather ledger (#6020, R6020000): a line for each part a gather run
                              played and for each batch a filing folded, in the month of its day
                              (.github/ci/gather_ledger.py names the fields)
    super/<YYYY-MM>.jsonl     a line a super run on `_staging` (#6077): its date, run, commit, halves,
                              whether the gating half passed, how many findings stand and the oldest
                              one's age (scripts/findings.py `line`), appended by super.yml's
                              `run-line` job in the month of its date
    waiting.json              the open issues a workflow opened that wait on a person, oldest first
                              (#6078, scripts/waiting.py's `waiting`), and the time spec-fold.yml's
                              daily run listed them (`at`), replaced whole each run (`put`)

The dev dashboard's Pipeline tab (apps/admin/worker/pipeline.ts) reads every one of them.

A write is one commit pushed by the workflow's own token (GH_TOKEN, `contents: write`), fetched again
and redone when another job pushed first, PUSH_TRIES times at most. The remote is
PIPELINE_DATA_REMOTE when set (the tests' bare repository), else the repository on github.com.
Python's standard library and git only; bot/tests/test_pipeline_data.py tests it.
"""

import base64
import datetime
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

BRANCH = "_pipeline-data"
# How many times a write is fetched again and redone when another job pushed between its fetch and
# its push: db-size.yml's two sites and cf-spend.yml may all write within the same minute.
PUSH_TRIES = 5
# hosts/usage.json keeps this many days before its newest row: over a year of four rows a day stays
# under 250 KB, small enough for the dev dashboard's Worker to read whole.
ROWS_KEPT_DAYS = 400
AUTHOR = ("github-actions[bot]", "41898282+github-actions[bot]@users.noreply.github.com")


class Bad(Exception):
    """Input the script refuses, or a push that never landed; its message says which."""


def remote():
    given = os.environ.get("PIPELINE_DATA_REMOTE")
    if given:
        return given, {}
    repository, token = os.environ.get("GITHUB_REPOSITORY"), os.environ.get("GH_TOKEN")
    if not repository or not token:
        raise Bad("GITHUB_REPOSITORY and GH_TOKEN say where the data branch is and who writes it")
    # The token travels in git's environment, never on a command line or in the remote's URL.
    basic = base64.b64encode(f"x-access-token:{token}".encode()).decode()
    env = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "http.https://github.com/.extraheader",
           "GIT_CONFIG_VALUE_0": f"AUTHORIZATION: basic {basic}"}
    return f"https://github.com/{repository}.git", env


def git(cwd, *args, env=None, check=True):
    result = subprocess.run(["git", *args], cwd=cwd, env={**os.environ, **(env or {})},
                            capture_output=True, text=True)
    if check and result.returncode != 0:
        raise Bad(f"git {args[0]} failed: {result.stderr.strip()[-400:]}")
    return result


def checkout(work):
    """The branch's newest commit in `work`, or an empty orphan when the remote has no such branch."""
    url, env = remote()
    branch = os.environ.get("PIPELINE_DATA_BRANCH", BRANCH)
    git(work, "init", "-q")
    git(work, "remote", "add", "origin", url)
    fetched = git(work, "fetch", "-q", "--depth", "1", "origin", branch, env=env, check=False)
    if fetched.returncode == 0:
        git(work, "checkout", "-q", "-B", branch, "FETCH_HEAD")
    elif "couldn't find remote ref" in fetched.stderr:
        git(work, "checkout", "-q", "--orphan", branch)
    else:
        raise Bad(f"git fetch failed: {fetched.stderr.strip()[-400:]}")
    return branch, env


def merged_rows(text, rows):
    """hosts/usage.json's text with `rows` merged in: one row a (day, site), a new field replacing the
    old and a null changing nothing, sorted, one row a line."""
    held = json.loads(text) if text.strip() else []
    if not isinstance(held, list):
        raise Bad("the file is not a JSON array of rows")
    by_key = {(row["day"], row["site"]): row for row in held}
    for row in rows:
        if not isinstance(row, dict) or not isinstance(row.get("day"), str) or not isinstance(row.get("site"), str):
            raise Bad(f"a row is an object with a `day` and a `site`: {json.dumps(row)[:200]}")
        datetime.date.fromisoformat(row["day"])
        into = by_key.setdefault((row["day"], row["site"]), {"day": row["day"], "site": row["site"]})
        into.update({name: value for name, value in row.items() if value is not None})
    if not by_key:
        return "[]\n"
    newest = max(day for day, _ in by_key)
    oldest = (datetime.date.fromisoformat(newest) - datetime.timedelta(days=ROWS_KEPT_DAYS)).isoformat()
    kept = [by_key[key] for key in sorted(by_key) if key[0] >= oldest]
    return "[\n" + ",\n".join(json.dumps(row, separators=(",", ":")) for row in kept) + "\n]\n"


def appended_lines(text, lines):
    """A JSON-lines file's text with each of `lines` it does not hold yet added at its end."""
    held = set(text.splitlines())
    out = text if not text or text.endswith("\n") else text + "\n"
    for line in lines:
        line = line.strip()
        if not line:
            continue
        if not isinstance(json.loads(line), dict):
            raise Bad(f"a line is one JSON object: {line[:200]}")
        if line not in held:
            held.add(line)
            out += line + "\n"
    return out


def put_value(value):
    """A JSON value as `put` writes it: the same text for the same value, so a repeat makes no commit."""
    return json.dumps(value, indent=1, sort_keys=True) + "\n"


def write(path, change, message):
    """Apply `change` (the file's text to its new text) to `path` on the branch and push it. True when
    the file changed."""
    if Path(path).is_absolute() or ".." in Path(path).parts:
        raise Bad(f"{path}: a path inside the branch")
    last = ""
    for _ in range(PUSH_TRIES):
        with tempfile.TemporaryDirectory(prefix="pipeline-data-") as work:
            branch, env = checkout(work)
            file = Path(work) / path
            before = file.read_text(encoding="utf-8") if file.exists() else ""
            after = change(before)
            if after == before:
                return False
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(after, encoding="utf-8")
            git(work, "add", "--", path)
            git(work, "-c", f"user.name={AUTHOR[0]}", "-c", f"user.email={AUTHOR[1]}", "commit", "-q", "-m", message)
            pushed = git(work, "push", "-q", "origin", f"HEAD:refs/heads/{branch}", env=env, check=False)
            if pushed.returncode == 0:
                return True
            last = pushed.stderr.strip()[-400:]
    raise Bad(f"the push to the data branch was refused {PUSH_TRIES} times: {last}")


def read(path):
    with tempfile.TemporaryDirectory(prefix="pipeline-data-") as work:
        checkout(work)
        file = Path(work) / path
        return file.read_text(encoding="utf-8") if file.exists() else ""


def main(argv):
    if len(argv) != 3 or argv[1] not in ("rows", "lines", "put", "read"):
        print(__doc__, file=sys.stderr)
        return 2
    command, path = argv[1], argv[2]
    if command == "read":
        sys.stdout.write(read(path))
        return 0
    given = sys.stdin.read()
    if command == "rows":
        rows = json.loads(given) if given.strip() else []
        changed = write(path, lambda text: merged_rows(text, rows), f"{path}: {len(rows)} row(s)")
    elif command == "put":
        text = put_value(json.loads(given))
        changed = write(path, lambda _: text, f"{path}: replaced")
    else:
        lines = given.splitlines()
        changed = write(path, lambda text: appended_lines(text, lines), f"{path}: {len(lines)} line(s)")
    print(f"{path}: {'written' if changed else 'nothing new'}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except (Bad, ValueError, KeyError) as error:
        print(f"pipeline_data.py: {error}", file=sys.stderr)
        sys.exit(1)
