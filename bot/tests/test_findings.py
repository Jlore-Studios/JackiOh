"""The super run's standing findings (scripts/findings.py, #6077): each report-only failure has a
key that lasts from run to run, the report-only issue holds one table of them with each one's
first-seen date, a finding leaves after three clean runs, and only what is new is handed over.
scripts/failures.py writes the keys (`findings.json`, beside each job's failures.json)."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / "scripts" / "findings.py"
FAILURES = REPO_ROOT / "scripts" / "failures.py"
SUPER = REPO_ROOT / ".github" / "workflows" / "super.yml"
RUNS = "https://github.com/acme/game/actions/runs"


def load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


findings = load(SCRIPT, "findings")
failures = load(FAILURES, "failures_for_findings")

SEED_A = "fuzz plain seed 1207 (I7)"
SEED_B = "fuzz plain seed 3311 (I7)"
FUZZ = "fuzz (1/4)"
#: Every report-only job of a run, all passing.
GREEN = {FUZZ: "success", "fuzz (2/4)": "success", "notebooks": "success"}


class World:
    """A findings issue across runs: `run` is one run's `update`, as super.yml's report calls it."""

    def __init__(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.body = ""
        self.n = 0

    def run(self, seen: dict[str, list[str] | None], jobs: dict[str, str] | None = None, cut: tuple[str, ...] = ()) -> dict:
        """A run in which each job of `seen` ended badly with those keys (None: it left no list)."""
        self.n += 1
        folder = self.root / f"run-{self.n}"
        how = dict(GREEN if jobs is None else jobs)
        for k, (job, keys) in enumerate(seen.items()):
            if jobs is None or job not in how:
                how[job] = "failure"
            if keys is not None:
                at = folder / f"failures-{k}"
                at.mkdir(parents=True)
                (at / "findings.json").write_text(json.dumps({"job": job, "keys": keys, "more": 1 if job in cut else 0}))
        (self.root / "body.md").write_text(self.body)
        (self.root / "jobs.tsv").write_text("".join(f"{c}\t{name}\n" for name, c in how.items()))
        (self.root / "failed.txt").write_text("".join(f"{job}\n" for job in seen))
        out = self.root / "result.json"
        subprocess.run([sys.executable, str(SCRIPT), "update", "--body", str(self.root / "body.md"),
                        "--failures", str(folder), "--jobs", str(self.root / "jobs.tsv"),
                        "--failed", str(self.root / "failed.txt"), "--run-id", str(100 + self.n),
                        "--date", f"2026-12-{self.n:02d}", "--runs-url", RUNS, "--out", str(out)],
                       check=True, capture_output=True)
        result = json.loads(out.read_text())
        self.body = "The issue's own words.\n\n" + result["section"] + "\n\nMore of them."
        return result

    def handed(self) -> None:
        (self.root / "body.md").write_text(self.body)
        self.body = subprocess.run([sys.executable, str(SCRIPT), "handed", "--body", str(self.root / "body.md")],
                                   check=True, capture_output=True, text=True).stdout.rstrip("\n")

    def state(self) -> dict[str, dict]:
        return {f["key"]: f for f in findings.read_state(self.body)}


class Table(unittest.TestCase):
    def setUp(self) -> None:
        self.w = World()
        self.addCleanup(self.w.tmp.cleanup)

    def test_two_runs_with_the_same_failing_seed_give_one_finding_first_seen_in_the_first(self):
        first = self.w.run({FUZZ: [SEED_A]})
        self.assertEqual((first["standing"], first["new"], first["unhanded"]), (1, [SEED_A], [SEED_A]))
        self.w.handed()
        second = self.w.run({FUZZ: [SEED_A]})
        self.assertEqual((second["standing"], second["new"], second["unhanded"]), (1, [], []))
        self.assertEqual(self.w.state()[SEED_A], {"key": SEED_A, "job": FUZZ, "first": ["2026-12-01", 101],
                                                  "last": ["2026-12-02", 102], "runs": 2, "missed": 0, "handed": True})
        self.assertEqual(second["oldest_days"], 1)
        row = f"| `{SEED_A}` | {FUZZ} | 2026-12-01, [run 101]({RUNS}/101) | 2026-12-02, [run 102]({RUNS}/102) | 2 |  |"
        self.assertIn(row, self.w.body)
        self.assertIn("**1 standing finding(s)**, the oldest first seen 2026-12-01, 1 day(s) before 2026-12-02.", self.w.body)

    def test_a_third_run_with_a_new_seed_marks_one_new_and_hands_only_that_one_over(self):
        self.w.run({FUZZ: [SEED_A]})
        self.w.handed()
        self.w.run({FUZZ: [SEED_A]})
        third = self.w.run({FUZZ: [SEED_A, SEED_B]})
        self.assertEqual((third["standing"], third["new"], third["unhanded"]), (2, [SEED_B], [SEED_B]))
        self.assertRegex(self.w.body, rf"\| `{findings.re.escape(SEED_B)}` \|[^\n]*\| 1 \| new \|")
        self.assertRegex(self.w.body, rf"\| `{findings.re.escape(SEED_A)}` \|[^\n]*\| 3 \|  \|")
        self.w.handed()
        self.assertEqual(self.w.run({FUZZ: [SEED_A, SEED_B]})["unhanded"], [])

    def test_three_clean_runs_clear_a_finding_and_two_do_not(self):
        self.w.run({FUZZ: [SEED_A]})
        for missed in (1, 2):
            after = self.w.run({})
            self.assertEqual((after["standing"], after["cleared"]), (1, []))
            self.assertEqual(self.w.state()[SEED_A]["missed"], missed)
            self.assertIn(f"| not seen in {missed} run(s) |", self.w.body)
        after = self.w.run({})
        self.assertEqual((after["standing"], after["cleared"], after["oldest_days"]), (0, [SEED_A], None))
        self.assertIn("No finding stands.", self.w.body)

    def test_seen_again_starts_the_count_of_clean_runs_over(self):
        self.w.run({FUZZ: [SEED_A]})
        self.w.run({})
        self.w.run({})
        self.w.run({FUZZ: [SEED_A]})
        self.assertEqual(self.w.state()[SEED_A]["missed"], 0)
        self.w.run({})
        self.assertEqual(self.w.run({})["standing"], 1)
        self.assertEqual(self.w.state()[SEED_A]["first"], ["2026-12-01", 101])

    def test_a_run_whose_job_did_not_run_its_tests_says_nothing_about_its_findings(self):
        self.w.run({FUZZ: [SEED_A]})
        for how in ("skipped", "cancelled"):
            self.w.run({}, {**GREEN, FUZZ: how})
        # It failed and left no list (the build broke), or a cut one: the seed may still be there.
        self.w.run({FUZZ: None})
        self.w.run({FUZZ: [SEED_B]}, cut=(FUZZ,))
        # The run's jobs could not be read at all.
        self.w.run({}, {})
        self.assertEqual(self.w.state()[SEED_A]["missed"], 0)
        # It failed on another seed alone, with its whole list: this one was not among them.
        self.w.run({FUZZ: [SEED_B]})
        self.assertEqual(self.w.state()[SEED_A]["missed"], 1)

    def test_a_finding_whose_job_the_run_no_longer_has_leaves_like_any_other(self):
        self.w.run({FUZZ: [SEED_A]})
        for _ in range(findings.CLEAR_AFTER_RUNS - 1):
            self.w.run({}, {"fuzz (1/8)": "success"})
        self.assertEqual(self.w.run({}, {"fuzz (1/8)": "success"})["cleared"], [SEED_A])

    def test_a_job_that_failed_with_no_list_is_its_own_finding(self):
        first = self.w.run({"notebooks": None, FUZZ: [SEED_A]})
        self.assertEqual(sorted(first["new"]), sorted(["job notebooks", SEED_A]))
        self.assertEqual(self.w.run({"notebooks": None})["new"], [])
        self.assertEqual(self.w.state()["job notebooks"]["runs"], 2)

    def test_a_seed_found_by_another_shard_is_the_same_finding(self):
        self.w.run({FUZZ: [SEED_A]})
        self.assertEqual(self.w.run({"fuzz (2/4)": [SEED_A]})["new"], [])
        self.assertEqual(self.w.state()[SEED_A]["job"], "fuzz (2/4)")

    def test_a_successor_issue_carries_the_ages_on_and_a_body_with_no_state_starts_afresh(self):
        self.w.run({FUZZ: [SEED_A]})
        self.w.handed()
        carried = self.w.body  # the closed issue's body, read for its successor
        self.w.body = carried
        again = self.w.run({FUZZ: [SEED_A]})
        self.assertEqual((again["new"], again["unhanded"]), ([], []))
        self.w.body = "A body a person rewrote."
        self.assertEqual(self.w.run({FUZZ: [SEED_A]})["new"], [SEED_A])

    def test_the_table_keeps_a_hundred_the_oldest_first_and_counts_the_rest(self):
        self.w.run({FUZZ: [SEED_A]})
        many = [f"test t{i:03d} (-p x --lib)" for i in range(findings.FINDINGS_KEPT + 20)]
        after = self.w.run({FUZZ: [SEED_A, *many]})
        self.assertEqual((after["standing"], after["untracked"]), (findings.FINDINGS_KEPT, 21))
        self.assertIn(SEED_A, self.w.state())
        self.assertIn("… and 21 more this run, not tracked", self.w.body)
        self.assertLess(len(self.w.body), 60000)  # an issue's body holds 65,536 characters

    def test_nothing_in_a_key_can_close_the_state_or_break_the_table(self):
        odd = failures.key("a `b` | c --> d\nsecond line")
        self.assertEqual(odd, "a 'b' / c --> d second line")
        self.w.run({FUZZ: [odd]})
        self.assertEqual(list(self.w.state()), [odd])
        self.assertEqual(self.w.body.count("-->"), 3 + 1)  # the three markers and the key in the table
        self.assertTrue(self.w.body.endswith("\n\nMore of them."))

    def test_handing_over_leaves_the_rest_of_the_body_as_it_is(self):
        self.w.run({FUZZ: [SEED_A]})
        before = self.w.body
        self.w.handed()
        self.assertEqual(findings.STATE.sub("", self.w.body), findings.STATE.sub("", before))
        self.assertTrue(self.w.state()[SEED_A]["handed"])


class Line(unittest.TestCase):
    def test_a_run_gives_one_line_for_the_data_branch(self):
        w = World()
        self.addCleanup(w.tmp.cleanup)
        w.run({FUZZ: [SEED_A]})
        w.run({FUZZ: [SEED_A]})
        said = subprocess.run([sys.executable, str(SCRIPT), "line", "--date", "2026-12-09", "--run-id", "88",
                               "--commit", "abc", "--halves", "both", "--gating", "passed",
                               "--result", str(w.root / "result.json")], check=True, capture_output=True, text=True).stdout
        self.assertEqual(json.loads(said), {"date": "2026-12-09", "run": 88, "commit": "abc", "halves": "both",
                                            "gating": "passed", "findings": 1, "oldest_days": 1})
        gating = subprocess.run([sys.executable, str(SCRIPT), "line", "--date", "2026-12-09", "--run-id", "89",
                                 "--commit", "abc", "--halves", "gating", "--gating", "failed"],
                                check=True, capture_output=True, text=True).stdout
        self.assertEqual(json.loads(gating)["findings"], None)
        self.assertEqual(json.loads(gating)["gating"], "failed")


class Keys(unittest.TestCase):
    """What scripts/failures.py names each finding (#6077, step 1)."""

    def keys(self, logs: dict[str, str], *args: str) -> dict:
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "failures"
            folder.mkdir()
            for name, text in logs.items():
                (folder / name).write_text(text)
            subprocess.run([sys.executable, str(FAILURES), "--job", "the job", *args, "--out",
                            str(Path(tmp) / "failures.json"), str(folder)], check=True, capture_output=True)
            return json.loads((Path(tmp) / failures.KEYS_FILE).read_text())

    def test_a_fuzz_finding_is_its_wave_its_seed_and_its_invariant(self):
        report = ("M4 fuzz gate: 2 of 5000 seeds failed (1 distinct failure signature(s), 410s).\n\n"
                  "--- signature 1/1 — 2 seed(s) ---\n  invariant: I7 a unit's health is above its max\n"
                  "  message: I7: unit u42 has health 9 > max 8\n  seeds: 1207, 3311\n")
        handicap = report.replace("M4 fuzz gate", "fuzz-handicap").replace("1207, 3311", "2222")
        doc = self.keys({"fuzz-plain.log": report, "fuzz-handicap.log": handicap,
                         "fuzz-duos.log": "seed 77: the pool went negative at step 12\n"})
        self.assertEqual(doc, {"job": "the job", "more": 0, "keys": [
            "fuzz duos seed 77", "fuzz handicap seed 2222 (I7)", SEED_A, SEED_B]})

    def test_a_daily_test_is_its_full_name_and_its_binary(self):
        log = ("     Running tests/rules.rs (target/debug/deps/rules-0a1b2c3d)\n"
               "test sweeps::r58_ten_units ... FAILED\n")
        self.assertEqual(self.keys({"cargo-test.log": log}, "--ignored")["keys"],
                         ["test sweeps::r58_ten_units (--workspace --test rules)"])

    def test_the_pool_probe_is_each_test_that_leans_on_a_roll_and_the_rotation(self):
        name = "every_cards_test_passes_with_every_random_pool_rotated"
        log = ("     Running tests/pool_probe.rs (target/debug/deps/pool_probe-0a1b2c3d)\n"
               f"test {name} ... FAILED\n\nfailures:\n\n---- {name} stdout ----\n"
               f"thread '{name}' panicked at crates/tools/tests/pool_probe.rs:92:5:\n"
               "the pool probe (every random pool rotated one place, #3117) failed 2 of the cards' tests: each "
               "leans on where a roll lands, so the pull request that next adds a card to its pool would fail it (R380):\n"
               "  scripts::a::tests::pins_a_roll\n  scripts::c::tests::pins_an_order\n"
               "Convert each as crates/engine/src/testkit/pool_probe.rs's header says. One runs alone with "
               "`cargo test -p jackioh-cards --features jackioh-engine/pool-probe <name>`.\n\nfailures:\n"
               f"    {name}\n")
        self.assertEqual(self.keys({"cargo-test.log": log}, "--ignored")["keys"], [
            "pool probe, one place: jackioh-cards scripts::a::tests::pins_a_roll",
            "pool probe, one place: jackioh-cards scripts::c::tests::pins_an_order"])

    def test_a_gate_is_its_name_and_the_figure_it_missed(self):
        log = ("[gate hard-vs-medium] 610 wins and 3 turn-cap draws of 1000; 600 wins needed\n"
               "[gate medium-vs-easy] 571 wins and 0 turn-cap draws of 1000; 600 wins needed\n")
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "failures"
            folder.mkdir()
            (folder / "gate-merge.log").write_text(log)
            out = Path(tmp) / "failures.json"
            subprocess.run([sys.executable, str(FAILURES), "--job", "ai gates (full)", "--out", str(out), str(folder)],
                           check=True, capture_output=True)
            self.assertEqual(json.loads((Path(tmp) / failures.KEYS_FILE).read_text())["keys"],
                             ["gate medium-vs-easy (needs 600 wins)"])
            text = json.loads(out.read_text())["text"]
            self.assertIn("gate medium-vs-easy: 571 wins of 1000, 600 needed", text)
            self.assertNotIn("hard-vs-medium", text)

    def test_the_keys_file_is_capped_and_counts_what_it_leaves_out(self):
        many = "".join(f"test some::long::module::path::test_number_{i:04d} ... FAILED\n" for i in range(400))
        doc = self.keys({"cargo-test.log": many})
        self.assertLessEqual(len(json.dumps(doc, ensure_ascii=False).encode()), failures.KEYS_BYTES)
        self.assertEqual(len(doc["keys"]) + doc["more"], 400)
        self.assertGreater(doc["more"], 0)

    def test_a_job_out_of_time_or_a_broken_build_has_no_key_of_its_own(self):
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(FAILURES), "--job", "the job", "--status", "cancelled", "--out",
                            str(Path(tmp) / "failures.json"), str(Path(tmp) / "none")], check=True, capture_output=True)
            self.assertEqual(json.loads((Path(tmp) / failures.KEYS_FILE).read_text())["keys"], [])


class Wiring(unittest.TestCase):
    def test_the_two_scripts_agree_on_the_keys_file_and_the_action_uploads_it(self):
        self.assertEqual(findings.KEYS_FILE, failures.KEYS_FILE)
        action = (REPO_ROOT / ".github" / "actions" / "failures" / "action.yml").read_text()
        self.assertIn("          ${{ runner.temp }}/failures.json\n          ${{ runner.temp }}/" + failures.KEYS_FILE + "\n", action)

    def test_the_report_keeps_the_table_and_hands_over_only_what_is_new(self):
        report = SUPER.read_text().split("\n  report:\n")[1]
        self.assertIn("python3 scripts/findings.py update", report)
        self.assertIn("python3 scripts/findings.py handed", report)
        self.assertIn("python3 scripts/findings.py line", report)
        # The gate's wins reach failures.py, so a missed gate has a key.
        gate = SUPER.read_text().split("\n  gate:\n")[1].split("\n  daily-tests:\n")[0]
        self.assertIn('| tee -a "$RUNNER_TEMP/failures/gate-merge.log"', gate)
        self.assertIn("job: ai gates (full)", gate)

    def test_the_header_records_that_no_finding_holds_a_promotion_until_the_owners_say(self):
        header = SUPER.read_text().split("\nname: super\n")[0]
        self.assertIn("#6077", header)
        self.assertIn("never", header)


if __name__ == "__main__":
    unittest.main()
