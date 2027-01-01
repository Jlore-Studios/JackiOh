"""Which pull requests into production scripts/promote-production.sh merges, and which runs wake it.

The script opens each promotion pull request itself, on a promote/ branch of this repository, as one of
two identities: github-actions[bot] (GH_TOKEN, a commit's that super passed on staging) or the account of
BOT_GITHUB_TOKEN (PROMOTE_TOKEN, every other one). So `pending` takes only an open pull request into
production whose head is a promote/ branch of this repository (`isCrossRepository` false) and whose
author is one of PROMOTERS; a pull request from a fork, or by anyone else, is left alone, whatever its
branch is called. And each way one merges (a passing super run, `/skip-super`, a manual run with a
reason) passes its commit through `vet` first: a commit of `_staging` whose push-to-main CI passed.
merge_pr refuses a commit `vet` did not pass in the same run.

promote-production.yml's jobs that read a `workflow_run` act only on a run of this repository's own
branches: `github.event.workflow_run.head_repository.full_name == github.repository`.

The cases run the real script in a throwaway clone of main alone, as the workflow checks out, against
a `gh` stand-in that keeps its state in JSON, runs each --jq through the real jq and merges for real
with git; and they evaluate the workflow's `if:` expressions for runs of this repository and of a fork."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / "scripts" / "promote-production.sh"
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "promote-production.yml"
#: The night bot's config, whose bot_login is the account BOT_GITHUB_TOKEN belongs to.
HARNESS_CONFIG = REPO_ROOT / ".harness" / "config.json"
SECRETS_DOC = REPO_ROOT / "docs" / "repository-secrets.md"
#: How `gh` names github-actions[bot] as an author.
ACTIONS_LOGIN = "app/github-actions"
REPO = "acme/game"
#: The clock every run reads (NOW), and when the production issue it finds was opened.
NOW = int(datetime(2026, 12, 15, 12, 0, tzinfo=timezone.utc).timestamp())
OPENED = "2026-12-15T11:00:00Z"
LABEL = "production merge"
#: The tokens a run's `gh` calls go out with: GH_TOKEN, the Actions token, and PROMOTE_TOKEN, the bot's.
ACTIONS_TOKEN = "actions"
BOT_TOKEN = "bot"


def bot_login() -> str:
    return json.loads(HARNESS_CONFIG.read_text(encoding="utf-8"))["bot_login"]


def promoters_default(script: str) -> list[str]:
    found = re.findall(r'^: "\$\{PROMOTERS:=([^}]*)\}"', script, re.M)
    assert len(found) == 1, found
    return found[0].split(",")


# --- the workflow's `if:` expressions ------------------------------------------------------------

def job_block(text: str, job: str) -> str:
    """The lines of one job of a workflow's `jobs:`."""
    start = re.search(rf"(?m)^  {re.escape(job)}:\n", text)
    assert start, job
    end = re.compile(r"(?m)^  [A-Za-z0-9_-]+:\n|^\S").search(text, start.end())
    return text[start.end(): end.start() if end else len(text)]


def job_names(text: str) -> list[str]:
    jobs = text[re.search(r"(?m)^jobs:\n", text).end():]
    return re.findall(r"(?m)^  ([A-Za-z0-9_-]+):\n", jobs)


def job_if(text: str, job: str) -> str:
    """A job's `if:` expression, a folded block read as one line, without `${{ }}`."""
    lines = job_block(text, job).split("\n")
    for k, line in enumerate(lines):
        head = re.match(r"^    if: ?(.*)$", line)
        if not head:
            continue
        value = head.group(1).strip()
        if value in (">-", ">", "|", "|-"):
            body = []
            for more in lines[k + 1:]:
                if more.strip() and len(more) - len(more.lstrip(" ")) <= 4:
                    break
                body.append(more.strip())
            value = " ".join(b for b in body if b)
        value = value.strip()
        if value.startswith("${{") and value.endswith("}}"):
            value = value[3:-2].strip()
        return value
    return ""


TOKEN = re.compile(r"\s+|(?P<s>'(?:[^']|'')*')|(?P<op>&&|\|\||==|!=|!|\(|\)|,)"
                   r"|(?P<id>[A-Za-z_][A-Za-z0-9_-]*(?:\.(?:[A-Za-z_][A-Za-z0-9_-]*|\*))*)")


def lookup(context: dict, name: str):
    value = [context]
    for part in name.split("."):
        nxt = []
        for v in value:
            if part == "*" and isinstance(v, list):
                nxt.extend(v)
            elif part == "*" and isinstance(v, dict):
                nxt.extend(v.values())
            elif isinstance(v, dict):
                nxt.append(v.get(part))
            else:
                nxt.append(None)
        value = nxt
    return value if "*" in name.split(".") else value[0]


def _eq(a, b) -> bool:
    if isinstance(a, str) and isinstance(b, str):
        return a.lower() == b.lower()
    return a == b


FUNCTIONS = {
    "startsWith": lambda a, b: str(a or "").lower().startswith(str(b or "").lower()),
    "contains": lambda a, b: any(_eq(x, b) for x in a) if isinstance(a, list) else str(b or "").lower() in str(a or "").lower(),
    "fromJSON": json.loads,
    "cancelled": lambda: False,
    "always": lambda: True,
}


def evaluate(expression: str, context: dict) -> bool:
    """A GitHub Actions expression, as far as the workflow's jobs use the language: contexts,
    strings, ==, !=, !, &&, ||, parentheses and the functions above."""
    out = []
    pos = 0
    while pos < len(expression):
        m = TOKEN.match(expression, pos)
        if not m or m.end() == pos:
            raise ValueError(f"cannot read {expression[pos:pos + 40]!r}")
        pos = m.end()
        if m.group("s") is not None:
            out.append(repr(m.group("s")[1:-1].replace("''", "'")))
        elif m.group("op") is not None:
            op = m.group("op")
            out.append({"&&": " and ", "||": " or ", "!": " not ", "==": " == ", "!=": " != "}.get(op, op))
        elif m.group("id") is not None:
            name = m.group("id")
            if name in FUNCTIONS and expression[pos:].lstrip().startswith("("):
                out.append(f"_f[{name!r}]")
            elif name in ("true", "false", "null"):
                out.append({"true": "True", "false": "False", "null": "None"}[name])
            else:
                out.append(f"_c({name!r})")
    # == and != compare strings without case, as GitHub does.
    source = re.sub(r"(_c\('[^']*'\)|'(?:[^'\\]|\\.)*')\s*(==|!=)\s*(_c\('[^']*'\)|'(?:[^'\\]|\\.)*')",
                    lambda g: f"{'' if g.group(2) == '==' else 'not '}_eq({g.group(1)}, {g.group(3)})", "".join(out))
    return bool(eval(source, {"__builtins__": {}}, {"_f": FUNCTIONS, "_c": lambda n: lookup(context, n), "_eq": _eq}))


def run_of(name: str, event: str, branch: str, conclusion: str, head_repository: str) -> dict:
    """The context of a `workflow_run` event: a finished run of workflow `name`, as GitHub sends it. The
    event's `name` is the run's own, which super.yml's `run-name` sets for its half; `path` is the file."""
    path, run_name = {"CI": (".github/workflows/ci.yml", "CI"),
                      "super": (".github/workflows/super.yml", "super (gating)")}[name]
    return {
        "github": {
            "event_name": "workflow_run",
            "repository": REPO,
            "event": {"workflow_run": {"name": run_name, "path": path, "event": event, "head_branch": branch, "conclusion": conclusion,
                                       "head_repository": {"full_name": head_repository}}},
        },
        # As in the one repository that promotes (infra/README.md, The two owners).
        "vars": {"PIPELINE_OWNER": "true"},
        "needs": {},
        "inputs": {},
    }


#: The runs promote-production.yml wakes on, as (workflow, event, branch, conclusion).
RUNS = (
    ("CI", "push", "main", "success"),
    ("super", "pull_request", "promote/20261215-abc1234", "success"),
    ("super", "pull_request", "promote/20261215-abc1234", "failure"),
    ("super", "workflow_dispatch", "_staging", "success"),
)


class WorkflowTests(unittest.TestCase):
    def setUp(self):
        self.text = WORKFLOW.read_text(encoding="utf-8")

    def test_the_promote_job_wakes_on_this_repositorys_runs_and_never_on_a_forks(self):
        expression = job_if(self.text, "promote")
        for run in RUNS:
            with self.subTest(run):
                own = evaluate(expression, run_of(*run, REPO))
                fork = evaluate(expression, run_of(*run, "someone/game"))
                # A failed super run on a promotion pull request wakes it too: the script says so.
                self.assertTrue(own, run)
                self.assertFalse(fork, run)

    def test_the_report_job_reports_a_failed_promotion_only_for_this_repositorys_run(self):
        expression = job_if(self.text, "report")
        for head_repository, want in ((REPO, True), ("someone/game", False)):
            with self.subTest(head_repository):
                context = run_of("super", "pull_request", "promote/20261215-abc1234", "success", head_repository)
                context["needs"] = {"promote": {"result": "failure", "outputs": {"refused": ""}},
                                    "deploy": {"result": "skipped"}}
                self.assertEqual(evaluate(expression, context), want)

    def test_a_copy_without_the_owner_variable_runs_neither_job(self):
        # #8241: an unset variable is no owner, whatever the event.
        for job in ("promote", "report"):
            for variables in ({}, {"PIPELINE_OWNER": ""}, {"PIPELINE_OWNER": "false"}, {"RELEASE_LINE_OWNER": "true"}):
                for run in RUNS:
                    with self.subTest(job=job, vars=variables, run=run):
                        context = {**run_of(*run, REPO), "vars": variables}
                        context["needs"] = {"promote": {"result": "failure", "outputs": {"refused": ""}},
                                            "deploy": {"result": "skipped"}}
                        self.assertFalse(evaluate(job_if(self.text, job), context))
                        self.assertTrue(job == "report" or evaluate(job_if(self.text, job),
                                                                    {**context, "vars": {"PIPELINE_OWNER": "true"}}))

    def test_every_job_that_reads_a_workflow_run_needs_this_repositorys_branch(self):
        reading = [job for job in job_names(self.text) if "github.event.workflow_run." in job_if(self.text, job)]
        self.assertEqual(sorted(reading), ["promote", "report"])
        for job in reading:
            for run in RUNS:
                for promote in ("failure", "success", "skipped"):
                    with self.subTest(job=job, run=run, promote=promote):
                        context = run_of(*run, "someone/game")
                        context["needs"] = {"promote": {"result": promote, "outputs": {"refused": ""}},
                                            "deploy": {"result": "skipped"}}
                        self.assertFalse(evaluate(job_if(self.text, job), context))

    def test_the_promote_job_checks_out_mains_history_alone_without_its_blobs(self):
        # #8384: every branch with every blob took seven to ten minutes of the job's ten, and a run cut
        # off after it merged never deployed. The throwaway world's runner clones main alone to match.
        block = job_block(self.text, "promote")
        self.assertNotIn("fetch-depth: 0", block)
        checkout = block[block.index("        with:\n          ref: main\n"):]
        checkout = checkout[:checkout.index("\n\n")]
        self.assertIn("          fetch-depth: 2147483647\n", checkout)
        self.assertIn("          filter: blob:none\n", checkout)
        self.assertGreaterEqual(int(re.search(r"(?m)^    timeout-minutes: (\d+)$", block).group(1)), 10)

    def test_the_technical_log_checks_out_main_alone_with_its_files(self):
        # Every branch took 16 minutes of the job's twenty, and the log of a promotion was never written.
        # The log reads each commit's files, so the checkout keeps the blobs.
        block = job_block(self.text, "technical-log")
        self.assertNotIn("fetch-depth: 0", block)
        self.assertIn("          ref: main\n          fetch-depth: 2147483647\n          token: ", block)

    def test_the_evaluation_sees_the_check_it_is_about(self):
        # Without the head_repository clause, the fork's super run on a promote/ branch would wake the
        # job: so the cases above fail when the clause goes.
        clause = "&& github.event.workflow_run.head_repository.full_name == github.repository\n"
        block = job_block(self.text, "promote")
        self.assertEqual(block.count(clause), 1)
        changed = self.text.replace(block, block.replace(clause, ""))
        self.assertTrue(evaluate(job_if(changed, "promote"),
                                 run_of("super", "pull_request", "promote/20261215-abc1234", "success", "someone/game")))
        # And an expression the evaluator reads wrongly would show here.
        self.assertTrue(evaluate("!cancelled() && (a.b == 'X' || contains(fromJSON('[\"y\"]'), c))", {"a": {"b": "x"}}))
        self.assertFalse(evaluate("a.b != 'x' || !(c.d == 'e')", {"a": {"b": "X"}, "c": {"d": "e"}}))


class IdentityTests(unittest.TestCase):
    def test_promoters_are_the_two_identities_the_workflow_opens_promotions_as(self):
        script = SCRIPT.read_text(encoding="utf-8")
        self.assertEqual(sorted(promoters_default(script)), sorted([ACTIONS_LOGIN, bot_login()]))
        # GH_TOKEN is the Actions token, github-actions[bot]; PROMOTE_TOKEN is BOT_GITHUB_TOKEN, or the
        # Actions token when the secret is not set.
        step = job_block(WORKFLOW.read_text(encoding="utf-8"), "promote")
        step = step[step.index("- name: promote production and keep its issue"):]
        self.assertIn("          GH_TOKEN: ${{ github.token }}\n", step)
        self.assertIn("          PROMOTE_TOKEN: ${{ secrets.BOT_GITHUB_TOKEN || github.token }}\n", step)
        set_here = re.findall(r"(?m)^ +PROMOTERS: *(.*)$", step)
        for value in set_here:
            self.assertEqual(sorted(value.strip("\"'").split(",")), sorted([ACTIONS_LOGIN, bot_login()]))
        # BOT_GITHUB_TOKEN is the night bot's account's token.
        row = next(line for line in SECRETS_DOC.read_text(encoding="utf-8").split("\n") if line.startswith("| `BOT_GITHUB_TOKEN` |"))
        self.assertIn(f"`@{bot_login()}`", row)


# --- the script, in a throwaway world ----------------------------------------------------------------

#: gh against $FAKE_GH_DIR/state.json. `pr list` prints the fields --json names of each open pull
#: request into --base; `pr create` records the author its token belongs to ($FAKE_GH_LOGINS) and the
#: head commit of the branch; `pr merge` merges for real into origin ($FAKE_GH_ORIGIN). Every call is
#: logged with its token.
FAKE_GH = r'''#!/usr/bin/env python3
import json, os, subprocess, sys, tempfile
d = os.environ["FAKE_GH_DIR"]
origin = os.environ["FAKE_GH_ORIGIN"]
logins = json.loads(os.environ["FAKE_GH_LOGINS"])
path = os.path.join(d, "state.json")
st = json.load(open(path))
argv = sys.argv[1:]
VALUE = {"--title", "--label", "--body-file", "--body", "--base", "--head", "--state", "--limit", "--json", "--jq",
         "--reason", "--comment", "--color", "--description", "--workflow", "--branch", "--event", "--status",
         "--commit", "--match-head-commit", "--assignee", "-X", "-f", "--search"}
pos, flag = [], {}
i = 0
while i < len(argv):
    a = argv[i]
    if a in VALUE:
        flag.setdefault(a, []).append(argv[i + 1]); i += 2; continue
    if a.startswith("-"):
        flag[a] = [True]
    else:
        pos.append(a)
    i += 1
f = lambda k: flag[k][0] if k in flag else None
token = os.environ.get("GH_TOKEN", "")
st["log"].append([token] + argv)
printed = []
def git(*args, cwd=None):
    return subprocess.run(["git", "-c", "user.name=gh", "-c", "user.email=gh@example.com", "-c", "commit.gpgsign=false", *args],
                          cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()
def out(data):
    jq = f("--jq")
    if jq is None:
        printed.append(json.dumps(data) + "\n"); return
    r = subprocess.run(["jq", "-r", jq], input=json.dumps(data), capture_output=True, text=True, env=os.environ)
    if r.returncode:
        sys.stderr.write(r.stderr); sys.exit(1)
    printed.append(r.stdout)
def issue(n):
    return next(x for x in st["issues"] if x["number"] == int(n))
def pull(n):
    return next(x for x in st["prs"] if x["number"] == int(n))
def bot_comment(n, body):
    st["next_comment"] += 1
    issue(n)["comments"].append({"id": st["next_comment"], "login": "github-actions[bot]", "type": "Bot", "assoc": "NONE", "body": body})
a, b = (pos + ["", ""])[:2]
if a == "label":
    pass
elif (a, b) == ("issue", "list"):
    search = f("--search") or ""
    if search.startswith('in:title "'):
        phrase = search[len('in:title "'):search.index('"', len('in:title "'))]
        found = [x for x in st["issues"] if x["state"] == "open" and phrase in x["title"]]
    else:
        found = [x for x in st["issues"] if x["state"] == "open" and f("--label") in x["labels"]]
    out([{"number": x["number"], "title": x["title"]} for x in found])
elif (a, b) == ("issue", "view"):
    x = issue(pos[2])
    out({"title": x["title"], "body": x["body"], "createdAt": x["createdAt"]})
elif (a, b) == ("issue", "create"):
    st["next"] += 1
    n = st["next"]
    st["issues"].append({"number": n, "title": f("--title"), "body": open(f("--body-file")).read(), "labels": flag["--label"],
                         "state": "open", "createdAt": os.environ["FAKE_GH_NOW_ISO"], "comments": []})
    printed.append("https://github.com/acme/game/issues/%d\n" % n)
elif (a, b) == ("issue", "edit"):
    x = issue(pos[2])
    if f("--title") is not None: x["title"] = f("--title")
    if f("--body-file") is not None: x["body"] = open(f("--body-file")).read()
elif (a, b) == ("issue", "comment"):
    bot_comment(pos[2], f("--body"))
elif (a, b) == ("issue", "close"):
    issue(pos[2])["state"] = "closed"
elif (a, b) == ("run", "list") and f("--workflow") == "super.yml" and f("--commit") is None:
    out([r for r in reversed(st["staging_super"]) if f("--status") is None or r["conclusion"] == f("--status")])
elif (a, b) == ("run", "list") and f("--workflow") == "super.yml":
    out([r["run"] for r in st["super"] if r["branch"] == f("--branch") and r["sha"] == f("--commit")][-1:])
elif (a, b) == ("run", "list") and f("--workflow") == "ci.yml":
    if f("--branch") != "main" or f("--event") != "push":
        sys.stderr.write("unexpected ci.yml run list\n"); sys.exit(2)
    if f("--commit") is not None:
        out([{"headSha": f("--commit")}] if f("--commit") in st["green"] else [])
    elif f("--status") == "success":
        out([{"headSha": s} for s in reversed(st["green"])][:1])
    else:
        out([{"headSha": s, "status": "completed", "conclusion": "success"} for s in reversed(st["green"])])
elif (a, b) == ("pr", "list"):
    fields = f("--json").split(",")
    out([{k: p[k] for k in fields} for p in st["prs"] if p["state"] == "OPEN" and p["baseRefName"] == f("--base")])
elif (a, b) == ("pr", "create"):
    st["next"] += 1
    n = st["next"]
    head = f("--head")
    st["prs"].append({"number": n, "headRefName": head, "headRefOid": git("rev-parse", "refs/heads/" + head, cwd=origin),
                      "baseRefName": f("--base"), "isCrossRepository": False, "author": {"login": logins[token]},
                      "state": "OPEN", "merged": False, "comments": []})
    printed.append("https://github.com/acme/game/pull/%d\n" % n)
elif (a, b) == ("pr", "comment"):
    pull(pos[2])["comments"].append(f("--body"))
elif (a, b) == ("pr", "close"):
    pull(pos[2])["state"] = "CLOSED"
elif (a, b) == ("pr", "merge"):
    p = pull(pos[2])
    if p["headRefOid"] != f("--match-head-commit"):
        sys.stderr.write("head moved\n"); sys.exit(1)
    tmp = tempfile.mkdtemp(dir=d)
    git("clone", "-q", origin, tmp)
    git("checkout", "-q", p["baseRefName"], cwd=tmp)
    git("merge", "--no-ff", "-q", "-m", "Merge pull request #%d from %s" % (p["number"], p["headRefName"]), p["headRefOid"], cwd=tmp)
    git("push", "-q", "origin", p["baseRefName"], cwd=tmp)
    p["state"], p["merged"] = "MERGED", True
elif a == "api":
    parts = b.split("/")
    if b.endswith("/comments") and parts[3] == "issues":
        out([{"id": c["id"], "user": {"login": c["login"], "type": c["type"]}, "author_association": c["assoc"],
              "created_at": os.environ["FAKE_GH_NOW_ISO"], "body": c["body"]} for c in issue(parts[4])["comments"]])
    elif b.endswith("/reactions"):
        st["reactions"].append({"comment": int(parts[5]), "content": f("-f").split("=", 1)[1]})
    elif "/deployments" in b:
        out([])
    elif "/git/refs/heads/" in b and f("-X") == "DELETE":
        subprocess.run(["git", "update-ref", "-d", "refs/heads/" + b.split("/git/refs/heads/", 1)[1]], cwd=origin, check=False)
    else:
        sys.stderr.write("fake gh: unsupported api call %s\n" % argv); sys.exit(2)
else:
    sys.stderr.write("fake gh: unsupported %s\n" % argv); sys.exit(2)
json.dump(st, open(path, "w"))
sys.stdout.write("".join(printed))
'''


class World:
    """origin (a bare repository: main and `_staging` at c3, all green, `_production` at c1), the
    stand-in's state, and a fresh clone of origin for each run, as the workflow's checkout is."""

    def __init__(self, test: unittest.TestCase):
        self.test = test
        self.root = Path(tempfile.mkdtemp(prefix="promotion-prs-"))
        test.addCleanup(shutil.rmtree, self.root, True)
        self.origin = self.root / "origin.git"
        self.work = self.root / "work"
        (self.root / "bin").mkdir()
        (self.root / "gh").mkdir()
        (self.root / "bin" / "gh").write_text(FAKE_GH)
        (self.root / "bin" / "gh").chmod(0o755)
        (self.root / "gitconfig").write_text("")
        self.runs = 0
        self.save({"next": 10, "next_comment": 1000, "issues": [], "prs": [], "green": [], "super": [],
                   "staging_super": [], "reactions": [], "log": []})
        self.git(self.root, "init", "-q", "--bare", "-b", "main", str(self.origin))
        self.git(self.root, "init", "-q", "-b", "main", str(self.work))
        self.git(self.work, "remote", "add", "origin", str(self.origin))
        self.sha: dict[str, str] = {}
        self.commit("c1")
        self.git(self.work, "push", "-q", "origin", f"{self.sha['c1']}:refs/heads/_production")
        self.commit("c2")
        self.commit("c3")
        self.stage(self.sha["c3"])

    def env(self) -> dict[str, str]:
        return {"PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", "HOME": str(self.root),
                "GIT_CONFIG_GLOBAL": str(self.root / "gitconfig"), "GIT_CONFIG_NOSYSTEM": "1"}

    def git(self, cwd: Path, *args: str) -> str:
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args],
                              cwd=cwd, env=self.env(), check=True, capture_output=True, text=True).stdout.strip()

    def state(self) -> dict:
        return json.loads((self.root / "gh" / "state.json").read_text())

    def save(self, state: dict) -> None:
        (self.root / "gh" / "state.json").write_text(json.dumps(state))

    def edit(self, change) -> None:
        state = self.state()
        change(state)
        self.save(state)

    def commit(self, name: str, branch: str = "main", green: bool = True) -> str:
        """A commit on `branch` (main, or a branch of its own started from main)."""
        if branch == "main":
            if self.sha:
                self.git(self.work, "checkout", "-q", "main")
        else:
            self.git(self.work, "checkout", "-q", "-B", branch, "main")
        (self.work / "app.txt").write_text(f"{name}\n")
        self.git(self.work, "add", "-A")
        self.git(self.work, "commit", "-q", "-m", f"change {name}")
        self.git(self.work, "push", "-q", "origin", f"HEAD:refs/heads/{branch}")
        sha = self.git(self.work, "rev-parse", "HEAD")
        self.sha[name] = sha
        if green and branch == "main":
            self.edit(lambda s: s["green"].append(sha))
        return sha

    def stage(self, sha: str) -> None:
        self.git(self.origin, "update-ref", "refs/heads/_staging", sha)

    def production(self) -> str:
        return self.git(self.origin, "rev-parse", "refs/heads/_production")

    def tree(self, rev: str) -> str:
        return self.git(self.origin, "rev-parse", f"{rev}^{{tree}}")

    def pull_request(self, number: int, head: str, sha: str, author: str, cross: bool = False) -> None:
        """An open pull request into production. A fork's branch is not in origin; this repository's is."""
        if not cross:
            self.git(self.origin, "update-ref", f"refs/heads/{head}", sha)
        self.edit(lambda s: s["prs"].append({"number": number, "headRefName": head, "headRefOid": sha, "baseRefName": "_production",
                                             "isCrossRepository": cross, "author": {"login": author}, "state": "OPEN",
                                             "merged": False, "comments": []}))

    def super_run(self, branch: str, sha: str, conclusion: str, run_id: int = 500, attempt: int = 1) -> None:
        self.edit(lambda s: s["super"].append({"branch": branch, "sha": sha, "run": {
            "databaseId": run_id, "attempt": attempt, "status": "completed", "conclusion": conclusion,
            "url": f"https://github.com/acme/game/actions/runs/{run_id}"}}))

    def production_issue(self, *commands: tuple[str, str]) -> None:
        """The open production issue, #1, with a comment for each (login, body), from collaborators."""
        def add(s):
            comments = []
            for login, body in commands:
                s["next_comment"] += 1
                comments.append({"id": s["next_comment"], "login": login, "type": "User", "assoc": "COLLABORATOR", "body": body})
            s["issues"].append({"number": 1, "title": "Production: commits on main are not live yet",
                                "body": "<!-- promote-production last=0 reported=- daily=- -->\n", "labels": [LABEL, "human"],
                                "state": "open", "createdAt": OPENED, "comments": comments})
        self.edit(add)

    def run(self, event: str, **extra: str) -> subprocess.CompletedProcess:
        self.runs += 1
        runner = self.root / f"runner-{self.runs}"
        # main's alone, as the workflow checks out: the script fetches staging and production itself.
        self.git(self.root, "clone", "-q", "--single-branch", "--branch", "main", str(self.origin), str(runner))
        env = {**self.env(), "GITHUB_REPOSITORY": REPO, "GITHUB_STEP_SUMMARY": "/dev/null",
               "GITHUB_OUTPUT": str(self.root / f"output-{self.runs}"), "EVENT": event, "NOW": str(NOW),
               "GH_TOKEN": ACTIONS_TOKEN, "PROMOTE_TOKEN": BOT_TOKEN, "MERGE_RETRY_SECONDS": "0", "ACTOR": "maintainer",
               "FAKE_GH_DIR": str(self.root / "gh"), "FAKE_GH_ORIGIN": str(self.origin),
               "FAKE_GH_NOW_ISO": datetime.fromtimestamp(NOW, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
               "FAKE_GH_LOGINS": json.dumps({ACTIONS_TOKEN: ACTIONS_LOGIN, BOT_TOKEN: bot_login()}), **extra}
        return subprocess.run(["bash", str(SCRIPT)], cwd=runner, env=env, capture_output=True, text=True)

    def ok(self, result: subprocess.CompletedProcess) -> subprocess.CompletedProcess:
        self.test.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def pr(self, number: int) -> dict:
        return next(p for p in self.state()["prs"] if p["number"] == number)

    def calls_on(self, number: int) -> list[list[str]]:
        """Every `pr` call that acted on pull request `number`, and every deletion of its branch."""
        head = self.pr(number)["headRefName"]
        return [c for c in self.state()["log"]
                if (c[1:2] == ["pr"] and c[2:3] != ["list"] and str(number) in c[3:4])
                or (c[1:2] == ["api"] and any(arg.endswith("/git/refs/heads/" + head) for arg in c))]

    def said(self) -> list[str]:
        """What the run said on the production issue."""
        return [c["body"] for i in self.state()["issues"] for c in i["comments"] if c["login"] == "github-actions[bot]"]


def needs_tools(test: unittest.TestCase) -> None:
    for tool in ("git", "jq", "bash"):
        test.assertIsNotNone(shutil.which(tool), f"{tool} is needed to run the script")


class PendingTests(unittest.TestCase):
    """Which open pull requests into production the script takes for its own."""

    def setUp(self):
        needs_tools(self)

    def test_its_own_promotion_pull_request_merges_once_super_passes(self):
        # As each identity the script opens one as: the bot (PROMOTE_TOKEN) and, with no
        # BOT_GITHUB_TOKEN, github-actions[bot].
        for promote_token, login in ((BOT_TOKEN, bot_login()), (ACTIONS_TOKEN, ACTIONS_LOGIN)):
            with self.subTest(login):
                w = World(self)
                w.production_issue(("maintainer", "/promote"))
                w.ok(w.run("issue_comment", PROMOTE_TOKEN=promote_token))
                [opened] = w.state()["prs"]
                self.assertEqual((opened["author"]["login"], opened["isCrossRepository"], opened["headRefOid"]),
                                 (login, False, w.sha["c3"]))
                self.assertEqual(w.production(), w.sha["c1"])
                w.super_run(opened["headRefName"], w.sha["c3"], "success")
                w.ok(w.run("workflow_run", PROMOTE_TOKEN=promote_token))
                self.assertTrue(w.pr(opened["number"])["merged"])
                self.assertEqual(w.tree(w.production()), w.tree(w.sha["c3"]))

    def test_a_pull_request_from_a_fork_is_not_a_promotion(self):
        # Its commit is staging's, green, and super passed on it: only where it comes from is wrong.
        for author in ("someone", bot_login()):
            with self.subTest(author):
                w = World(self)
                w.pull_request(2, "promote/20261215-fork", w.sha["c3"], author, cross=True)
                w.super_run("promote/20261215-fork", w.sha["c3"], "success")
                w.ok(w.run("workflow_run"))
                self.assertEqual(w.production(), w.sha["c1"])
                self.assertEqual((w.pr(2)["state"], w.pr(2)["merged"]), ("OPEN", False))
                self.assertEqual(w.calls_on(2), [])
                self.assertFalse([s for s in w.said() if "#2" in s], w.said())

    def test_a_pull_request_by_anyone_else_is_not_a_promotion(self):
        # A branch of this repository, named as the script names one, by another login: a person, or a
        # user account that is not the Actions app however it is named.
        for author in ("someone", "github-actions", "app/someone-else"):
            with self.subTest(author):
                w = World(self)
                w.pull_request(2, "promote/20261215-other", w.sha["c3"], author)
                w.super_run("promote/20261215-other", w.sha["c3"], "success")
                w.ok(w.run("workflow_run"))
                self.assertEqual(w.production(), w.sha["c1"])
                self.assertEqual((w.pr(2)["state"], w.pr(2)["merged"]), ("OPEN", False))
                self.assertEqual(w.calls_on(2), [])

    def test_neither_is_superseded_nor_cancelled(self):
        # `/promote` closes the open promotion it supersedes, and `/cancel` the open one: neither
        # touches a pull request the script did not open.
        for command in ("/promote", "/cancel"):
            with self.subTest(command):
                w = World(self)
                w.pull_request(2, "promote/20261215-fork", w.sha["c2"], "someone", cross=True)
                w.pull_request(3, "promote/20261215-other", w.sha["c2"], "someone")
                w.production_issue(("maintainer", command))
                w.ok(w.run("issue_comment"))
                for number in (2, 3):
                    self.assertEqual(w.pr(number)["state"], "OPEN")
                    self.assertEqual(w.calls_on(number), [])


class VetTests(unittest.TestCase):
    """Each way a promotion pull request merges vets its commit first."""

    def setUp(self):
        needs_tools(self)

    def unvetted(self, w: World, why: str) -> str:
        """A commit of this repository that `vet` refuses, and the reason it gives."""
        if why == "not on staging":
            return w.commit("side", branch="claude/side-work")
        sha = w.commit("c4", green=False)
        w.stage(sha)
        return sha

    def test_a_passing_super_run_merges_only_a_commit_vet_passes(self):
        for why, said in (("not on staging", "is not on `_staging` yet"), ("no green CI", "has no passing push-to-main CI run")):
            with self.subTest(why):
                w = World(self)
                sha = self.unvetted(w, why)
                w.pull_request(2, "promote/20261215-side", sha, bot_login())
                w.super_run("promote/20261215-side", sha, "success")
                w.ok(w.run("workflow_run"))
                self.assertEqual(w.production(), w.sha["c1"])
                self.assertEqual((w.pr(2)["state"], w.pr(2)["merged"]), ("OPEN", False))
                self.assertFalse([c for c in w.calls_on(2) if c[2:3] == ["merge"]])
                refused = [s for s in w.said() if "#2 does not merge" in s]
                self.assertEqual(len(refused), 1, w.said())
                self.assertIn(said, refused[0])
                # Said once a run attempt: the next wake-up says nothing new.
                w.ok(w.run("workflow_run"))
                self.assertEqual(len([s for s in w.said() if "#2 does not merge" in s]), 1, w.said())
                self.assertEqual(w.production(), w.sha["c1"])

    def test_skip_super_vets_the_open_pull_requests_commit(self):
        w = World(self)
        sha = self.unvetted(w, "not on staging")
        w.pull_request(2, "promote/20261215-side", sha, bot_login())
        w.production_issue(("maintainer", "/skip-super the fuzz wave is red on a seed this does not touch"))
        w.ok(w.run("issue_comment"))
        self.assertEqual(w.production(), w.sha["c1"])
        self.assertEqual((w.pr(2)["state"], w.pr(2)["merged"], w.pr(2)["comments"]), ("OPEN", False, []))
        self.assertEqual(w.calls_on(2), [])
        self.assertTrue([s for s in w.said() if s.startswith("#2 does not merge:") and "is not on `_staging` yet" in s], w.said())
        self.assertEqual([r["content"] for r in w.state()["reactions"]], ["confused"])

    def test_skip_super_still_merges_the_open_pull_request_when_vet_passes(self):
        w = World(self)
        w.pull_request(2, "promote/20261215-c3", w.sha["c3"], bot_login())
        w.production_issue(("maintainer", "/skip-super the fuzz wave is red on a seed this does not touch"))
        w.ok(w.run("issue_comment"))
        self.assertTrue(w.pr(2)["merged"])
        self.assertEqual(w.tree(w.production()), w.tree(w.sha["c3"]))
        self.assertEqual([r["content"] for r in w.state()["reactions"]], ["+1"])

    def test_a_manual_run_with_a_reason_vets_the_open_pull_requests_commit(self):
        w = World(self)
        sha = self.unvetted(w, "not on staging")
        w.pull_request(2, "promote/20261215-side", sha, bot_login())
        result = w.run("workflow_dispatch", INPUT_SKIP_REASON="the fuzz wave is red on a seed this does not touch")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("#2 does not merge:", result.stderr)
        self.assertEqual(w.production(), w.sha["c1"])
        self.assertEqual((w.pr(2)["state"], w.pr(2)["merged"]), ("OPEN", False))
        self.assertEqual(w.calls_on(2), [])

    def test_merge_pr_refuses_a_commit_vet_did_not_pass(self):
        # The functions alone, sourced without the events at the end: merge_pr stops before any git
        # or gh call unless VETTED names its commit.
        script = SCRIPT.read_text(encoding="utf-8")
        functions = script[:script.index("# --- the events ---")]
        a, b = "a" * 40, "b" * 40
        for vetted, sha in (("", a), (b, a), ("", "")):
            with self.subTest(vetted=vetted, sha=sha):
                result = subprocess.run(
                    ["bash", "-c", 'eval "$FUNCTIONS"; merge_pr 2 promote/x "$SHA"'], capture_output=True, text=True,
                    env={"PATH": os.environ["PATH"], "HOME": os.environ.get("HOME", "/tmp"), "FUNCTIONS": functions,
                         "GITHUB_REPOSITORY": REPO, "EVENT": "workflow_run", "VETTED": vetted, "SHA": sha})
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn("did not pass `vet` in this run", result.stderr)
                self.assertNotIn("share no history", result.stderr)


if __name__ == "__main__":
    unittest.main()
