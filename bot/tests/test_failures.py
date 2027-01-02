"""A failed CI job's failing tests (scripts/failures.py, .github/actions/failures, #6010): what each
test runner prints on a failure becomes a test name, its error and the command that replays it, at
most 4 KB a job, and every test job of ci.yml and super.yml uploads it under its own name, which
super.yml's `report` and the harness (bot/go/internal/cifail) match to the job."""

from __future__ import annotations

import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / "scripts" / "failures.py"
WORKFLOWS = [REPO_ROOT / ".github" / "workflows" / "ci.yml", REPO_ROOT / ".github" / "workflows" / "super.yml"]
E2E_SHARD = REPO_ROOT / ".github" / "actions" / "e2e-shard" / "action.yml"

_spec = importlib.util.spec_from_file_location("failures", SCRIPT)
failures = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(failures)

#: `jackioh fuzz`'s report of a failed plain wave and a failed handicapped one (fuzz.rs `report`).
FUZZ = """\
M4 fuzz gate: 3 of 5000 seeds failed (2 distinct failure signature(s), 410s).
Pool: 1279 deck-legal cards, 12 excluded.

--- signature 1/2 — 2 seed(s) ---
  invariant: I7 a unit's health is above its max
  example: seed 1207 (turn 9, 311 actions)
  start: plain
  "start": "plain",
  "endings": false,
  message: I7: unit u42 has health 9 > max 8
  seeds: 1207, 3311
--- signature 2/2 — 1 seed(s) ---
  replay: the hash differs
  example: seed 4100 (turn 3, 50 actions)
  message: replay hash mismatch at step 50
  seeds: 4100
fuzz-handicap: 1 of 5000 seeds failed (1 distinct failure signature(s), 400s).

--- signature 1/1 — 1 seed(s) ---
  invariant: I11 a token in the graveyard
  example: seed 2222 (veteran p1, turn 4, 90 actions)
  message: I11: token t9 in p1's graveyard
  seeds: 2222
"""

#: `jackioh fuzz --duos`'s failure lines (duos_fuzz.rs `failure_report`).
DUOS = """\
Duos wave: 500 seeds from 1, 499 passed
seed 77: the pool went negative at step 12
  setup: plain
  options: {}
"""

#: `jackioh fuzz --jlards`'s report (fuzz.rs `report`), in super.yml's fuzz-jlards.log (#10624).
JLARDS = """\
fuzz-jlards: 1 of 500 seeds failed (1 distinct failure signature(s), 60s).

--- signature 1/1 — 1 seed(s) ---
  invariant: IN a pile below zero
  example: seed 3007 (turn 12, 140 actions)
  message: I7: a pile holds -1 cards
  reproduce: cargo jackioh fuzz --jlards --from 3007 --seeds 1
  seeds: 3007
"""

#: `jackioh battlegrounds fuzz`'s report (battlegrounds/fuzz.rs), in super.yml's fuzz-battlegrounds.log (#10731).
BATTLEGROUNDS = """\
fuzz-507: step 41: the pool is not whole: R9249001
  reproduce: cargo jackioh battlegrounds fuzz --seed fuzz --from 507 --seeds 1
fuzz-512: panic after 9 steps, the last None: index out of bounds
  reproduce: cargo jackioh battlegrounds fuzz --seed fuzz --from 512 --seeds 1
battlegrounds fuzz: 500 lobbies, 300000 steps applied, 20000 refused, 2 faults
"""

#: The changed Jlards rotation's quick-AI games (fuzz.rs `play_jlards_ai_seeds`): a fault, a
#: fallback, a panic and a stall, each with its own `jlards-sim` reproduce line (#10986).
JLARDS_AI = """\
jlards AI game of seed 101 faulted: pile holds -1 cards
  reproduce: cargo jackioh jlards-sim --seed jackioh-fuzz --from 101 --games 1 --join -
jlards AI game of seed 102 fell back 2 time(s)
  reproduce: cargo jackioh jlards-sim --seed jackioh-fuzz --from 102 --games 1 --join -
jlards AI game of seed 103 panicked: planted
  reproduce: cargo jackioh jlards-sim --seed jackioh-fuzz --from 103 --games 1 --join -
jlards AI game of seed 104 stalled
  reproduce: cargo jackioh jlards-sim --seed jackioh-fuzz --from 104 --games 1 --join -
"""

#: Every other changed rotation after a 1v1 wave (#10986's control: the quick-AI pattern fires on
#: none of these lines, so they parse exactly as before it).
CHANGED_OTHER = """\
seed 77: the pool went negative at step 12
  reproduce: cargo jackioh fuzz --duos --from 77 --seeds 1
fused pair c001 + c002 (seed 42): the pair refused to deal
  reproduce: cargo jackioh fused-pairs --pair c001+c002
carried v0.2 c003: the era refused to deal
  reproduce: cargo jackioh carried --catalog v0.2 --card c003
changed-bg-7: step 3: the pool is not whole: R9249001
  reproduce: cargo jackioh battlegrounds fuzz --seed changed-bg --from 7 --seeds 1
changed battlegrounds passed over: bg-no-such-piece (unknown to Battlegrounds content)
fuzz-9: step 5: the pool is not whole: R9249001
  reproduce: cargo jackioh battlegrounds fuzz --seed fuzz --from 9 --seeds 1
"""

#: cargo test's output with one failed unit test, one failed integration test and the summaries.
CARGO = """\
\x1b[1m\x1b[92m     Running\x1b[0m unittests src/lib.rs (target/debug/deps/jackioh_engine-0123abcd)

running 2 tests
test tests::adds ... FAILED
test tests::fine ... ok

failures:

---- tests::adds stdout ----

thread 'tests::adds' (829) panicked at crates/engine/src/lib.rs:4:17:
assertion `left == right` failed: math is off
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::adds

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/rules.rs (target/debug/deps/rules-4567ef)

running 1 test
test r58_trap_fires ... FAILED

failures:

---- r58_trap_fires stdout ----

thread 'r58_trap_fires' (832) panicked at crates/engine/tests/rules.rs:2:18:
boom 5
stack backtrace:
   0: __rustc::rust_begin_unwind


failures:
    r58_trap_fires

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
"""

#: A compile error, which fails the job before any test runs.
CARGO_BUILD = """\
   Compiling jackioh-engine v0.1.0
error[E0425]: cannot find value `x` in this scope
 --> crates/engine/src/lib.rs:3:5
  |
3 |     x
  |     ^ not found in this scope

error: could not compile `jackioh-engine` (lib) due to 1 previous error
"""

#: Cypress's run of one spec with a failing test (mocha's spec reporter, then the run's table).
CYPRESS = """\
  Running:  07-trap-chain.cy.ts                                                            (3 of 10)


  trap chains
    \u2713 opens the chain (1200ms)
    1) resolves in reverse order


  1 passing (12s)
  1 failing

  1) trap chains
       on the opponent's turn
         resolves in reverse order:
     AssertionError: Timed out retrying after 4000ms: expected '<div>' to have text '3', but the text was '2'
      at Context.eval (webpack://jackioh-e2e/./cypress/e2e/07-trap-chain.cy.ts:41:12)



  (Results)

  \u250c\u2500\u2500\u2500\u2500\u2510
"""

#: vitest's "Failed Tests" section, coloured (the project a bare word) and plain (`|edge|`).
VITEST = """\
\x1b[31m\u23af\u23af\u23af\u23af\u23af\u23af\x1b[39m\x1b[1m\x1b[41m Failed Tests 2 \x1b[49m\x1b[22m\x1b[31m\u23af\u23af\u23af\u23af\x1b[39m

\x1b[41m\x1b[1m FAIL \x1b[22m\x1b[49m \x1b[30m\x1b[46m web \x1b[49m\x1b[39m src/game/board.test.ts\x1b[2m > \x1b[22mthe board\x1b[2m > \x1b[22mR58 lays out ten units
AssertionError: expected 9 to be 10 // Object.is equality

- Expected
+ Received

- 10
+ 9

 \u276f src/game/board.test.ts:12:20
 \u276f ../../node_modules/.pnpm/vitest/dist/runner.js:1:1

\x1b[31m\x1b[2m\u23af\u23af\u23af\u23af\u23af\u23af[1/2]\u23af\x1b[22m\x1b[39m

 FAIL  |edge| src/alerts.test.ts > alerts > fires once
Error: boom
 \u276f src/alerts.test.ts:3:9

\u23af\u23af\u23af\u23af\u23af\u23af[2/2]\u23af
"""


def write(logs: dict[str, str], *args: str) -> tuple[dict | None, str]:
    """failures.json for these logs (name: text), and what the script printed to $GITHUB_OUTPUT."""
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp) / "failures"
        folder.mkdir()
        for name, text in logs.items():
            (folder / name).write_text(text)
        out, gh = Path(tmp) / "failures.json", Path(tmp) / "output"
        subprocess.run([sys.executable, str(SCRIPT), "--job", "the job (1/2)", *args, "--out", str(out),
                        str(folder)], check=True, capture_output=True, env={"GITHUB_OUTPUT": str(gh)})
        doc = json.loads(out.read_text()) if out.exists() else None
        return doc, gh.read_text()


class Parse(unittest.TestCase):
    def test_fuzz_names_each_signatures_seeds_wave_and_finding(self):
        doc, _ = write({"fuzz-plain.log": FUZZ, "fuzz-duos.log": DUOS})
        text = doc["text"]
        self.assertEqual(doc["count"], 4)
        self.assertIn("plain wave, seed(s) 1207, 3311\n  invariant: I7 a unit's health is above its max\n"
                      "  I7: unit u42 has health 9 > max 8\n"
                      "  replay: cargo jackioh fuzz --from 1207 --seeds 1\n", text)
        self.assertIn("replay: cargo jackioh fuzz --from 4100 --seeds 1\n", text)
        self.assertIn("handicap wave, seed(s) 2222\n  invariant: I11 a token in the graveyard\n", text)
        self.assertIn("replay: cargo jackioh fuzz --from 2222 --seeds 1 --handicap", text)
        self.assertIn("duos wave, seed 77\n  the pool went negative at step 12\n"
                      "  replay: cargo jackioh fuzz --duos --from 77 --seeds 1", text)

    def test_a_daily_jlards_seed_is_named_with_its_replay(self):
        """#10624: the fourth wave's failures reach the run's issue as the others' do."""
        doc, _ = write({"fuzz-plain.log": FUZZ, "fuzz-jlards.log": JLARDS})
        self.assertEqual(doc["count"], 4)
        self.assertIn("jlards wave, seed(s) 3007\n", doc["text"])
        self.assertIn("replay: cargo jackioh fuzz --from 3007 --seeds 1 --jlards", doc["text"])
        self.assertEqual(failures.fuzz(JLARDS.splitlines(), False)[0]["keys"],
                         ["fuzz jlards seed 3007 (I7)"])

    def test_a_daily_battlegrounds_lobby_is_named_with_its_replay(self):
        """#10731: the fifth wave's, apart from the changed cards' rotation, whose lobbies force ids."""
        doc, _ = write({"fuzz-plain.log": FUZZ, "fuzz-battlegrounds.log": BATTLEGROUNDS})
        self.assertEqual(doc["count"], 5)
        self.assertIn("battlegrounds wave, seed 507\n  step 41: the pool is not whole: R9249001\n"
                      "  replay: cargo jackioh battlegrounds fuzz --seed fuzz --from 507 --seeds 1", doc["text"])
        self.assertEqual([found["keys"] for found in failures.fuzz(BATTLEGROUNDS.splitlines(), False)],
                         [["fuzz battlegrounds seed 507"], ["fuzz battlegrounds seed 512"]])

    def test_changed_jlards_ai_lines_file_each_seed_with_replay_and_key(self):
        """#10986: the changed Jlards rotation's quick-AI faults file like every other rotation's."""
        doc, _ = write({"fuzz-plain.log": JLARDS_AI})
        self.assertEqual(doc["count"], 4)
        for seed, fault in (("101", "faulted: pile holds -1 cards"), ("102", "fell back 2 time(s)"),
                            ("103", "panicked: planted"), ("104", "stalled")):
            self.assertIn(f"jlards AI, seed {seed}\n  {fault}\n"
                          "  replay: cargo jackioh jlards-sim --seed jackioh-fuzz --from "
                          f"{seed} --games 1 --join -", doc["text"])
        self.assertEqual([found["keys"] for found in failures.fuzz(JLARDS_AI.splitlines(), False)],
                         [[f"fuzz jlards ai seed {seed}"] for seed in ("101", "102", "103", "104")])

    def test_logs_without_jlards_ai_lines_parse_unchanged(self):
        """#10986's control: 1v1, Duos, fused-pair, carried-era and Battlegrounds lines parse byte-
        identically to before the quick-AI pattern (checked against the prior parser)."""
        doc, _ = write({"fuzz-plain.log": FUZZ + CHANGED_OTHER})
        self.assertEqual(doc["count"], 8)
        self.assertEqual(doc["text"], "\n\n".join([
            "plain wave, seed(s) 1207, 3311\n"
            "  invariant: I7 a unit's health is above its max\n"
            "  I7: unit u42 has health 9 > max 8\n"
            "  replay: cargo jackioh fuzz --from 1207 --seeds 1",
            "plain wave, seed(s) 4100\n"
            "  replay: the hash differs\n"
            "  replay hash mismatch at step 50\n"
            "  replay: cargo jackioh fuzz --from 4100 --seeds 1",
            "handicap wave, seed(s) 2222\n"
            "  invariant: I11 a token in the graveyard\n"
            "  I11: token t9 in p1's graveyard\n"
            "  replay: cargo jackioh fuzz --from 2222 --seeds 1 --handicap",
            "duos wave, seed 77\n"
            "  the pool went negative at step 12\n"
            "  replay: cargo jackioh fuzz --duos --from 77 --seeds 1",
            "fused pair c001 + c002\n"
            "  the pair refused to deal\n"
            "  replay: cargo jackioh fused-pairs --pair c001+c002",
            "carried era v0.2 c003\n"
            "  the era refused to deal\n"
            "  replay: cargo jackioh carried --catalog v0.2 --card c003",
            "battlegrounds rotation, lobby 7\n"
            "  step 3: the pool is not whole: R9249001\n"
            "  changed battlegrounds passed over: bg-no-such-piece (unknown to Battlegrounds content)\n"
            "  replay: cargo jackioh battlegrounds fuzz --seed changed-bg --from 7 --seeds 1",
            "battlegrounds wave, seed 9\n"
            "  step 5: the pool is not whole: R9249001\n"
            "  replay: cargo jackioh battlegrounds fuzz --seed fuzz --from 9 --seeds 1",
        ]))
        self.assertEqual([found["keys"] for found in failures.fuzz((FUZZ + CHANGED_OTHER).splitlines(), False)],
                         [["fuzz plain seed 1207 (I7)", "fuzz plain seed 3311 (I7)"],
                          ["fuzz plain seed 4100 (replay: the hash differs)"],
                          ["fuzz handicap seed 2222 (I11)"],
                          ["fuzz duos seed 77"],
                          ["fuzz fused pair c001+c002"],
                          ["fuzz carried v0.2 c003"],
                          ["fuzz battlegrounds lobby 7"],
                          ["fuzz battlegrounds seed 9"]])

    def test_cargo_names_each_failed_test_its_panic_and_its_binary(self):
        doc, _ = write({"cargo-test.log": CARGO}, "--ignored")
        text = doc["text"]
        self.assertEqual(doc["count"], 2)
        self.assertIn("tests::adds\n  thread 'tests::adds' (829) panicked at crates/engine/src/lib.rs:4:17:\n"
                      "  assertion `left == right` failed: math is off\n    left: 2\n   right: 3\n"
                      "  replay: cargo test -p jackioh-engine --lib " + failures.CARGO_FEATURES +
                      " -- --exact tests::adds --ignored", text)
        self.assertIn("replay: cargo test --workspace --test rules " + failures.CARGO_FEATURES +
                      " -- --exact r58_trap_fires --ignored", text)
        self.assertNotIn("RUST_BACKTRACE", text)
        self.assertNotIn("rust_begin_unwind", text)

    def test_cargo_reads_the_binaries_a_rust_test_job_starts_itself(self):
        """ci.yml's `rust (test …)` jobs run the built binaries (.github/ci/rust_tests.py, #6040), which
        names each as `Running <kind> <target> (<binary>)`, not as cargo does."""
        log = (CARGO.replace("unittests src/lib.rs (target", "lib jackioh_engine (target")
               .replace("Running tests/rules.rs (target/debug/deps/rules-4567ef)",
                        "Running test rules (target/debug/deps/rules-4567ef): shard 1 of 2, 1 of its 9 tests"))
        self.assertNotEqual(log, CARGO)
        doc, _ = write({"cargo-test.log": log})
        self.assertEqual(doc["count"], 2)
        self.assertIn("replay: cargo test -p jackioh-engine --lib " + failures.CARGO_FEATURES +
                      " -- --exact tests::adds", doc["text"])
        self.assertIn("replay: cargo test --workspace --test rules " + failures.CARGO_FEATURES +
                      " -- --exact r58_trap_fires", doc["text"])

    def test_cargo_with_no_test_failed_gives_the_compile_error(self):
        doc, _ = write({"cargo-test.log": CARGO_BUILD})
        self.assertIn("the build\n  error[E0425]: cannot find value", doc["text"])
        self.assertIn("replay: cargo test --workspace --no-run", doc["text"])

    def test_cypress_names_the_spec_the_test_and_its_error(self):
        doc, _ = write({"cypress-e2e.log": CYPRESS})
        text = doc["text"]
        self.assertEqual(doc["count"], 1)
        self.assertIn("07-trap-chain.cy.ts: trap chains > on the opponent's turn > resolves in reverse order\n"
                      "  AssertionError: Timed out retrying after 4000ms", text)
        self.assertNotIn("Context.eval", text)
        self.assertIn("replay: pnpm --dir e2e exec cypress run --browser chrome --spec "
                      "'cypress/**/07-trap-chain.cy.ts'", text)
        doc, _ = write({"cypress-component.log": CYPRESS}, "--component")
        self.assertIn("cypress run --component --browser chrome", doc["text"])

    def test_vitest_names_the_file_the_test_and_its_error(self):
        doc, _ = write({"vitest-unit.log": VITEST})
        text = doc["text"]
        self.assertEqual(doc["count"], 2)
        self.assertIn("src/game/board.test.ts > the board > R58 lays out ten units\n"
                      "  AssertionError: expected 9 to be 10", text)
        self.assertIn("replay: pnpm exec vitest run --project web src/game/board.test.ts -t "
                      "'R58 lays out ten units'", text)
        self.assertIn("replay: pnpm exec vitest run --project edge src/alerts.test.ts -t 'fires once'", text)
        self.assertNotIn("node_modules", text)


class File(unittest.TestCase):
    def test_no_failure_found_writes_nothing(self):
        doc, out = write({"cargo-test.log": "test result: ok. 3 passed\n"})
        self.assertIsNone(doc)
        self.assertIn("slug=the-job-1-2\n", out)
        self.assertIn("found=0\n", out)

    def test_the_file_holds_at_most_4_kb_and_counts_what_it_leaves_out(self):
        many = "".join(f"test t{i} ... FAILED\n" for i in range(400))
        doc, out = write({"cargo-test.log": many})
        self.assertIn("found=400\n", out)
        self.assertEqual(doc["count"], 400)
        self.assertLessEqual(len(json.dumps(doc, ensure_ascii=False).encode()), failures.FILE_BYTES)
        self.assertRegex(doc["text"], r"… and \d+ more failure\(s\): the job's log has them$")
        long = "---- big stdout ----\nthread 'big' panicked at a.rs:1:1:\n" + "x" * 9000 + "\n"
        doc, _ = write({"cargo-test.log": "test big ... FAILED\n" + long})
        self.assertLessEqual(len(json.dumps(doc, ensure_ascii=False).encode()), failures.FILE_BYTES)

    def test_nothing_in_a_block_can_close_its_fence(self):
        doc, _ = write({"cargo-test.log": "test a ... FAILED\n---- a stdout ----\nthread 'a' panicked at x:\n"
                                          "```\n~~~~ end\n"})
        self.assertNotIn("```", doc["text"])
        self.assertNotIn("~~~", doc["text"])


class OutOfTime(unittest.TestCase):
    """A job at its time limit ends cancelled, not failed (#6010): super run 47939306997's
    `e2e component (2/3)` skipped every `failure()` step at 40 minutes and wrote nothing."""

    def test_a_job_out_of_time_says_where_it_was_and_keeps_what_it_found(self):
        running = "".join(f"test sweep_{i} has been running for over 60 seconds\n" for i in range(30))
        doc, out = write({"cargo-test.log": "test early ... FAILED\n" + running}, "--status", "cancelled")
        self.assertIn("found=2\n", out)
        self.assertEqual(doc["count"], 1)  # the failing tests: the note of where it stopped is not one
        first, rest = doc["text"].split("\n\n", 1)
        self.assertTrue(first.startswith("the job ran out of time (or was stopped) in the step that writes "
                                         "cargo-test.log, whose last lines were:\n"), first)
        self.assertIn("  test sweep_29 has been running for over 60 seconds", first)
        self.assertNotIn("sweep_17 ", first)  # the last DETAIL_LINES lines, not the whole log
        self.assertEqual(len(first.split("\n")), 1 + failures.DETAIL_LINES)
        self.assertNotIn("replay:", first)
        self.assertIn("early\n", rest)

    def test_the_log_written_last_is_the_step_it_was_in(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for age, name in enumerate(["fuzz-duos.log", "fuzz-handicap.log", "fuzz-plain.log"]):
                (folder / name).write_text(f"{name} seeds\n")
                os.utime(folder / name, (1_000_000 - age, 1_000_000 - age))
            self.assertIn("the step that writes fuzz-duos.log", failures.ran_out(folder)["test"])

    def test_a_job_out_of_time_before_any_test_wrote_still_says_so(self):
        doc, out = write({}, "--status", "cancelled")
        self.assertIn("found=1\n", out)
        self.assertEqual(doc["count"], 0)
        self.assertIn("before a test step wrote any output", doc["text"])

    def test_a_failed_job_gets_no_such_note(self):
        doc, _ = write({"cargo-test.log": "test early ... FAILED\n"}, "--status", "failure")
        self.assertNotIn("ran out of time", doc["text"])


def tail(log: str, *args: str) -> dict | None:
    """failures.json from a job's log with `--tail`, as super.yml's `report` writes it."""
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / "job.log").write_text(log)
        out = Path(tmp) / "failures.json"
        subprocess.run([sys.executable, str(SCRIPT), "--job", "db (sql invariants)", "--tail", str(Path(tmp) / "job.log"),
                        *args, "--out", str(out)], check=True, capture_output=True, env={})
        return json.loads(out.read_text()) if out.exists() else None


class Tail(unittest.TestCase):
    """A red job that left no failures.json gets its failed step's last lines (#6010): #6611's two db
    jobs failed pulling postgres:16, before any test, and the issue had nothing under their rows."""

    PULL = (
        "2026-12-11T20:06:40.0000000Z ##[group]Run actions/checkout@v4\n"
        "2026-12-11T20:06:41.0000000Z ##[endgroup]\n"
        "2026-12-11T20:06:50.1000000Z ##[group]Run sh scripts/pull-image.sh postgres:16\n"
        "2026-12-11T20:06:50.2000000Z \x1b[36;1msh scripts/pull-image.sh postgres:16\x1b[0m\n"
        "2026-12-11T20:06:50.3000000Z ##[endgroup]\n"
        "2026-12-11T20:06:54.1000000Z Error response from daemon: failed to fetch oauth token: 500 Internal Server Error\n"
        "2026-12-11T20:06:54.2000000Z ##[error]Process completed with exit code 1.\n"
        "2026-12-11T20:06:54.3000000Z Post job cleanup.\n"
        "2026-12-11T20:06:54.4000000Z ##[error]a cleanup step's own error\n"
    )

    def test_it_shows_the_failed_steps_last_lines_up_to_its_first_error(self):
        doc = tail(self.PULL, "--step", "pre-pull postgres")
        self.assertEqual(doc["job"], "db (sql invariants)")
        self.assertEqual(doc["count"], 0)  # it names no failing test
        self.assertEqual(doc["text"], "\n".join([
            'no failing test was found in this job\'s output; the step "pre-pull postgres" ended with these lines of its log:',
            "  Run actions/checkout@v4",
            "  Run sh scripts/pull-image.sh postgres:16",
            "  sh scripts/pull-image.sh postgres:16",
            "  Error response from daemon: failed to fetch oauth token: 500 Internal Server Error",
            "  error: Process completed with exit code 1.",
        ]))

    def test_with_no_error_marked_it_shows_the_logs_end_and_names_no_step_it_was_not_given(self):
        doc = tail("".join(f"line {i}\n" for i in range(200)))
        self.assertTrue(doc["text"].startswith("no failing test was found in this job's output; its failed step ended"))
        self.assertTrue(doc["text"].endswith("  line 199"))
        self.assertNotIn("line 139\n", doc["text"])  # the last TAIL_LINES lines
        self.assertEqual(len(doc["text"].split("\n")), 1 + failures.TAIL_LINES)

    def test_it_fits_the_file_whatever_the_log_holds(self):
        for line in ('"' * 120, "é" * 120, "`" * 120, "x" * 9000):
            doc = tail((line + "\n") * 300 + "##[error]done\n")
            text = json.dumps(doc, ensure_ascii=False)
            self.assertLessEqual(len(text.encode()), failures.FILE_BYTES, line[:3])
            self.assertTrue(doc["text"].endswith("error: done"), line[:3])
            self.assertNotIn("```", doc["text"])

    def test_an_empty_log_writes_nothing(self):
        self.assertIsNone(tail(""))

    def test_the_report_reads_a_tail_for_each_red_job_with_no_block(self):
        report = (REPO_ROOT / ".github" / "workflows" / "super.yml").read_text()
        self.assertIn('scripts/failures.py --job "$name" --tail', report)
        self.assertIn('gh api "repos/$REPO/actions/jobs/$id/logs"', report)
        self.assertIn("log_tails \"$1\"", report)
        self.assertEqual(failures.ERROR_MARK, "##[error]")
        go = (REPO_ROOT / "bot" / "go" / "internal" / "cifail" / "cifail.go").read_text()
        self.assertIn(f"TailLines = {failures.TAIL_LINES}", go)
        self.assertIn(f'const errorMark = "{failures.ERROR_MARK}"', go)


def jobs(path: Path) -> list[tuple[str, list[str]]]:
    """Each job of a workflow: its `name:` and its lines."""
    found: list[tuple[str, list[str]]] = []
    for line in path.read_text().split("\n"):
        if re.match(r"^  [a-z0-9-]+:$", line):
            found.append(("", []))
        elif found:
            name = re.match(r"^    name: (.*)$", line)
            if name and not found[-1][0]:
                found[-1] = (name.group(1).strip(), found[-1][1])
            found[-1][1].append(line)
    return found


class Wiring(unittest.TestCase):
    def test_every_test_job_uploads_its_failures_under_its_own_name(self):
        """A job whose name the report and the harness cannot match gives nobody its failures."""
        wired = 0
        for workflow in WORKFLOWS:
            for name, lines in jobs(workflow):
                text = "\n".join(lines)
                uses = [k for k, line in enumerate(lines)
                        if line.strip().endswith(("uses: ./.github/actions/failures",
                                                  "uses: ./.github/actions/e2e-shard"))]
                for k in uses:
                    given = next((m.group(1) for line in lines[k:k + 8]
                                  if (m := re.match(r"^\s+job: (.*)$", line))), None)
                    self.assertEqual(given, name, f"{workflow.name}: the job `{name}`")
                    if lines[k].strip().endswith("actions/failures"):
                        self.assertIn("failure() || cancelled()", lines[k - 1],
                                      f"{workflow.name}: `{name}` writes nothing when it runs out of time")
                    wired += 1
                if "$RUNNER_TEMP/failures/" in text:
                    self.assertTrue(any(lines[k].strip().endswith("uses: ./.github/actions/failures")
                                        for k in uses), f"{workflow.name}: `{name}` keeps a log nobody reads")
                    self.assertIn("set -o pipefail", text, f"{workflow.name}: `{name}`'s tee hides a failure")
        # ci.yml fourteen (the daily fuzz, the changed daily tests and a new spec's shard and
        # component runs since #6014, the pool probe's cards leg since #6114, the promotion and
        # left-out web tests one job since #6325, the built client's tests in its build since #3499),
        # super.yml six (the gate's tee since #6010).
        self.assertEqual(wired, 20)
        action = E2E_SHARD.read_text()
        self.assertIn("    - if: failure() || cancelled()\n      uses: ./.github/actions/failures", action)
        self.assertIn("job: ${{ inputs.job }}", action)

    def test_the_action_runs_for_a_job_out_of_time_and_says_so_to_the_script(self):
        action = (REPO_ROOT / ".github" / "actions" / "failures" / "action.yml").read_text()
        steps = action.split("  steps:\n")[1]
        self.assertEqual(steps.count("if: ${{ always() && "), 2)
        self.assertNotIn("!cancelled()", steps)
        self.assertIn("STATUS: ${{ job.status }}", steps)
        self.assertIn('--status "$STATUS"', steps)
        self.assertEqual(failures.CANCELLED, "cancelled")

    def test_super_ymls_header_says_the_fuzz_waves_sizes(self):
        """#6010: the header said seeds 1-12,500 while FUZZ_SEEDS was 20000. Since #6079 the size is
        the pool's (`fuzz --daily`), so the header states no seed count to go stale."""
        text = (REPO_ROOT / ".github" / "workflows" / "super.yml").read_text()
        header = text.split("\nname: super\n")[0]
        self.assertIn("`fuzz --daily`", header)
        self.assertNotRegex(header, r"seeds 1-[0-9]")
        self.assertNotIn("FUZZ_SEEDS:", text)

    def test_the_report_reads_the_artifacts_the_action_uploads(self):
        report = (REPO_ROOT / ".github" / "workflows" / "super.yml").read_text()
        action = (REPO_ROOT / ".github" / "actions" / "failures" / "action.yml").read_text()
        self.assertIn("name: failures-${{ steps.write.outputs.slug }}", action)
        self.assertIn("pattern: failures-*", report)
        self.assertIn('"$(tested "$failed")"', report)
        self.assertIn('"$(tested "$findings")"', report)
        go = (REPO_ROOT / "bot" / "go" / "internal" / "cifail" / "cifail.go").read_text()
        self.assertIn('Prefix = "failures-"', go)
        self.assertIn(f"const FileBytes = {failures.FILE_BYTES}", go)


if __name__ == "__main__":
    unittest.main()
