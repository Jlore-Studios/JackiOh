"""The daily super run's limits (.github/ci/super_limits.py, #6079, R6079000): its shard counts and
its jobs' time limits come from scripts/super-limits.toml, which the night bot may change, inside
bounds only a person changes, and super.yml states none of them itself."""

from __future__ import annotations

import importlib.util
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "super_limits.py"

_spec = importlib.util.spec_from_file_location("ci_super_limits", SCRIPT)
limits = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(limits)

SUPER = (REPO_ROOT / ".github" / "workflows" / "super.yml").read_text(encoding="utf-8")
#: Each job of super.yml, by its id: the text from its line to the next job's.
JOBS = dict(zip(*[iter(re.split(r"(?m)^  ([a-z0-9-]+):\n", SUPER[SUPER.index("\njobs:\n"):])[1:])] * 2))


class Repo:
    """A copy of the limits file, to change one line at a time."""

    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="super-limits-"))
        (self.dir / limits.LIMITS).parent.mkdir(parents=True)
        shutil.copy(REPO_ROOT / limits.LIMITS, self.dir / limits.LIMITS)

    def edit(self, old, new):
        file = self.dir / limits.LIMITS
        text = file.read_text(encoding="utf-8")
        assert re.search(old, text, re.M), f"{old!r} is not in {limits.LIMITS}"
        file.write_text(re.sub(old, new, text, count=1, flags=re.M), encoding="utf-8")

    def outputs(self):
        return limits.outputs(self.dir)

    def close(self):
        shutil.rmtree(self.dir)


class LimitsTests(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        self.repo.close()

    def refused(self, old, new):
        self.repo.edit(old, new)
        with self.assertRaises(limits.Bad) as raised:
            self.repo.outputs()
        return str(raised.exception)

    def test_the_committed_file_is_inside_its_bounds_and_names_every_limit(self):
        out = limits.outputs()
        self.assertEqual(set(out), {*limits.SHARDS.values(), "minutes", "daily_tests_minutes"})
        for output in limits.SHARDS.values():
            self.assertEqual(out[output], list(range(1, len(out[output]) + 1)))
            self.assertTrue(1 <= len(out[output]) <= limits.MAX_SHARDS, output)
        self.assertEqual(tuple(out["minutes"]), limits.MINUTES)
        self.assertEqual(tuple(out["daily_tests_minutes"]), limits.DAILY_TESTS)
        for minutes in (*out["minutes"].values(), *out["daily_tests_minutes"].values()):
            self.assertTrue(1 <= minutes <= limits.MAX_MINUTES)

    def test_the_bounds_are_githubs_job_limit_and_a_named_count(self):
        # A hosted runner's job ends at six hours whatever `timeout-minutes` says.
        self.assertEqual(limits.MAX_MINUTES, 360)
        self.assertEqual(limits.MAX_SHARDS, 12)

    def test_a_count_and_a_time_limit_the_bot_raises_reach_the_run(self):
        self.repo.edit(r"^fuzz = \d+$", "fuzz = 7")
        self.repo.edit(r"^component = \d+$", "component = 12")
        self.repo.edit(r"^coverage = \d+$", "coverage = 360")
        self.repo.edit(r"^pool-probe-tools = \d+$", "pool-probe-tools = 120")
        out = self.repo.outputs()
        self.assertEqual(out["fuzz_shards"], [1, 2, 3, 4, 5, 6, 7])
        self.assertEqual(len(out["component_shards"]), 12)
        self.assertEqual(out["minutes"]["coverage"], 360)
        self.assertEqual(out["daily_tests_minutes"]["pool-probe-tools"], 120)

    def test_a_number_past_its_bounds_asks_a_person(self):
        for old, new, where in (
            (r"^e2e = 8$", "e2e = 13", "[shards] e2e = 13"),
            (r"^e2e = 8$", "e2e = 0", "[shards] e2e = 0"),
            (r"^coverage = \d+$", "coverage = 361", "[minutes] coverage = 361"),
            (r"^gate = \d+$", "gate = 0", "[minutes] gate = 0"),
            (r"^tools = \d+$", "tools = 400", "[daily-tests-minutes] tools = 400"),
            (r"^wasm = \d+$", 'wasm = "30"', "[minutes] wasm = '30'"),
            (r"^wasm = \d+$", "wasm = 30.5", "[minutes] wasm = 30.5"),
            (r"^wasm = \d+$", "wasm = true", "[minutes] wasm = True"),
        ):
            with self.subTest(new=new):
                message = self.refused(old, new)
                self.assertIn(where, message)
                self.assertIn("ask a person", message)
                self.tearDown()
                self.setUp()

    def test_a_name_no_job_reads_or_a_limit_left_out_fails(self):
        self.assertIn("[minutes] names nothing super.yml reads: golden",
                      self.refused(r"^gate = (\d+)$", r"gate = \1\ngolden = 5"))
        self.tearDown()
        self.setUp()
        self.assertIn("[minutes] has no notebooks", self.refused(r"^notebooks = \d+\n", ""))
        self.tearDown()
        self.setUp()
        self.assertIn("[shards] has no component", self.refused(r"^component = \d+\n", ""))
        self.tearDown()
        self.setUp()
        self.assertIn("no job reads the table seeds", self.refused(r"\Z", "\n[seeds]\nfuzz = 100\n"))
        self.tearDown()
        self.setUp()
        self.assertIn("no table [daily-tests-minutes]", self.refused(r"(?s)^\[daily-tests-minutes\].*\Z", ""))

    def test_the_command_prints_one_output_a_line(self):
        result = subprocess.run([sys.executable, str(SCRIPT)], capture_output=True, text=True, check=True)
        lines = dict(line.split("=", 1) for line in result.stdout.splitlines())
        self.assertEqual({name: json.loads(value) for name, value in lines.items()}, limits.outputs())
        self.assertEqual(subprocess.run([sys.executable, str(SCRIPT), "x"], capture_output=True).returncode, 2)


class WorkflowTests(unittest.TestCase):
    """super.yml reads every limit from `limits` and states none itself."""

    def test_every_job_but_three_reads_its_time_limit_from_the_file(self):
        self.assertEqual(set(JOBS), {*limits.MINUTES, "daily-tests", *limits.OWN_MINUTES})
        for job in limits.MINUTES:
            self.assertIn(f"    timeout-minutes: ${{{{ fromJSON(needs.limits.outputs.minutes)['{job}'] }}}}\n",
                          JOBS[job], job)
        self.assertIn("    timeout-minutes: ${{ fromJSON(needs.limits.outputs.daily_tests_minutes)[matrix.key] }}\n",
                      JOBS["daily-tests"])
        self.assertEqual(tuple(re.findall(r"(?m)^            key: (\S+)$", JOBS["daily-tests"])), limits.DAILY_TESTS)
        # A time limit written out is one of the three's, each a short script that runs no test.
        for job, text in JOBS.items():
            stated = re.findall(r"(?m)^ *timeout-minutes: (\d+)$", text)
            self.assertEqual(stated, ["5"] if job in limits.OWN_MINUTES else [], job)
            self.assertEqual(len(re.findall(r"timeout-minutes:", text)), 1, job)
        self.assertNotIn("timeout:", JOBS["daily-tests"])

    def test_every_sharded_job_reads_its_count_from_the_file(self):
        for job, output in limits.SHARDS.items():
            self.assertIn(f"        shard: ${{{{ fromJSON(needs.limits.outputs.{output}) }}}}\n", JOBS[job], job)
        # No matrix here lists its shards, and nothing divides by a count written out.
        self.assertIsNone(re.search(r"(?m)^ *shard: *\[", SUPER))
        self.assertEqual(len(re.findall(r"(?m)^        shard: ", SUPER)), len(limits.SHARDS))
        self.assertNotIn("FUZZ_SEEDS", SUPER)
        self.assertIsNone(re.search(r"\[1, 2", SUPER))

    def test_every_job_that_reads_a_limit_needs_the_job_that_holds_it(self):
        for job, text in JOBS.items():
            needs = re.search(r"(?m)^    needs: (.+)$", text)
            names = re.findall(r"[a-z0-9-]+", needs.group(1)) if needs else []
            if "needs.limits.outputs" in text:
                self.assertIn("limits", names, job)
        # A failed `limits` skips every job, so the report must see its result and not a run of skips.
        self.assertIn("limits", re.search(r"(?m)^    needs: \[(.+)\]$", JOBS["report"]).group(1).split(", "))
        self.assertNotIn("    needs:", JOBS["limits"])
        self.assertNotIn("environment:", JOBS["limits"])
        for output in (*limits.SHARDS.values(), "minutes", "daily_tests_minutes"):
            self.assertIn(f"      {output}: ${{{{ steps.limits.outputs.{output} }}}}\n", JOBS["limits"])
        self.assertIn('python3 .github/ci/super_limits.py | tee -a "$GITHUB_OUTPUT"', JOBS["limits"])

    def test_the_fuzz_asks_the_binary_under_test_for_its_seeds(self):
        fuzz = JOBS["fuzz"]
        self.assertIn('target/release/jackioh fuzz --daily "$SHARD" --minutes "$MINUTES" | tee -a "$GITHUB_OUTPUT"', fuzz)
        self.assertIn("          SHARD: ${{ matrix.shard }}/${{ strategy.job-total }}\n", fuzz)
        self.assertIn("          MINUTES: ${{ fromJSON(needs.limits.outputs.minutes)['fuzz'] }}\n", fuzz)
        for output in ("from", "seeds", "duos_from", "duos_seeds", "jlards_from", "jlards_seeds", "bg_from",
                       "bg_seeds"):
            self.assertIn(f"${{{{ steps.plan.outputs.{output} }}}}", fuzz)
        # The Duos, the Jlards and the Battlegrounds waves each play after an earlier wave failed (#10624, #10731).
        for wave, command in (("duos", "fuzz --duos"), ("jlards", "fuzz --jlards"),
                              ("battlegrounds", "battlegrounds fuzz")):
            step = next(step for step in fuzz.split("\n      - ") if f"jackioh {command} " in step)
            self.assertIn("if: ${{ !cancelled() && steps.plan.outcome == 'success' }}", step)
            self.assertIn(f'| tee -a "$RUNNER_TEMP/failures/fuzz-{wave}.log"', step)
        self.assertIsNone(re.search(r"--seeds \"?\d", fuzz))

    def test_ci_runs_this_suite_when_the_file_changes(self):
        ci = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertIn("                scripts/super-limits.toml) bot=true ;;\n", ci)


if __name__ == "__main__":
    unittest.main()
