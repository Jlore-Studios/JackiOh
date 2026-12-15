"""The pipeline's data branch (.github/ci/pipeline_data.py, #6009, #6020): the day's figures land on an
orphan branch as one row a day a site, or one ledger line each, whoever pushed first and however often
the same run repeats."""

from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "pipeline_data.py"

_spec = importlib.util.spec_from_file_location("ci_pipeline_data", SCRIPT)
data = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(data)

USAGE = "hosts/usage.json"


class RowsTests(unittest.TestCase):
    def test_a_days_row_is_merged_a_field_at_a_time_and_a_null_changes_nothing(self):
        text = data.merged_rows("", [{"day": "2026-12-09", "site": "production", "database_mb": 2857}])
        text = data.merged_rows(text, [
            {"day": "2026-12-09", "site": "production", "awake_hours": 19.7, "database_mb": None},
            {"day": "2026-12-09", "site": "account", "usage_dollars": 12.34},
            {"day": "2026-12-08", "site": "staging", "database_mb": 2544},
        ])
        self.assertEqual(json.loads(text), [
            {"day": "2026-12-08", "site": "staging", "database_mb": 2544},
            {"day": "2026-12-09", "site": "account", "usage_dollars": 12.34},
            {"day": "2026-12-09", "site": "production", "database_mb": 2857, "awake_hours": 19.7},
        ])
        # One row a line, so the branch's history reads as the days added.
        self.assertEqual(len(text.splitlines()), 5)
        self.assertEqual(data.merged_rows(text, json.loads(text)), text)

    def test_rows_older_than_the_kept_days_before_the_newest_are_dropped(self):
        text = data.merged_rows("", [{"day": "2025-01-01", "site": "staging", "database_mb": 1},
                                     {"day": "2025-11-04", "site": "staging", "database_mb": 2}])
        self.assertEqual(len(json.loads(text)), 2)
        text = data.merged_rows(text, [{"day": "2026-12-09", "site": "staging", "database_mb": 3}])
        self.assertEqual([row["day"] for row in json.loads(text)], ["2025-11-04", "2026-12-09"])
        self.assertEqual(data.ROWS_KEPT_DAYS, 400)

    def test_a_row_without_its_day_or_site_is_refused(self):
        for row in ({"site": "staging"}, {"day": "2026-12-09"}, {"day": 5, "site": "staging"}, "x"):
            with self.assertRaises(data.Bad):
                data.merged_rows("", [row])
        with self.assertRaises(ValueError):
            data.merged_rows("", [{"day": "yesterday", "site": "staging"}])
        with self.assertRaises(data.Bad):
            data.merged_rows("{}", [])


class LinesTests(unittest.TestCase):
    def test_a_line_is_appended_once(self):
        first = '{"kind":"part","day":"2026-12-09","part":1,"games_kept":2000}'
        second = '{"kind":"part","day":"2026-12-09","part":2,"games_kept":1950}'
        text = data.appended_lines("", [first, "", second])
        self.assertEqual(text, first + "\n" + second + "\n")
        self.assertEqual(data.appended_lines(text, [second, first]), text)
        self.assertEqual(data.appended_lines(first, [second]), first + "\n" + second + "\n")
        with self.assertRaises(ValueError):
            data.appended_lines("", ["not json"])
        with self.assertRaises(data.Bad):
            data.appended_lines("", ["[1]"])


class PutTests(unittest.TestCase):
    def test_a_value_is_written_the_same_way_each_time(self):
        first = data.put_value({"waiting": [{"number": 7, "days": 3}], "at": "2026-12-14T09:37:00Z"})
        again = data.put_value({"at": "2026-12-14T09:37:00Z", "waiting": [{"days": 3, "number": 7}]})
        self.assertEqual(first, again)
        self.assertTrue(first.endswith("\n"))
        self.assertEqual(json.loads(first)["waiting"], [{"days": 3, "number": 7}])


def step_script(workflow, name):
    """The `run: |` script of the step called `name` in `workflow`, as its runner gets it."""
    lines = (REPO_ROOT / ".github" / "workflows" / workflow).read_text(encoding="utf-8").split("\n")
    start = lines.index(f"      - name: {name}")
    end = next((i for i in range(start + 1, len(lines))
                if lines[i].startswith("      - ") or (lines[i].strip() and not lines[i].startswith("       "))), len(lines))
    step = lines[start:end]
    body = step[step.index("        run: |") + 1:]
    return "\n".join(line[10:] for line in body) + "\n"


class BranchTests(unittest.TestCase):
    """Against a bare repository standing in for GitHub."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="pipeline-data-test-")
        self.remote = str(Path(self.dir.name) / "remote.git")
        subprocess.run(["git", "init", "-q", "--bare", self.remote], check=True)
        self.env = mock.patch.dict(os.environ, {"PIPELINE_DATA_REMOTE": self.remote})
        self.env.start()

    def tearDown(self):
        self.env.stop()
        self.dir.cleanup()

    def run_script(self, *args, stdin=""):
        return subprocess.run([sys.executable, str(SCRIPT), *args], input=stdin, capture_output=True, text=True)

    def log(self):
        return subprocess.run(["git", "-C", self.remote, "log", "--format=%an|%s", data.BRANCH],
                              capture_output=True, text=True, check=True).stdout.splitlines()

    def test_the_first_write_creates_the_branch_and_a_repeat_adds_no_commit(self):
        self.assertEqual(self.run_script("read", USAGE).stdout, "")
        rows = json.dumps([{"day": "2026-12-09", "site": "staging", "database_mb": 2544}])
        result = self.run_script("rows", USAGE, stdin=rows)
        self.assertEqual((result.returncode, result.stderr.strip()), (0, f"{USAGE}: written"))
        result = self.run_script("rows", USAGE, stdin=rows)
        self.assertEqual((result.returncode, result.stderr.strip()), (0, f"{USAGE}: nothing new"))
        self.assertEqual(self.log(), [f"github-actions[bot]|{USAGE}: 1 row(s)"])
        self.assertEqual(json.loads(self.run_script("read", USAGE).stdout),
                         [{"day": "2026-12-09", "site": "staging", "database_mb": 2544}])
        # The branch holds the data alone: an orphan, with no file of the code's.
        files = subprocess.run(["git", "-C", self.remote, "ls-tree", "-r", "--name-only", data.BRANCH],
                               capture_output=True, text=True, check=True).stdout.split()
        self.assertEqual(files, [USAGE])

    def test_two_files_and_two_writers_share_the_branch(self):
        self.run_script("rows", USAGE, stdin='[{"day":"2026-12-09","site":"account","usage_dollars":3.5}]')
        line = '{"kind":"filing","day":"2026-12-08","version":"0.7.3d","database":"staging","games":9000}'
        result = self.run_script("lines", "gather/2026-12.jsonl", stdin=line + "\n")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.run_script("rows", USAGE, stdin='[{"day":"2026-12-09","site":"production","database_mb":2857}]')
        self.assertEqual(len(self.log()), 3)
        self.assertEqual(self.run_script("read", "gather/2026-12.jsonl").stdout, line + "\n")
        self.assertEqual([row["site"] for row in json.loads(self.run_script("read", USAGE).stdout)],
                         ["account", "production"])

    def test_a_write_another_job_beat_is_fetched_again_and_redone(self):
        self.run_script("rows", USAGE, stdin='[{"day":"2026-12-09","site":"staging","database_mb":1}]')
        real = data.git
        raced = []

        def racing(cwd, *args, **kwargs):
            # Before this writer's first push, another job lands a row of its own.
            if args[0] == "push" and not raced:
                raced.append(True)
                self.run_script("rows", USAGE, stdin='[{"day":"2026-12-09","site":"production","database_mb":2}]')
            return real(cwd, *args, **kwargs)

        with mock.patch.object(data, "git", racing):
            changed = data.write(USAGE, lambda text: data.merged_rows(
                text, [{"day": "2026-12-09", "site": "account", "usage_dollars": 3}]), "the third row")
        self.assertTrue(changed)
        self.assertEqual([row["site"] for row in json.loads(data.read(USAGE))], ["account", "production", "staging"])

    def test_put_replaces_the_file_whole_and_an_unchanged_value_adds_no_commit(self):
        result = self.run_script("put", "waiting.json", stdin='{"at":"1","waiting":[{"number":1}]}')
        self.assertEqual((result.returncode, result.stderr.strip()), (0, "waiting.json: written"))
        result = self.run_script("put", "waiting.json", stdin='{"waiting":[{"number":1}],"at":"1"}')
        self.assertEqual((result.returncode, result.stderr.strip()), (0, "waiting.json: nothing new"))
        self.run_script("put", "waiting.json", stdin='{"at":"2","waiting":[]}')
        self.assertEqual(json.loads(self.run_script("read", "waiting.json").stdout), {"at": "2", "waiting": []})
        self.assertEqual(self.log(), ["github-actions[bot]|waiting.json: replaced"] * 2)
        for bad in ("", "not json"):
            self.assertEqual(self.run_script("put", "waiting.json", stdin=bad).returncode, 1)
        self.assertEqual(len(self.log()), 2)

    def run_step(self, workflow, name, env):
        script = step_script(workflow, name)
        summary = Path(self.dir.name) / "summary"
        return subprocess.run(["bash", "-e", "-c", script], cwd=REPO_ROOT, capture_output=True, text=True,
                              env={**os.environ, "GITHUB_STEP_SUMMARY": str(summary), **env})

    def test_spec_folds_daily_run_puts_the_waiting_list_on_the_branch(self):
        # #6078: the list scripts/waiting.py planned, without what the job does next, and when.
        temp = Path(self.dir.name) / "runner"
        (temp / "waiting").mkdir(parents=True)
        listed = [{"number": 13, "title": "alert 13", "url": "https://x.test/13", "days": 6, "assignees": ["cy"]}]
        (temp / "waiting" / "waiting.json").write_text(json.dumps(
            {"waiting": listed, "assign": [{"number": 13, "login": "cy"}], "comments": [{"number": 13, "body": "b"}]}))
        result = self.run_step("spec-fold.yml", "write the list of what waits to the data branch",
                               {"RUNNER_TEMP": str(temp), "WRITE_SECONDS": "60"})
        self.assertEqual(result.returncode, 0, result.stderr)
        kept = json.loads(self.run_script("read", "waiting.json").stdout)
        self.assertEqual(sorted(kept), ["at", "waiting"])
        self.assertEqual(kept["waiting"], listed)
        self.assertRegex(kept["at"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")
        workflow = (REPO_ROOT / ".github" / "workflows" / "spec-fold.yml").read_text(encoding="utf-8")
        self.assertIn("        if: ${{ !cancelled() && steps.waiting.outcome == 'success' }}\n        continue-on-error: true\n", workflow)
        self.assertIn("      - name: the issues that wait on a person, oldest first\n        id: waiting\n", workflow)

    def test_supers_run_line_job_appends_the_line_to_its_month(self):
        # #6077 step 4: `report`'s line, a line a run, in the month of its date.
        line = '{"date":"2026-12-14","run":88,"commit":"4443938","halves":"both","gating":"passed","findings":2,"oldest_days":3}'
        # `report` hands its file on as the job's output, and nothing when it wrote none.
        out, kept = Path(self.dir.name) / "output", Path(self.dir.name) / "super-run-line.json"
        for written, expected in ((None, ""), (line + "\n", f"line={line}\n")):
            out.write_text("")
            if written is not None:
                kept.write_text(written)
            result = self.run_step("super.yml", "hand the run's line on", {"RUN_LINE": str(kept), "GITHUB_OUTPUT": str(out)})
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(out.read_text(), expected)
        step = "append the line"
        for _ in range(2):
            result = self.run_step("super.yml", step, {"LINE": line, "WRITE_SECONDS": "60"})
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.run_script("read", "super/2026-12.jsonl").stdout, line + "\n")
        self.assertEqual(len(self.log()), 1)
        # A line with no date is refused, and nothing is written.
        result = self.run_step("super.yml", step, {"LINE": '{"run":89}', "WRITE_SECONDS": "60"})
        self.assertEqual(result.returncode, 1)
        self.assertIn("has no date", result.stdout)
        self.assertEqual(len(self.log()), 1)

    def test_a_path_outside_the_branch_and_bad_input_fail_without_a_commit(self):
        self.assertEqual(self.run_script("rows", "../x.json", stdin="[]").returncode, 1)
        self.assertEqual(self.run_script("rows", USAGE, stdin='[{"site":"staging"}]').returncode, 1)
        self.assertEqual(self.run_script("lines", "gather/x.jsonl", stdin="nope\n").returncode, 1)
        self.assertEqual(self.run_script("nonsense", USAGE).returncode, 2)
        self.assertNotEqual(subprocess.run(["git", "-C", self.remote, "rev-parse", "--verify", "-q", data.BRANCH],
                                           capture_output=True).returncode, 0)

    def test_the_hygiene_sweep_keeps_the_branch(self):
        # A data branch a quiet month left stale must never be offered for deletion.
        spec = importlib.util.spec_from_file_location("hygiene_branches", REPO_ROOT / ".github" / "hygiene" / "branches.py")
        hygiene = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(hygiene)
        self.assertIn(data.BRANCH, hygiene.KEEP)

    def test_without_a_token_it_says_what_it_needs(self):
        with mock.patch.dict(os.environ, {"PIPELINE_DATA_REMOTE": "", "GH_TOKEN": "", "GITHUB_REPOSITORY": ""}):
            result = self.run_script("read", USAGE)
        self.assertEqual(result.returncode, 1)
        self.assertIn("GITHUB_REPOSITORY and GH_TOKEN", result.stderr)

    def test_the_token_travels_in_gits_environment_not_its_arguments(self):
        with mock.patch.dict(os.environ, {"PIPELINE_DATA_REMOTE": "", "GH_TOKEN": "t0ken", "GITHUB_REPOSITORY": "acme/game"}):
            url, env = data.remote()
        self.assertEqual(url, "https://github.com/acme/game.git")
        self.assertNotIn("t0ken", url)
        self.assertEqual(env["GIT_CONFIG_KEY_0"], "http.https://github.com/.extraheader")
        self.assertTrue(env["GIT_CONFIG_VALUE_0"].startswith("AUTHORIZATION: basic "))


if __name__ == "__main__":
    unittest.main()
