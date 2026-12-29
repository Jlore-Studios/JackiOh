"""BOT_GITHUB_TOKEN's check (.github/actions/bot-token/check.sh, #6012): a refused token opens one
issue for people, titled for the cause and assigned to both owners, and a second workflow that meets
it comments there once; a rate limit or GitHub's own failure proves nothing and passes. The script
runs against stand-ins for curl (each call's answer from a table) and gh (an issue store in JSON,
its --jq run by the real jq). WrongSecretTest runs it as the workflows do, from each one's own step
through action.yml, against a GitHub that accepts one token: #8241 section 4's three steps, with no
live secret set wrong."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
ACTION = REPO_ROOT / ".github" / "actions" / "bot-token"
SCRIPT = ACTION / "check.sh"
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
TITLE = "`BOT_GITHUB_TOKEN` was refused"
TOKEN = "ghp_not-a-real-token-0123456789"

#: curl: `-o body -D headers -w '%{http_code}' ... url`; the answer is $FAKE_DIR/curl.json's entry
#: for the call's kind (user, repo, push), {"code": 200, "headers": {...}, "body": "..."}; a kind
#: with no entry is a 200 with no headers. With an "accepts" entry, a call that does not carry that
#: token is a 401, whatever its kind. Each call's arguments are logged, without the token.
FAKE_CURL = r"""#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
d = os.environ["FAKE_DIR"]
url = args[-1]
kind = "push" if "git-receive-pack" in url else "user" if url.endswith("/user") else "repo"
token = os.environ["FAKE_TOKEN"]
with open(os.path.join(d, "calls.log"), "a") as log:
    log.write(kind + " " + " ".join(a.replace(token, "<token>") for a in args) + "\n")
answers = json.load(open(os.path.join(d, "curl.json")))
answer = answers.get(kind, {"code": 200})
if "accepts" in answers and not any(a.endswith(answers["accepts"]) for a in args):
    answer = {"code": 401, "body": '{"message":"Bad credentials"}'}
if answer.get("fail"):
    sys.stderr.write("curl: (6) Could not resolve host\n")
    sys.exit(6)
with open(args[args.index("-D") + 1], "w") as f:
    f.write("HTTP/2 %d\r\n" % answer["code"])
    for k, v in answer.get("headers", {}).items():
        f.write("%s: %s\r\n" % (k, v))
with open(args[args.index("-o") + 1], "w") as f:
    f.write(answer.get("body", "{}"))
sys.stdout.write(str(answer["code"]))
"""

#: gh: issue list / view / comment / create / edit against $FAKE_DIR/gh.json, {"issues": [...]},
#: each {"number", "title", "body", "labels", "assignees", "comments": [body]}; --jq through jq.
FAKE_GH = r"""#!/usr/bin/env python3
import json, os, subprocess, sys
args = sys.argv[1:]
d = os.environ["FAKE_DIR"]
path = os.path.join(d, "gh.json")
st = json.load(open(path))
if os.environ.get("GH_TOKEN") != "run-token":
    sys.stderr.write("gh: not the run's token\n"); sys.exit(4)
def flag(name, many=False):
    vals = [args[i + 1] for i, a in enumerate(args) if a == name]
    return vals if many else (vals[0] if vals else None)
def out(data):
    jq = flag("--jq")
    if jq is None:
        print(json.dumps(data)); return
    r = subprocess.run(["jq", "-r", jq], input=json.dumps(data), capture_output=True, text=True)
    if r.returncode:
        sys.stderr.write(r.stderr); sys.exit(1)
    sys.stdout.write(r.stdout)
def find(n):
    return next(i for i in st["issues"] if i["number"] == int(n))
assert args[0] == "issue", args
if args[1] == "list":
    out([{"number": i["number"], "title": i["title"]} for i in st["issues"] if i.get("state", "open") == "open"])
elif args[1] == "view":
    i = find(args[2])
    out({"body": i["body"], "comments": [{"body": c} for c in i["comments"]]})
elif args[1] == "comment":
    find(args[2])["comments"].append(flag("--body"))
elif args[1] == "create":
    n = 100 + len(st["issues"])
    st["issues"].append({"number": n, "title": flag("--title"), "body": flag("--body"),
                         "labels": flag("--label", True), "assignees": [], "comments": []})
    print("https://github.com/acme/game/issues/%d" % n)
elif args[1] == "edit":
    find(args[2])["assignees"].append(flag("--add-assignee"))
else:
    sys.stderr.write("fake gh: unsupported %s\n" % args); sys.exit(2)
json.dump(st, open(path, "w"))
"""

CLASSIC = {"x-oauth-scopes": "public_repo, workflow"}


def expiry_in(days: int) -> str:
    return (datetime.now(timezone.utc) + timedelta(days=days, hours=1)).strftime("%Y-%m-%d %H:%M:%S UTC")


class FakeGitHubTest(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp(prefix="bot-token-"))
        self.addCleanup(shutil.rmtree, self.dir)
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        for name, text in (("curl", FAKE_CURL), ("gh", FAKE_GH)):
            (bin_dir / name).write_text(text)
            (bin_dir / name).chmod(0o755)
        self.path = f"{bin_dir}{os.pathsep}{os.environ['PATH']}"
        self.issues([])

    def issues(self, issues):
        (self.dir / "gh.json").write_text(json.dumps({"issues": issues}))

    def store(self):
        return json.loads((self.dir / "gh.json").read_text())["issues"]

    def run_check(self, answers, workflow="promote-staging.yml", daily=False, token=TOKEN,
                  assignees="jgoetzmann,MaxGoetzmann"):
        return self.run_command(f'bash "{SCRIPT}"', {
            "TOKEN": token, "GH_TOKEN": "run-token", "DAILY": "true" if daily else "false",
            "ASSIGNEES": assignees}, answers, workflow, token)

    def run_command(self, command, step_env, answers, workflow, token):
        """The check's command in a step's environment; (what it did, its `refused` output)."""
        (self.dir / "curl.json").write_text(json.dumps(answers))
        (self.dir / "calls.log").write_text("")
        output = self.dir / "output"
        output.write_text("")
        env = {
            "PATH": self.path, "HOME": str(self.dir), "FAKE_DIR": str(self.dir), "FAKE_TOKEN": token or TOKEN,
            "GITHUB_REPOSITORY": "acme/game", "GITHUB_JOB": "promote", "GITHUB_RUN_ID": "77",
            "GITHUB_WORKFLOW_REF": f"acme/game/.github/workflows/{workflow}@refs/heads/main",
            "GITHUB_SERVER_URL": "https://github.com", "GITHUB_API_URL": "https://api.github.com",
            "GITHUB_OUTPUT": str(output), "GITHUB_ACTION_PATH": str(ACTION), **step_env,
        }
        r = subprocess.run(["bash", "-c", command], env=env, capture_output=True, text=True)
        for secret in (TOKEN, token or TOKEN):
            self.assertNotIn(secret, r.stdout + r.stderr)
            self.assertNotIn(secret, json.dumps(self.store()))
        outputs = dict(line.split("=", 1) for line in output.read_text().split())
        return r, outputs.get("refused")

    def calls(self):
        return [line.split(" ", 1)[0] for line in (self.dir / "calls.log").read_text().splitlines()]


class BotTokenCheckTest(FakeGitHubTest):
    def test_an_accepted_token_passes_after_one_call_for_each_permission(self):
        r, refused = self.run_check({"user": {"code": 200, "headers": CLASSIC}})
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(refused, "false")
        self.assertEqual(self.calls(), ["user", "repo", "push"])
        self.assertEqual(self.store(), [])
        self.assertIn("it has no expiry date", r.stdout)
        log = (self.dir / "calls.log").read_text()
        # The push is checked as `git push` asks first, with the token as its password.
        self.assertIn("-u x-access-token:<token> https://github.com/acme/game.git/info/refs?service=git-receive-pack", log)
        self.assertIn("Authorization: Bearer <token>", log)

    def test_a_refused_token_opens_one_issue_for_both_owners_never_the_bot(self):
        r, refused = self.run_check({"user": {"code": 401, "body": '{"message":"Bad credentials"}'}})
        self.assertEqual(r.returncode, 1)
        self.assertEqual(refused, "true")
        self.assertEqual(self.calls(), ["user"])
        [issue] = self.store()
        self.assertEqual(issue["title"], TITLE)
        self.assertEqual(issue["labels"], ["human", "priority:high"])
        self.assertEqual(issue["assignees"], ["jgoetzmann", "MaxGoetzmann"])
        self.assertNotIn("jgoetzmann-bot", issue["assignees"])
        self.assertIn("`GET /user` answered 401", issue["body"])
        self.assertIn("`promote-staging.yml`'s job `promote` ([the run](https://github.com/acme/game/actions/runs/77))", issue["body"])
        self.assertIn("docs/repository-secrets.md#when-bot_github_token-is-refused", issue["body"])
        self.assertIn("::error::BOT_GITHUB_TOKEN was refused", r.stdout)
        self.assertNotIn("HUMAN_ALERT_ASSIGNEES is not set", r.stdout)

    def test_the_people_come_from_the_variable_and_with_none_the_issue_opens_and_the_run_warns(self):
        # #6078: spaces work as commas do, so the variable reads either way.
        self.run_check({"user": {"code": 401}}, assignees="ann bo")
        self.assertEqual(self.store()[0]["assignees"], ["ann", "bo"])
        self.issues([])
        r, refused = self.run_check({"user": {"code": 401}}, assignees="")
        self.assertEqual(refused, "true")
        [issue] = self.store()
        self.assertEqual(issue["assignees"], [])
        self.assertEqual(issue["labels"], ["human", "priority:high"])
        self.assertIn("::warning::HUMAN_ALERT_ASSIGNEES is not set", r.stdout)

    def test_a_second_workflow_comments_once_and_opens_nothing(self):
        self.run_check({"user": {"code": 401}})
        r, refused = self.run_check({"user": {"code": 401}}, workflow="patches-ship.yml")
        self.assertEqual((r.returncode, refused), (1, "true"))
        [issue] = self.store()
        self.assertEqual(len(issue["comments"]), 1)
        self.assertIn("`patches-ship.yml`", issue["comments"][0])
        # Each later run of either says nothing more: bot-commands runs every ten minutes.
        self.run_check({"user": {"code": 401}}, workflow="patches-ship.yml")
        self.run_check({"user": {"code": 401}})
        [issue] = self.store()
        self.assertEqual(len(issue["comments"]), 1)

    def test_a_closed_issue_or_another_title_is_not_the_one(self):
        self.issues([{"number": 5, "title": TITLE, "state": "closed", "body": "", "comments": []},
                     {"number": 6, "title": "CI: staging promotion failed", "body": "", "comments": []}])
        self.run_check({"user": {"code": 401}})
        closed, other, opened = self.store()
        self.assertEqual((closed["comments"], other["comments"]), ([], []))
        self.assertEqual(opened["title"], TITLE)

    def test_each_refused_permission_names_its_call(self):
        cases = {
            "lack `public_repo`": {"user": {"code": 200, "headers": {"x-oauth-scopes": "workflow"}}},
            "lack `workflow`": {"user": {"code": 200, "headers": {"x-oauth-scopes": "public_repo"}}},
            "`GET /repos/acme/game` answered 404": {"user": {"code": 200, "headers": CLASSIC},
                                                    "repo": {"code": 404, "body": '{"message":"Not Found"}'}},
            "info/refs?service=git-receive-pack`) answered 403": {"user": {"code": 200, "headers": CLASSIC},
                                                                  "push": {"code": 403, "body": "denied"}},
        }
        for said, answers in cases.items():
            with self.subTest(said):
                self.issues([])
                r, refused = self.run_check(answers)
                self.assertEqual((r.returncode, refused), (1, "true"))
                [issue] = self.store()
                self.assertIn(said, issue["body"])

    def test_the_full_repo_scope_will_do(self):
        r, refused = self.run_check({"user": {"code": 200, "headers": {"x-oauth-scopes": "repo, workflow, gist"}}})
        self.assertEqual((r.returncode, refused), (0, "false"))

    def test_a_rate_limit_or_githubs_own_failure_proves_nothing(self):
        cases = {
            "rate limit": {"code": 403, "headers": {"x-ratelimit-remaining": "0"}, "body": "{}"},
            "secondary": {"code": 403, "body": '{"message":"You have exceeded a secondary rate limit"}'},
            "429": {"code": 429},
            "5xx": {"code": 502},
            "network": {"fail": True},
        }
        for name, answer in cases.items():
            with self.subTest(name):
                r, refused = self.run_check({"user": answer})
                self.assertEqual((r.returncode, refused), (0, "false"), r.stderr)
                self.assertIn("::warning::", r.stdout)
                self.assertEqual(self.store(), [])

    def test_an_unset_secret_passes_except_daily(self):
        r, refused = self.run_check({}, token="")
        self.assertEqual((r.returncode, refused), (0, "false"))
        self.assertEqual(self.calls(), [])
        r, refused = self.run_check({}, token="", workflow="spec-fold.yml", daily=True)
        self.assertEqual((r.returncode, refused), (1, "true"))
        [issue] = self.store()
        self.assertIn("it is not set", issue["body"])

    def test_daily_a_near_expiry_opens_the_issue_without_failing(self):
        soon = {"user": {"code": 200, "headers": {**CLASSIC, "github-authentication-token-expiration": expiry_in(5)}}}
        r, refused = self.run_check(soon)
        self.assertEqual((r.returncode, refused), (0, "false"))
        self.assertIn("::warning::BOT_GITHUB_TOKEN expires on", r.stdout)
        self.assertEqual(self.store(), [])
        r, refused = self.run_check(soon, workflow="spec-fold.yml", daily=True)
        self.assertEqual((r.returncode, refused), (0, "false"))
        [issue] = self.store()
        self.assertEqual(issue["title"], TITLE)
        self.assertIn("is still accepted but expires on", issue["body"])
        self.assertIn("in 5 days", issue["body"])
        # Once a day for a fortnight: the issue says it once.
        self.run_check(soon, workflow="spec-fold.yml", daily=True)
        self.assertEqual(len(self.store()), 1)
        self.assertEqual(self.store()[0]["comments"], [])
        later = {"user": {"code": 200, "headers": {**CLASSIC, "github-authentication-token-expiration": expiry_in(30)}}}
        self.issues([])
        r, _ = self.run_check(later, workflow="spec-fold.yml", daily=True)
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.store(), [])
        self.assertIn("in 30 days", r.stdout)


class WrongSecretTest(FakeGitHubTest):
    """#8241 section 4: what a dispatch of each workflow does with the secret wrong, then put back."""

    WRONG = "ghp_a-wrong-secret-9876543210"
    GITHUB = {"accepts": TOKEN, "user": {"code": 200, "headers": CLASSIC}}

    def dispatch(self, workflow, secret):
        """Runs the workflow's own "BOT_GITHUB_TOKEN is accepted" step: its `with:` and the action's
        defaults make the inputs, action.yml's `env:` and `run:` the command, as a runner does."""
        text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
        [step] = re.findall(r"(?m)^      - name: BOT_GITHUB_TOKEN is accepted\n((?:        .*\n)+)", text)
        self.assertRegex(step, r"(?m)^        uses: \./(\.bot-token/)?\.github/actions/bot-token$")
        action = (ACTION / "action.yml").read_text(encoding="utf-8")
        known = {"secrets.BOT_GITHUB_TOKEN": secret, "vars.HUMAN_ALERT_ASSIGNEES": "ann,bo", "github.token": "run-token"}

        def read(value):
            # An expression this test does not know is a KeyError, never an empty string.
            return re.sub(r"\$\{\{ ([\w.]+) \}\}", lambda m: known[m[1]], value.strip().strip('"'))

        head = action[action.index("\ninputs:\n"):action.index("\noutputs:\n")]
        inputs = {name: read(value) for name, value in
                  re.findall(r'(?m)^  (\w+):\n(?:    .*\n)*?    default: (.*)$', head)}
        [given] = re.findall(r"(?m)^        with:\n((?:          .*\n)+)", step)
        inputs.update((name, read(value)) for name, value in re.findall(r"(?m)^          (\w+): (.*)$", given))
        known.update((f"inputs.{name}", value) for name, value in inputs.items())
        [env] = re.findall(r"(?m)^      env:\n((?:        .*\n)+)", action)
        [command] = re.findall(r"(?m)^      run: (.*)$", action)
        step_env = {name: read(value) for name, value in re.findall(r"(?m)^        (\w+): (.*)$", env)}
        return self.run_command(command, step_env, self.GITHUB, workflow, secret)

    def test_a_wrong_secret_opens_one_assigned_issue_a_second_workflow_comments_and_the_right_one_is_accepted(self):
        # 1. One workflow with the secret wrong: one issue, titled for its cause, assigned to people.
        r, refused = self.dispatch("promote-staging.yml", self.WRONG)
        self.assertEqual((r.returncode, refused), (1, "true"), r.stderr)
        [issue] = self.store()
        self.assertEqual(issue["title"], TITLE)
        self.assertEqual(issue["labels"], ["human", "priority:high"])
        self.assertEqual(issue["assignees"], ["ann", "bo"])
        self.assertIn("`GET /user` answered 401, so the token expired, was revoked or is wrong", issue["body"])
        self.assertIn("`promote-staging.yml`'s job", issue["body"])
        # 2. A second workflow, then the daily check: a comment each on that issue, and no new one.
        for count, workflow in enumerate(("patches-ship.yml", "spec-fold.yml"), 1):
            r, refused = self.dispatch(workflow, self.WRONG)
            self.assertEqual((r.returncode, refused), (1, "true"), r.stderr)
            [issue] = self.store()
            self.assertEqual(len(issue["comments"]), count)
            self.assertIn(f"`{workflow}`'s job", issue["comments"][-1])
        # 3. The secret put back: spec-fold.yml's daily check reads it accepted and says nothing more.
        before = self.store()
        r, refused = self.dispatch("spec-fold.yml", TOKEN)
        self.assertEqual((r.returncode, refused), (0, "false"), r.stderr)
        self.assertEqual(self.calls(), ["user", "repo", "push"])
        self.assertIn("BOT_GITHUB_TOKEN is accepted", r.stdout)
        self.assertNotIn("::warning::", r.stdout)
        self.assertEqual(self.store(), before)

    def test_only_the_daily_check_reports_a_secret_that_is_not_set(self):
        # The `daily` input reaches the script from spec-fold.yml alone.
        r, refused = self.dispatch("patches-ship.yml", "")
        self.assertEqual((r.returncode, refused, self.store()), (0, "false", []), r.stderr)
        r, refused = self.dispatch("spec-fold.yml", "")
        self.assertEqual((r.returncode, refused), (1, "true"), r.stderr)
        self.assertIn("it is not set", self.store()[0]["body"])


if __name__ == "__main__":
    unittest.main()
