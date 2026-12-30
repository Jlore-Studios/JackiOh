"""ci.yml's sharded jobs (.github/ci/matrix.py, #3072): the `rust-test` matrix it expands from
.github/ci/rust-test.toml and scripts/ci-shards.toml, the web unit and e2e smoke counts, and the
names one shard of a group runs. What the night bot may change (a count, a new `rules_<n>`) must never
drop a test, and what it may not (a group's flags) stays under .github/."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "matrix.py"

_spec = importlib.util.spec_from_file_location("ci_matrix", SCRIPT)
matrix = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(matrix)

RUNNER = REPO_ROOT / ".github" / "ci" / "rust_tests.py"
_spec = importlib.util.spec_from_file_location("ci_rust_tests", RUNNER)
rust_tests = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rust_tests)

#: ci.yml's `rust (build tests <build>)` jobs since #6040, in order: each compiles its groups' test
#: binaries once, and its groups are the ones with its `--config` flags.
BUILDS = ["engine rules, cards lib", "engine", "cards, ai", "server", "tools"]

#: ci.yml's `rust (test <job>)` jobs since #6040, in order: the 26 jobs before it, each compiling its
#: group again, ran these groups' parts; `server api` runs in two shards and `tools, wasm` in three
#: (scripts/ci-shards.toml, #6284, #7612), and assault_sim's tests in two jobs of their own (#7788, #8044).
JOBS = [
    "engine rules, cards lib", "cards, ai", "server",
    "server api 1/2", "server api 2/2", "ai slow", "tools", "tools assault 1/2",
    "tools assault 2/2",
    "tools, wasm 1/3", "tools, wasm 2/3", "tools, wasm 3/3",
]

#: The parts the build that compiles them runs itself (rust-test.toml's `run = true`, #8349), in no job
#: of JOBS.
IN_BUILD = ["engine"]

#: The `rust_<scope>` lines of scripts/ci-scope.sh, one per scope of .github/ci/rust-test.toml.
RUST_LINES = ("rust_engine_rules rust_engine rust_cards_lib rust_cards rust_server rust_ai rust_ai_slow "
              "rust_tools_wasm rust_sims").split()

#: The outputs ci.yml's pairs of build and test jobs read (matrix.py's PAIRS, #9215), in order.
PAIR_OUTPUTS = [f"{output}_{pair.replace('-', '_')}" for pair in (*matrix.PAIRS.values(), matrix.OTHER_BUILDS)
                for output in ("rust_test_build", "rust_test")]

#: Every part of every group, in order: the 26 jobs' groups before #6040, the unsharded ones by name.
PARTS = [
    "engine rules", "engine rules 2", "engine rules 3", "engine", "engine golden", "cards lib",
    "cards", "server", "server api", "server practice", "ai", "ai slow",
    "tools fuzz", "tools duos, selfplay", "tools assault", "tools, wasm",
]

RULES = ("-p jackioh-engine --features jackioh-engine/testkit --test {} "
         "--config profile.test.package.jackioh-engine.opt-level=1 "
         "--config profile.test.package.jackioh-cards.opt-level=0")


class Repo:
    """A copy of the three files the generator reads, to change one at a time."""

    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="ci-matrix-"))
        for path in (matrix.GROUPS, matrix.COUNTS, "crates/engine/Cargo.toml"):
            (self.dir / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO_ROOT / path, self.dir / path)

    def edit(self, path, old, new):
        file = self.dir / path
        text = file.read_text(encoding="utf-8")
        assert old in text, f"{old!r} is not in {path}"
        file.write_text(text.replace(old, new, 1), encoding="utf-8")

    def outputs(self):
        return matrix.outputs(self.dir)

    def close(self):
        shutil.rmtree(self.dir)


class MatrixTests(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        self.repo.close()

    def jobs(self):
        return {job["group"]: job for job in self.repo.outputs()["rust_test"]}

    def builds(self):
        return {build["build"]: build for build in self.repo.outputs()["rust_test_build"]}

    def test_the_committed_files_give_todays_jobs(self):
        out = matrix.outputs()
        self.assertEqual([build["build"] for build in out["rust_test_build"]], BUILDS)
        self.assertEqual([job["group"] for job in out["rust_test"]], JOBS)
        self.assertEqual(out["web_unit_shards"], [1, 2, 3, 4, 5, 6])
        self.assertEqual(out["e2e_smoke_shards"], [1, 2, 3])
        self.assertEqual(out["fuzz_slice_shards"], [1, 2, 3, 4])
        self.assertEqual(out["probe_cards_shards"], [1, 2])
        parts = {part["name"]: part for build in out["rust_test_build"] for part in build["parts"]}
        self.assertEqual(sorted(parts), sorted(PARTS))
        for n, name in enumerate(["rules", "rules_2", "rules_3"]):
            self.assertEqual(parts[PARTS[n]]["test"], RULES.format(name))
        self.assertEqual(parts["engine"]["binaries"], "jackioh-engine export_config golden rules rules_2 rules_3")
        self.assertEqual(parts["cards"]["binaries"], "jackioh-cards cards")
        self.assertEqual(parts["ai"]["binaries"], "jackioh-ai ai ai_slow")
        self.assertEqual({name for name, part in parts.items() if part["doc"]}, {"engine", "cards", "ai"})
        self.assertEqual(parts["tools, wasm"]["test"].split(" -- ")[1],
                         "--skip fuzz:: --skip selfplay:: --skip assault_sim::")
        # The tools' two groups that run the `jackioh` binary alone select the packages `tools, wasm`
        # does, so cargo unifies the same features and the build compiles each crate once (#6040).
        selection = parts["tools, wasm"]["test"].split(" -- ")[0]
        for name in ("tools fuzz", "tools duos, selfplay", "tools assault"):
            self.assertEqual(parts[name]["test"].split(" -- ")[0], f"{selection} --bin jackioh", name)
        # Every part runs: once in its build or in a job of count 1, or in each of its shards.
        ran = {}
        for build in out["rust_test_build"]:
            for part in build["parts"]:
                if part.get("run"):
                    ran.setdefault(part["name"], []).append((part["shard"], part["shards"]))
        self.assertEqual(sorted(ran), IN_BUILD)
        for job in out["rust_test"]:
            build = next(b for b in out["rust_test_build"] if b["build"] == job["build"])
            self.assertEqual(job["artifact"], build["artifact"])
            for part in job["parts"]:
                self.assertIn(part["name"], [p["name"] for p in build["parts"]])
                ran.setdefault(part["name"], []).append((part["shard"], part["shards"]))
        self.assertEqual(sorted(ran), sorted(PARTS))
        self.assertEqual(ran["server api"], [(k, 2) for k in range(1, 3)])
        self.assertEqual(ran["tools, wasm"], [(k, 3) for k in range(1, 4)])
        self.assertEqual(ran["tools assault"], [(k, 2) for k in range(1, 3)])
        sharded = ("server api", "tools, wasm", "tools assault")
        self.assertEqual({tuple(v) for name, v in ran.items() if name not in sharded},
                         {((1, 1),)})
        self.assertEqual([build["artifact"] for build in out["rust_test_build"]],
                         ["engine-rules-cards-lib", "engine", "cards-ai", "server", "tools"])
        self.assertEqual([build["cache"] for build in out["rust_test_build"]],
                         ["engine-rules", "engine", "ai", "server", "tools-wasm"])
        self.assertEqual(self.jobs()["engine rules, cards lib"]["lines"], "rust_engine_rules rust_cards_lib")
        self.assertEqual(self.jobs()["cards, ai"]["lines"], "rust_engine rust_cards rust_ai")
        self.assertEqual(self.jobs()["ai slow"]["lines"], "rust_ai_slow")

    def test_a_build_that_runs_its_groups_starts_no_job_for_them_until_a_count_splits_one(self):
        # #8349: the count lives outside .github/, so the night bot can still split such a group.
        self.repo.edit(matrix.COUNTS, '"engine" = 1', '"engine" = 2')
        out = self.repo.outputs()
        parts = {part["name"]: part for build in out["rust_test_build"] for part in build["parts"]}
        self.assertEqual([name for name in PARTS if parts[name].get("run")], [])
        jobs = {job["group"]: job for job in out["rust_test"]}
        self.assertEqual([(jobs[f"engine {k}/2"]["artifact"], jobs[f"engine {k}/2"]["parts"]) for k in (1, 2)],
                         [("engine", [{"name": "engine", "scope": "engine",
                                       "test": parts["engine"]["test"], "shard": k, "shards": 2}])
                          for k in (1, 2)])
        self.assertEqual(sorted(jobs), sorted([*JOBS, "engine 1/2", "engine 2/2"]))
        for old, new, says in (
            ('cache = "engine"\nrun = true', 'cache = "engine"\nrun = "yes"', "`run` is true or false"),
            ('group = "engine"\nbuild = "engine"', 'group = "engine"\nbuild = "engine"\njob = "x"', "`job` names nothing"),
        ):
            repo = Repo()
            try:
                repo.edit(matrix.GROUPS, old, new)
                with self.assertRaisesRegex(matrix.Bad, says):
                    repo.outputs()
            finally:
                repo.close()

    def test_a_builds_groups_are_compiled_alike(self):
        # #6040: "alike" is by a group's own flags, not by crate and not by a cache key. The engine is
        # built at opt-level 1 for its rule tests, 0 for its unit tests and Cargo.toml's 2 for the
        # golden replay, so those are three builds.
        builds = self.builds()
        for name, build in builds.items():
            words = {tuple(matrix.flags(text)) for part in build["parts"] for text in (part["test"], part["doc"]) if text}
            self.assertEqual(len(words), 1, f"{name} compiles more than one set of flags: {words}")
        at = {name: matrix.flags(build["parts"][0]["test"]) for name, build in builds.items()}
        self.assertEqual(at["engine rules, cards lib"], ["profile.test.package.jackioh-cards.opt-level=0",
                                                         "profile.test.package.jackioh-engine.opt-level=1"])
        self.assertEqual(at["engine"], ["profile.test.package.jackioh-cards.opt-level=0",
                                        "profile.test.package.jackioh-engine.opt-level=0"])
        self.assertEqual((at["cards, ai"], at["tools"]), ([], []))
        # #9544: the practice claims compile with the server's other tests, not in a build of their own.
        self.assertEqual([part["name"] for part in builds["server"]["parts"]],
                         ["server", "server api", "server practice"])
        # A group moved into a build of other flags is refused, and so is a `doc` that differs from its `test`.
        self.repo.edit(matrix.GROUPS, 'group = "ai slow"\nbuild = "cards, ai"', 'group = "ai slow"\nbuild = "server"')
        with self.assertRaisesRegex(matrix.Bad, "the build server compiles server with .*opt-level=1 and "
                                                "ai slow with no --config"):
            self.repo.outputs()
        repo = Repo()
        try:
            repo.edit(matrix.GROUPS, 'doc = "-p jackioh-cards"',
                      'doc = "-p jackioh-cards --config profile.test.package.jackioh-cards.opt-level=0"')
            with self.assertRaisesRegex(matrix.Bad, "cards: its `doc` and its `test` differ"):
                repo.outputs()
        finally:
            repo.close()

    def test_the_flags_are_the_config_words_before_the_filters(self):
        self.assertEqual(matrix.flags("-p a --config b=1 --lib --config=a=2 -- --config c=3"), ["a=2", "b=1"])
        self.assertEqual(matrix.flags("-p a --lib"), [])

    def scoped(self, **lines):
        return matrix.outputs(self.repo.dir, lines=lines)

    def test_a_group_out_of_scope_starts_no_job(self):
        # #6084: with one scope line `false` the matrices hold no entry of that scope.
        out = self.scoped(rust_server="false")
        self.assertEqual([build["build"] for build in out["rust_test_build"]],
                         [name for name in BUILDS if not name.startswith("server")])
        self.assertEqual([job["group"] for job in out["rust_test"]],
                         [name for name in JOBS if not name.startswith("server")])
        # A job that runs keeps only its parts in scope, in the build and in the run alike.
        out = self.scoped(rust_engine="false", rust_cards_lib="false")
        builds = {build["build"]: build for build in out["rust_test_build"]}
        jobs = {job["group"]: job for job in out["rust_test"]}
        self.assertNotIn("engine", builds)
        self.assertNotIn("engine", jobs)
        self.assertEqual([part["name"] for part in builds["cards, ai"]["parts"]], ["cards", "ai", "ai slow"])
        self.assertEqual([part["name"] for part in jobs["cards, ai"]["parts"]], ["cards", "ai"])
        self.assertEqual(jobs["cards, ai"]["lines"], "rust_cards rust_ai")
        self.assertEqual([part["name"] for part in jobs["ai slow"]["parts"]], ["ai slow"])
        self.assertEqual([part["name"] for part in jobs["engine rules, cards lib"]["parts"]],
                         ["engine rules", "engine rules 2", "engine rules 3"])
        for entry in out["rust_test_build"] + out["rust_test"]:
            for part in entry["parts"]:
                self.assertNotIn(part["scope"], ("engine", "cards_lib"), entry)

    def test_the_simulations_run_on_a_line_of_their_own(self):
        # #9215: a change only acceptance.rs's scans read plays no game.
        out = self.scoped(rust_sims="false")
        self.assertEqual([job["group"] for job in out["rust_test"] if job["build"] == "tools"],
                         ["tools, wasm 1/3", "tools, wasm 2/3", "tools, wasm 3/3"])
        out = self.scoped(rust_tools_wasm="false")
        self.assertEqual([job["group"] for job in out["rust_test"] if job["build"] == "tools"],
                         ["tools", "tools assault 1/2", "tools assault 2/2"])

    def test_a_pair_names_a_build_that_exists(self):
        self.repo.edit(matrix.GROUPS, 'build = "cards, ai"\ncache', 'build = "cards and ai"\ncache')
        text = (self.repo.dir / matrix.GROUPS).read_text(encoding="utf-8")
        (self.repo.dir / matrix.GROUPS).write_text(text.replace('build = "cards, ai"', 'build = "cards and ai"'), encoding="utf-8")
        with self.assertRaisesRegex(matrix.Bad, "no build is named cards, ai"):
            self.repo.outputs()

    def test_only_an_exact_false_leaves_a_group_out(self):
        # #6084: a doubt never skips a test. An empty line, a missing one and any other word keep
        # every entry, and so does a `matrix` run with no lines at all.
        whole = matrix.outputs(self.repo.dir)
        for value in ("", "true", "False", "no"):
            self.assertEqual(self.scoped(**{line: value for line in RUST_LINES}), whole, value)
        self.assertEqual(self.scoped(), whole)
        self.assertEqual(self.scoped(web="false", full="true"), whole)

    def test_with_every_line_false_the_matrices_are_empty(self):
        # #6084: ci.yml skips a job whose matrix is `[]`, and its summary accepts only that skip.
        out = self.scoped(**{line: "false" for line in RUST_LINES})
        self.assertEqual((out["rust_test_build"], out["rust_test"]), ([], []))
        # The counts are not scoped: their jobs have a job-level `if:` of their own.
        self.assertEqual(out["web_unit_shards"], [1, 2, 3, 4, 5, 6])

    def test_the_other_matrices_leave_out_an_entry_off_its_line(self):
        # #6084, the same shape past `rust-test`: a db suite, a left-out web part, a release binary.
        whole = matrix.outputs(self.repo.dir)
        self.assertEqual([entry["binary"] for entry in whole["rust_build_binaries"]], ["jackioh", "jackioh-server"])
        self.assertEqual([entry["part"] for entry in whole["web_left_out"]], ["audio", "fx, art"])
        self.assertEqual([entry["suite"] for entry in whole["db_suites"]], ["sql invariants"])
        out = self.scoped(server_build="false", web_audio="false", db_sql="false", jackioh_build="true")
        # Each release binary is built on its own line (#6039, #9544).
        self.assertEqual([entry["binary"] for entry in out["rust_build_binaries"]], ["jackioh"])
        self.assertEqual([entry["part"] for entry in out["web_left_out"]], ["fx, art"])
        self.assertEqual(out["db_suites"], [])
        out = self.scoped(web_audio="false", web_fx="false", db_sql="false", jackioh_build="false",
                          server_build="false")
        self.assertEqual((out["rust_build_binaries"], out["web_left_out"], out["db_suites"]), ([], [], []))
        self.assertEqual(self.scoped(server_build="", web_fx="", db_sql=""), whole)
        self.assertEqual({entry["package"] for entry in whole["rust_build_binaries"]}, {"jackioh-tools", "jackioh-server"})

    def test_the_daily_tests_start_a_job_for_each_part_on_its_line(self):
        # #6182: the AI's, the tools' and every other crate's daily tests, each part on its own line.
        whole = matrix.outputs(self.repo.dir)
        self.assertEqual(whole["daily_tests_parts"], [
            {"part": "ai", "line": "daily_tests_ai"}, {"part": "tools", "line": "daily_tests_tools"},
            {"part": "others", "line": "daily_tests_others"}])
        out = self.scoped(daily_tests_ai="false", daily_tests_tools="true", daily_tests_others="false")
        self.assertEqual([entry["part"] for entry in out["daily_tests_parts"]], ["tools"])
        out = self.scoped(daily_tests_ai="false", daily_tests_tools="false", daily_tests_others="false")
        self.assertEqual(out["daily_tests_parts"], [])
        # A missing or empty line keeps its part: a doubt never skips a test.
        self.assertEqual(self.scoped(daily_tests_ai="", daily_tests_tools="false")["daily_tests_parts"],
                         [{"part": "ai", "line": "daily_tests_ai"}, {"part": "others", "line": "daily_tests_others"}])

    def test_a_new_rules_binary_is_built_and_run_by_itself(self):
        self.repo.edit("crates/engine/Cargo.toml", '[[test]]\nname = "golden"',
                       '[[test]]\nname = "rules_4"\npath = "tests/rules_4.rs"\nrequired-features = ["testkit"]\n\n'
                       '[[test]]\nname = "golden"')
        parts = {part["name"]: part for part in self.builds()["engine rules, cards lib"]["parts"]}
        self.assertEqual(parts["engine rules 4"]["test"], RULES.format("rules_4"))
        self.assertEqual(parts["engine rules 4"]["scope"], "engine_rules")
        self.assertEqual(self.builds()["engine"]["parts"][0]["binaries"],
                         "jackioh-engine export_config golden rules rules_2 rules_3 rules_4")
        self.assertIn("engine rules 4", [part["name"] for part in self.jobs()["engine rules, cards lib"]["parts"]])

    def test_a_count_splits_a_group_into_that_many_jobs(self):
        self.repo.edit(matrix.COUNTS, '"tools fuzz" = 1', '"tools fuzz" = 2')
        self.repo.edit(matrix.COUNTS, '"ai" = 1', '"ai" = 3')
        jobs = self.jobs()
        self.assertNotIn("tools fuzz", [part["name"] for part in jobs["tools"]["parts"]])
        self.assertEqual([part["name"] for part in jobs["tools"]["parts"]], ["tools duos, selfplay"])
        self.assertEqual([(jobs[f"tools fuzz {k}/2"]["parts"][0]["shard"], jobs[f"tools fuzz {k}/2"]["parts"][0]["shards"])
                          for k in (1, 2)], [(1, 2), (2, 2)])
        self.assertEqual(jobs["tools fuzz 1/2"]["artifact"], "tools")
        self.assertEqual(jobs["ai 2/3"]["build"], "cards, ai")
        # The build still compiles each part once, its doc tests and binaries check with it.
        parts = [part["name"] for part in self.builds()["cards, ai"]["parts"]]
        self.assertEqual(parts, ["engine golden", "cards", "ai", "ai slow"])
        self.assertEqual(len(jobs), len(JOBS) + 2 + 3)

    def test_a_count_on_a_fanned_out_group_shards_each_of_its_parts(self):
        self.repo.edit(matrix.COUNTS, '"engine rules" = 1', '"engine rules" = 2')
        names = [job["group"] for job in self.repo.outputs()["rust_test"]][:6]
        self.assertEqual(names, ["engine rules 1/2", "engine rules 2/2", "engine rules 2 1/2", "engine rules 2 2/2",
                                 "engine rules 3 1/2", "engine rules 3 2/2"])
        self.assertEqual([part["name"] for part in self.jobs()["engine rules, cards lib"]["parts"]], ["cards lib"])

    def test_a_job_runs_one_builds_parts(self):
        self.repo.edit(matrix.GROUPS, 'group = "ai slow"\nbuild = "cards, ai"\njob = "ai slow"',
                       'group = "ai slow"\nbuild = "cards, ai"\njob = "server"')
        with self.assertRaisesRegex(matrix.Bad, "the job server runs parts of two builds"):
            self.repo.outputs()

    def test_a_group_names_a_build_that_exists_and_every_build_is_named(self):
        self.repo.edit(matrix.GROUPS, 'group = "ai slow"\nbuild = "cards, ai"', 'group = "ai slow"\nbuild = "ai"')
        with self.assertRaisesRegex(matrix.Bad, "`build` names no"):
            self.repo.outputs()
        repo = Repo()
        try:
            repo.edit(matrix.GROUPS, '[[build]]\nbuild = "tools"', '[[build]]\nbuild = "idle"\ncache = "x"\n\n[[build]]\nbuild = "tools"')
            with self.assertRaisesRegex(matrix.Bad, "no group names the build idle"):
                repo.outputs()
        finally:
            repo.close()

    def test_a_sharded_job_shares_its_name_with_no_other(self):
        self.repo.edit(matrix.COUNTS, '"tools fuzz" = 1', '"tools fuzz" = 2')
        self.repo.edit(matrix.GROUPS, 'group = "tools duos, selfplay"\nbuild = "tools"\njob = "tools"',
                       'group = "tools duos, selfplay"\nbuild = "tools"\njob = "tools fuzz 1/2"')
        with self.assertRaisesRegex(matrix.Bad, "two jobs would have the name tools fuzz 1/2"):
            self.repo.outputs()

    def test_the_web_e2e_and_fuzz_counts_come_from_the_file(self):
        self.repo.edit(matrix.COUNTS, "unit = 6", "unit = 5")
        self.repo.edit(matrix.COUNTS, "smoke = 3", "smoke = 5")
        self.repo.edit(matrix.COUNTS, "slice = 4", "slice = 2")
        self.repo.edit(matrix.COUNTS, "cards = 2", "cards = 3")
        out = self.repo.outputs()
        self.assertEqual((out["web_unit_shards"], out["e2e_smoke_shards"], out["fuzz_slice_shards"],
                          out["probe_cards_shards"]), ([1, 2, 3, 4, 5], [1, 2, 3, 4, 5], [1, 2], [1, 2, 3]))

    def test_it_refuses_what_could_hide_a_job_or_flood_the_runners(self):
        for old, new, says in [
            ('"cards" = 1', '"cards" = 0', "from 1 to 8"),
            ('"cards" = 1', '"cards" = 9', "from 1 to 8"),
            ('"cards" = 1', '"cards" = "2"', "from 1 to 8"),
            ('"cards" = 1', '"cards" = 1.5', "from 1 to 8"),
            ('"cards" = 1', '"cards" = true', "from 1 to 8"),
            ('"cards" = 1', '"cards" = 1\n"card" = 2', "names no group"),
            ("unit = 6", "unit = 0", "from 1 to 8"),
            ("unit = 6", "units = 8", "holds only `unit`"),
            ("[e2e]\nsmoke = 3", "[e2e]", "has no `smoke`"),
            ("slice = 4", "slice = 9", "from 1 to 8"),
            ("[fuzz]\nslice = 4", "[fuzz]", "has no `slice`"),
            ("[web]", "[wbe]\nunit = 1\n[web]", "no job reads the table wbe"),
        ]:
            with self.subTest(new=new):
                repo = Repo()
                try:
                    repo.edit(matrix.COUNTS, old, new)
                    with self.assertRaisesRegex(matrix.Bad, says):
                        repo.outputs()
                finally:
                    repo.close()

    def test_a_pattern_that_matches_no_target_fails(self):
        self.repo.edit(matrix.GROUPS, 'tests = "rules*"', 'tests = "rulez*"')
        with self.assertRaisesRegex(matrix.Bad, "no test target of crates/engine/Cargo.toml matches rulez"):
            self.repo.outputs()

    def test_a_pattern_is_a_prefix_and_one_trailing_star(self):
        self.repo.edit(matrix.GROUPS, 'tests = "rules*"', 'tests = "r*s"')
        with self.assertRaisesRegex(matrix.Bad, "one trailing"):
            self.repo.outputs()

    def test_two_jobs_with_one_name_fail(self):
        self.repo.edit(matrix.GROUPS, 'group = "engine golden"', 'group = "engine rules 2"')
        self.repo.edit(matrix.COUNTS, '"engine golden" = 1', '"engine rules 2" = 1')
        with self.assertRaisesRegex(matrix.Bad, "two jobs would have the name engine rules 2"):
            self.repo.outputs()


class ShardTests(unittest.TestCase):
    NAMES = [f"rules::zone_{n}::r{n}000_moves_{n % 7}" for n in range(500)] + ["tests::it_works"]
    #: Doc tests, which ci.yml runs whole in shard 1: cargo splits their names on spaces.
    DOCS = ["src/lib.rs - catalog::register_all (line 12)", "src/zones.rs - Zone (line 4) - compile fail"]

    def listing(self):
        # As `cargo test -- --list --format terse` prints it, two binaries and the doc tests one after
        # the other, the same name in two of them.
        return ([f"{name}: test\n" for name in self.NAMES] + ["tests::it_works: test\n", "bench_it: benchmark\n"]
                + [f"{name}: test\n" for name in self.DOCS])

    def test_every_name_lands_in_exactly_one_shard_for_any_count(self):
        for total in range(1, matrix.MAX_SHARDS + 1):
            shards = [matrix.shard(k, total, self.listing()) for k in range(1, total + 1)]
            flat = [name for names in shards for name in names]
            self.assertEqual(sorted(flat), sorted(set(self.NAMES)), total)
            if total > 1:
                self.assertTrue(all(len(names) > len(self.NAMES) / total / 2 for names in shards), total)

    def test_a_name_keeps_its_shard_whatever_else_is_listed(self):
        alone = matrix.shard(2, 3, ["rules::zone_7::r7000_moves_0: test\n"])
        among = "rules::zone_7::r7000_moves_0" in matrix.shard(2, 3, self.listing())
        self.assertEqual(bool(alone), among)

    def test_the_command_reads_a_terse_list_and_prints_its_shard(self):
        listing = "".join(self.listing())
        printed = [
            subprocess.run([sys.executable, str(SCRIPT), "shard", str(k), "2"], input=listing, text=True,
                           capture_output=True, check=True).stdout.splitlines()
            for k in (1, 2)
        ]
        self.assertEqual(sorted(printed[0] + printed[1]), sorted(set(self.NAMES)))
        for doc in self.DOCS:
            self.assertNotIn(doc, printed[0] + printed[1])

    def test_the_command_refuses_a_shard_past_its_count(self):
        for args in (["shard", "3", "2"], ["shard", "0", "2"], ["shard", "1", "9"], ["shard", "x", "2"]):
            run = subprocess.run([sys.executable, str(SCRIPT), *args], input="", text=True, capture_output=True)
            self.assertNotEqual(run.returncode, 0, args)

    def test_the_matrix_command_prints_one_output_a_line(self):
        run = subprocess.run([sys.executable, str(SCRIPT), "matrix"], text=True, capture_output=True, check=True)
        self.assertEqual([line.split("=", 1)[0] for line in run.stdout.splitlines()],
                         ["rust_test_build", "rust_test", *PAIR_OUTPUTS, "rust_build_binaries", "web_left_out", "db_suites",
                          "daily_tests_parts", "web_unit_shards", "e2e_smoke_shards", "fuzz_slice_shards",
                          "probe_cards_shards"])
        self.assertIn("rust (build tests engine)", run.stderr)
        self.assertIn("rust (test tools, wasm 3/3)", run.stderr)

    def test_the_matrix_command_reads_the_scopes_lines(self):
        # #6084: as the `changes` job calls it, with the lines its scope step wrote.
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "scope.lines"
            path.write_text("full=true\nrust_tools_wasm=false\nrust_sims=false\nrust_server=\nnot a line\ndb_sql=false\n",
                            encoding="utf-8")
            run = subprocess.run([sys.executable, str(SCRIPT), "matrix", str(path)], text=True,
                                 capture_output=True, check=True)
        out = {name: json.loads(value) for name, value in (line.split("=", 1) for line in run.stdout.splitlines())}
        self.assertEqual([job["group"] for job in out["rust_test"]], [name for name in JOBS if "tools" not in name])
        self.assertNotIn("tools", [build["build"] for build in out["rust_test_build"]])
        self.assertEqual((out["rust_test_build_tools"], out["rust_test_tools"]), ([], []))
        self.assertEqual(out["db_suites"], [])
        self.assertNotIn("rust (test tools", run.stderr)
        self.assertIn("rust (test server api 2/2)", run.stderr)


#: A stand-in for a libtest binary: it lists its tests (`--list --format terse`), or appends its
#: arguments, its directory and the variables cargo sets to $FAKE_LOG, one JSON line a run, and fails
#: when told to.
#: A stand-in for cargo in `rust_tests.py build`: `metadata` prints an empty workspace, and `test
#: --no-run` prints the engine's library, compiled with `ts` too when the command selects `--workspace`.
FAKE_CARGO = """#!/usr/bin/env python3
import json, sys
if sys.argv[1] == "metadata":
    print(json.dumps({"packages": []}))
    sys.exit(0)
features = ["testkit", "ts"] if "--workspace" in sys.argv else ["testkit"]
print(json.dumps({"reason": "compiler-artifact", "package_id": "e#jackioh-engine@0.5.0", "features": features,
                  "target": {"name": "jackioh_engine", "kind": ["lib"]}, "profile": {"test": False},
                  "executable": None}))
"""

#: Another, for a build that runs its tests: `test --no-run --test <name>` names the binary
#: target/debug/deps/<name> of the package `a`.
FAKE_TEST_CARGO = """#!/usr/bin/env python3
import json, os, sys
root, args = os.environ["FAKE_ROOT"], sys.argv[1:]
if args[0] == "metadata":
    print(json.dumps({"packages": [{"id": "a", "name": "a", "version": "0.5.0", "targets": []}]}))
    sys.exit(0)
name = args[args.index("--test") + 1]
print(json.dumps({"reason": "compiler-artifact", "package_id": "a", "features": [], "manifest_path": f"{root}/Cargo.toml",
                  "target": {"name": name, "kind": ["test"]}, "profile": {"test": True},
                  "executable": f"{root}/target/debug/deps/{name}"}))
"""

FAKE_TEST = """#!/usr/bin/env python3
import json, os, sys
names = [f"zone_{n}::r{n}_moves" for n in range(40)]
args = sys.argv[1:]
if "--list" in args:
    skips = [args[i + 1] for i, a in enumerate(args) if a == "--skip"]
    for name in names:
        if not any(skip in name for skip in skips):
            print(f"{name}: test")
    sys.exit(0)
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write(json.dumps({"name": os.path.basename(sys.argv[0]), "args": args, "cwd": os.getcwd(),
                          "env": {k: v for k, v in os.environ.items() if k.startswith("CARGO_")}}) + "\\n")
if os.environ.get("FAKE_WRITES"):
    open(os.environ["FAKE_WRITES"], "a").write("changed")
sys.exit(1 if os.environ.get("FAKE_FAIL") == os.path.basename(sys.argv[0]) else 0)
"""


class RunnerTests(unittest.TestCase):
    """.github/ci/rust_tests.py: what a build packs and how a `rust (test …)` job runs it (#6040)."""

    def test_a_parts_test_splits_at_its_double_dash(self):
        self.assertEqual(rust_tests.split("-p a --lib -- api:: --skip api::x"),
                         (["-p", "a", "--lib"], ["api::", "--skip", "api::x"]))
        self.assertEqual(rust_tests.split("-p a --test rules"), (["-p", "a", "--test", "rules"], []))

    def test_only_an_exact_false_skips_a_part(self):
        parts = [{"name": "a", "scope": "x"}, {"name": "b", "scope": "y"}, {"name": "c", "scope": "z"}]
        self.assertEqual([p["name"] for p in rust_tests.wanted(parts, {"rust_x": "false", "rust_y": "true"})],
                         ["b", "c"])

    def test_a_part_that_picks_no_target_runs_its_doc_tests(self):
        self.assertFalse(rust_tests.selects_targets("--workspace --exclude a".split()))
        self.assertFalse(rust_tests.selects_targets(["-p", "jackioh-server", "--config", "x=1"]))
        for flag in ("--lib", "--test", "--bin", "--tests"):
            self.assertTrue(rust_tests.selects_targets(["-p", "a", flag, "b"]), flag)

    def test_the_build_keeps_every_test_binary_and_the_bins_they_start(self):
        def artifact(kind, name, test, exe):
            return json.dumps({"reason": "compiler-artifact", "package_id": "p#a@0.5.0",
                               "manifest_path": "/w/crates/a/Cargo.toml", "target": {"name": name, "kind": [kind]},
                               "profile": {"test": test}, "executable": exe})
        lines = [
            artifact("lib", "a", True, "/w/target/debug/deps/a-1"),
            artifact("bin", "jackioh", False, "/w/target/debug/jackioh"),
            artifact("lib", "serde", False, None),
            json.dumps({"reason": "build-finished", "success": True}),
            "not json",
        ]
        tests, others = rust_tests.artifacts(lines)
        self.assertEqual([(t["kind"], t["target"], t["executable"]) for t in tests],
                         [("lib", "a", "/w/target/debug/deps/a-1")])
        self.assertEqual(others, ["/w/target/debug/jackioh"])

    def test_a_crate_a_later_part_compiles_with_other_features_is_named(self):
        # #6040: `-p jackioh-tools` alone left out the `ts` that `--workspace` turns on for the engine,
        # so the tools' build compiled the engine and every crate above it twice.
        def artifact(package, name, features, kind="lib", test=False):
            return json.dumps({"reason": "compiler-artifact", "package_id": package, "features": features,
                               "target": {"name": name, "kind": [kind]},
                               "profile": {"opt_level": "0", "test": test}, "executable": None})
        engine = "path+file:///w/crates/engine#jackioh-engine@0.5.0"
        first = rust_tests.compiled([
            artifact(engine, "jackioh_engine", ["default", "testkit"]),
            artifact("registry#serde@1", "serde", ["derive"]),
            artifact(engine, "build_script_build", [], kind="custom-build"),
            json.dumps({"reason": "build-finished", "success": True}),
        ])
        self.assertEqual(len(first), 2)
        # The same crates again (fresh), a test of the engine and a crate the first part never built: nothing.
        same = rust_tests.compiled([
            artifact(engine, "jackioh_engine", ["testkit", "default"]),
            artifact(engine, "jackioh_engine", ["default", "testkit"], test=True),
            artifact("registry#ts-rs@11", "ts_rs", []),
        ])
        self.assertEqual(rust_tests.compiled_again(first, same), [])
        # The engine with `ts` too: a second compile, named with both feature sets.
        again = rust_tests.compiled([artifact(engine, "jackioh_engine", ["default", "testkit", "ts"])])
        self.assertEqual(rust_tests.compiled_again(first, again),
                         [(engine, "jackioh_engine", ("default", "testkit", "ts"), [("default", "testkit")])])

    def test_the_build_fails_when_its_parts_compile_a_crate_twice(self):
        root = Path(tempfile.mkdtemp(prefix="ci-build-"))
        try:
            bin_dir = root / "bin"
            bin_dir.mkdir()
            cargo = bin_dir / "cargo"
            cargo.write_text(FAKE_CARGO, encoding="utf-8")
            cargo.chmod(0o755)
            parts = [{"name": "one", "scope": "a", "test": "-p a --bin a", "doc": "", "binaries": ""},
                     {"name": "two", "scope": "a", "test": "--workspace --bin a", "doc": "", "binaries": ""}]
            old_root, old_path = rust_tests.ROOT, os.environ["PATH"]
            rust_tests.ROOT = root
            os.environ["PATH"] = f"{bin_dir}{os.pathsep}{old_path}"
            out = io.StringIO()
            try:
                with contextlib.redirect_stdout(out):
                    ok = rust_tests.build(str(root / "tests.tar.zst"), parts, {})
            finally:
                rust_tests.ROOT = old_root
                os.environ["PATH"] = old_path
            self.assertFalse(ok)
            self.assertIn("::error::two: cargo compiled e#jackioh-engine@0.5.0's jackioh_engine again, with the "
                          "features [testkit, ts], after an earlier part of this build compiled it with [testkit]",
                          out.getvalue())
            self.assertNotIn("::error::one", out.getvalue())
        finally:
            shutil.rmtree(root)

    def build_parts(self, parts, fail="", writes=False):
        """`rust_tests.py build` in a git workspace of two test binaries, `here` and `there`, one a part:
        whether it passed, the binaries it ran, the archive's files (None for no archive) and `built`."""
        root = Path(tempfile.mkdtemp(prefix="ci-build-"))
        try:
            deps = root / "target" / "debug" / "deps"
            wire = root / rust_tests.WIRE
            for path in (deps, wire, root / "bin"):
                path.mkdir(parents=True)
            (wire / "engineConfig.ts").write_text("export const A = 1;\n", encoding="utf-8")
            for name in ("here", "there"):
                (deps / name).write_text(FAKE_TEST, encoding="utf-8")
                (deps / name).chmod(0o755)
            # A stand-in for zstd too, which a developer's machine may lack: the tar as it is.
            for name, text in (("cargo", FAKE_TEST_CARGO), ("zstd", '#!/bin/sh\nfor out; do :; done\ncat > "$out"\n')):
                (root / "bin" / name).write_text(text, encoding="utf-8")
                (root / "bin" / name).chmod(0o755)
            for args in (["init", "-q"], ["add", rust_tests.WIRE],
                         ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "t"]):
                subprocess.run(["git", *args], cwd=root, check=True)
            output, log, archive = root / "output", root / "log", root / "tests.tar.zst"
            env = {"PATH": f"{root / 'bin'}{os.pathsep}{os.environ['PATH']}", "FAKE_ROOT": str(root),
                   "FAKE_LOG": str(log), "FAKE_FAIL": fail, "GITHUB_OUTPUT": str(output),
                   "FAKE_WRITES": str(wire / "engineConfig.ts") if writes else ""}
            with mock.patch.dict(os.environ, env), mock.patch.object(rust_tests, "ROOT", root), \
                    contextlib.redirect_stdout(io.StringIO()):
                ok = rust_tests.build(str(archive), parts, {})
            ran = [json.loads(line)["name"] for line in log.read_text().splitlines()] if log.exists() else []
            files = None
            if archive.exists():
                files = subprocess.run(["tar", "-tf", str(archive)], check=True, capture_output=True,
                                       text=True).stdout.split()
            return ok, ran, files, output.read_text() if output.exists() else ""
        finally:
            shutil.rmtree(root)

    def test_a_build_runs_its_own_groups_and_packs_the_others(self):
        # #8349: rust-test.toml's `run = true`.
        here = {"name": "here", "scope": "a", "test": "-p a --test here", "doc": "", "binaries": "",
                "run": True, "shard": 1, "shards": 1}
        there = {"name": "there", "scope": "a", "test": "-p a --test there", "doc": "", "binaries": ""}
        self.assertEqual(self.build_parts([here]), (True, ["here"], None, "built=false\n"))
        ok, ran, files, built = self.build_parts([here, there])
        self.assertEqual((ok, ran, built), (True, ["here"], "built=true\n"))
        self.assertEqual(sorted(files), ["target/ci-tests/manifest.json", "target/debug/deps/there"])
        # A failing test fails the build, and so does one that leaves the web's generated types changed (V20).
        self.assertEqual(self.build_parts([here, there], fail="here"), (False, ["here"], None, ""))
        self.assertEqual(self.build_parts([here], writes=True), (False, ["here"], None, ""))

    def test_a_packed_integration_test_has_its_packages_bins(self):
        # #6040: `env!("CARGO_BIN_EXE_jackioh")` is a path from compile time, so the archive must
        # hold target/debug/jackioh beside the tests that start it.
        metadata = {"packages": [{"id": "p#tools", "targets": [{"name": "jackioh", "kind": ["bin"]},
                                                              {"name": "acceptance", "kind": ["test"]}]},
                                 {"id": "p#cards", "targets": [{"name": "jackioh-cards", "kind": ["lib"]}]}]}
        test = {"package": "p#tools", "kind": "test", "target": "acceptance"}
        unit = {"package": "p#tools", "kind": "bin", "target": "jackioh"}
        lib = {"package": "p#cards", "kind": "lib", "target": "jackioh-cards"}
        self.assertEqual(rust_tests.missing_bins([test, unit, lib], [], metadata, root="/w"), ["target/debug/jackioh"])
        self.assertEqual(rust_tests.missing_bins([test], ["/w/target/debug/jackioh"], metadata, root="/w"), [])
        # A bin's own unit tests start no bin, and neither does a library's.
        self.assertEqual(rust_tests.missing_bins([unit, lib], [], metadata, root="/w"), [])

    def test_the_binaries_run_only_where_they_were_built(self):
        # #6040: the archive is unpacked at the path it was built at, or every compiled-in path is wrong.
        part = {"name": "a", "scope": "a", "test": "-p jackioh-a", "shard": 1, "shards": 1}
        with self.assertRaisesRegex(SystemExit, "built at /somewhere/else and are unpacked at"):
            self.run_parts([part], built_at="/somewhere/else")

    def test_a_script_is_told_where_one_unpacked_binary_is(self):
        # #9802: crates/server/tests/db/run.sh runs `server_store` itself, from the archive `run` reads.
        root = Path(tempfile.mkdtemp(prefix="ci-path-"))
        try:
            test = {"kind": "test", "target": "server_store", "executable": "/w/deps/server_store-1"}
            unit = {"kind": "lib", "target": "jackioh_server", "executable": "/w/deps/jackioh_server-1"}
            manifest = root / rust_tests.MANIFEST
            manifest.parent.mkdir(parents=True)

            def binary(target, built_at=root, **parts):
                manifest.write_text(json.dumps({"root": str(built_at), "parts": parts}), encoding="utf-8")
                with mock.patch.object(rust_tests, "ROOT", root):
                    return rust_tests.binary(target)

            self.assertEqual(binary("server_store", server=[unit, test], api=[unit, test]), test["executable"])
            for target, parts in (("jackioh_server", {"server": [unit, test]}), ("server_store", {}),
                                  ("server_store", {"a": [test], "b": [{**test, "executable": "/w/deps/server_store-2"}]})):
                with self.assertRaisesRegex(SystemExit, f"test binaries named {target}, not one"):
                    binary(target, **parts)
            with self.assertRaisesRegex(SystemExit, "are unpacked at"):
                binary("server_store", built_at="/somewhere/else", server=[test])
        finally:
            shutil.rmtree(root)

    def run_parts(self, parts, fail="", built_at=None):
        root = Path(tempfile.mkdtemp(prefix="ci-runner-"))
        try:
            crate = root / "crates" / "a"
            crate.mkdir(parents=True)
            deps = root / "target" / "debug" / "deps"
            deps.mkdir(parents=True)
            tests = []
            for name in ("a-1", "rules-2"):
                exe = deps / name
                exe.write_text(FAKE_TEST, encoding="utf-8")
                exe.chmod(0o755)
                tests.append({"executable": str(exe), "manifest_path": str(crate / "Cargo.toml"),
                              "package": "p#jackioh-a@0.5.0", "target": name.split("-")[0],
                              "kind": "lib" if name == "a-1" else "test"})
            manifest = root / rust_tests.MANIFEST
            manifest.parent.mkdir(parents=True)
            manifest.write_text(json.dumps({"root": built_at or str(root), "parts": {"a": tests},
                                            "packages": {"p#jackioh-a@0.5.0": {"name": "jackioh-a", "version": "0.5.0"}}}))
            log = root / "log"
            env = {"FAKE_LOG": str(log), "FAKE_FAIL": fail, "PARTS": json.dumps(parts), "SCOPES": "{}"}
            old = rust_tests.ROOT
            rust_tests.ROOT = root
            saved = {k: os.environ.get(k) for k in env}
            os.environ.update(env)
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    ok = rust_tests.run(parts, {})
            finally:
                rust_tests.ROOT = old
                for k, v in saved.items():
                    if v is None:
                        os.environ.pop(k, None)
                    else:
                        os.environ[k] = v
            runs = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
            return ok, runs, crate
        finally:
            shutil.rmtree(root)

    def test_a_binary_runs_as_cargo_test_runs_it(self):
        ok, runs, crate = self.run_parts([{"name": "a", "scope": "a", "test": "-p jackioh-a -- api:: --skip api::x",
                                          "shard": 1, "shards": 1}])
        self.assertTrue(ok)
        self.assertEqual([run["args"] for run in runs], [["api::", "--skip", "api::x"]] * 2)
        self.assertEqual({run["cwd"] for run in runs}, {str(crate)})
        env = runs[0]["env"]
        self.assertEqual(env["CARGO_MANIFEST_DIR"], str(crate))
        self.assertEqual(env["CARGO_PKG_NAME"], "jackioh-a")
        self.assertEqual(env["CARGO_PKG_VERSION"], "0.5.0")
        self.assertEqual(env["CARGO_CRATE_NAME"], "a")

    def test_every_test_lands_in_exactly_one_shard(self):
        names = []
        for k in (1, 2, 3):
            ok, runs, _ = self.run_parts([{"name": "a", "scope": "a", "test": "-p jackioh-a -- --skip zone_3",
                                          "shard": k, "shards": 3}])
            self.assertTrue(ok)
            for run in runs:
                self.assertEqual(run["args"][0], "--exact")
                names += run["args"][1:]
        expected = [f"zone_{n}::r{n}_moves" for n in range(40) if "zone_3" not in f"zone_{n}::r{n}_moves"]
        self.assertEqual(sorted(names), sorted(expected * 2))  # two binaries, the same names in each

    def test_a_failing_binary_fails_the_job_after_the_rest_run(self):
        ok, runs, _ = self.run_parts([{"name": "a", "scope": "a", "test": "-p jackioh-a", "shard": 1, "shards": 1}],
                                     fail="a-1")
        self.assertFalse(ok)
        self.assertEqual(len(runs), 2)

    def test_a_part_off_its_line_runs_nothing(self):
        part = {"name": "a", "scope": "a", "test": "-p jackioh-a", "shard": 1, "shards": 1}
        old, rust_tests.ROOT = rust_tests.ROOT, Path(tempfile.mkdtemp(prefix="ci-runner-"))
        try:
            with contextlib.redirect_stdout(io.StringIO()) as out:
                self.assertTrue(rust_tests.run([part], {"rust_a": "false"}))  # with no archive to read
            self.assertIn("rust_a=false", out.getvalue())
        finally:
            shutil.rmtree(rust_tests.ROOT)
            rust_tests.ROOT = old


class JobsTests(unittest.TestCase):
    """`matrix.py jobs`: the run's size the runner gate budgets by (#6038), from `changes`' lines."""

    def lines(self, **changed):
        out = {name: json.dumps(value, separators=(",", ":")) for name, value in matrix.outputs().items()}
        names = ("full clippy rust_engine_rules rust_engine rust_cards_lib rust_cards rust_server rust_ai "
                 "rust_ai_slow rust_tools_wasm rust_sims scans jackioh_build jackioh_checks server_build web web_promote web_audio web_fx e2e "
                 "db db_sql db_store db_deploy bot").split()
        out.update({name: "true" for name in names})
        out.update({name: value for name, value in changed.items()})
        return out

    def test_a_full_pull_request_holds_every_job_and_a_docs_one_few(self):
        full = matrix.expected_jobs(self.lines(), "pull_request")
        # bot selftest, rust-lint, the scans, the two release builds, the checks, the 6 test builds and their
        # test jobs, the base build and the classifier; wasm, the client; the web's check, 6
        # units and the left-out tests' one job (#6325); 3 e2e shards and the changed component specs;
        # 2 db suites; the deploy rehearsal's 2.
        self.assertEqual(full, 1 + 1 + 1 + 2 + 1 + len(BUILDS) + len(JOBS) + 2 + 2 + 1 + 6 + 1 + 3 + 1 + 2 + 2)
        self.assertEqual(matrix.expected_jobs(self.lines(full="false"), "pull_request"), 1)
        self.assertEqual(matrix.expected_jobs(self.lines(full="false", bot="false"), "pull_request"), 0)
        # The simulations' own line (#9215): off, their jobs and the fuzz slice start none, and the build
        # and the scans beside them still run.
        still = matrix.outputs(lines={"rust_sims": "false"})
        still = self.lines(rust_sims="false", **{name: json.dumps(value) for name, value in still.items()})
        self.assertEqual(matrix.expected_jobs(still, "pull_request"), full - 3)
        self.assertEqual(matrix.expected_jobs(still, "merge_group"),
                         matrix.expected_jobs(self.lines(), "merge_group") - 3 - 4)
        # A push to main has no classifier and no diff to pick component specs from, but plays the
        # fuzz slice.
        self.assertEqual(matrix.expected_jobs(self.lines(), "push"), full - 2 - 1 + 4)
        off = ("clippy rust_engine_rules rust_engine rust_cards_lib rust_cards rust_ai rust_ai_slow "
               "rust_tools_wasm rust_sims scans server_build web web_audio web_fx e2e db db_deploy bot").split()
        server = self.lines(**{name: "false" for name in off})
        servers = sum(1 for job in JOBS if job.startswith("server"))
        server_builds = sum(1 for build in BUILDS if build.startswith("server"))
        # `jackioh`'s release build (no e2e smoke, so no `jackioh-server`, #6039), the checks, the
        # server's two builds and its test jobs, the base build and the classifier.
        self.assertEqual(matrix.expected_jobs(server, "pull_request"), 1 + 1 + server_builds + servers + 2)
        # A push to main builds the browser module for the cache whatever changed (#6032).
        self.assertEqual(matrix.expected_jobs(server, "push"), 1 + 1 + server_builds + servers + 1)
        # A push the queue built (#6039): the checks are off, and a stray `infra` line from before
        # #8591 starts no job.
        after = dict(server, jackioh_checks="false")
        self.assertEqual(matrix.expected_jobs(after, "push"), 1 + server_builds + servers + 1)
        self.assertEqual(matrix.expected_jobs(dict(after, infra="true"), "push"), 1 + server_builds + servers + 1)
        # The audio and fx tests run on their own lines (#6013), in the promotion tests' job (#6325),
        # which only all three lines off leave out.
        quiet = self.lines(web_audio="false", web_fx="false")
        self.assertEqual(matrix.expected_jobs(quiet, "pull_request"), full)
        self.assertEqual(matrix.expected_jobs(dict(quiet, web_promote="false"), "pull_request"), full - 1)
        # A pull request's daily-size checks, each on its line and on no other event (#6013, #6014):
        # the fuzz slice, the changed daily tests in a job per part (#6182), three runs
        # of the specs it adds.
        daily = self.lines(fuzz_full="true", daily_tests="true", e2e_new="true")
        self.assertEqual(matrix.expected_jobs(daily, "pull_request"), full + 4 + 3 + 3)
        self.assertEqual(matrix.expected_jobs(daily, "merge_group"), matrix.expected_jobs(self.lines(), "merge_group"))
        self.assertEqual(matrix.expected_jobs(daily, "push"), matrix.expected_jobs(self.lines(), "push"))
        self.assertEqual(matrix.expected_jobs(dict(daily, e2e="false"), "pull_request"),
                         matrix.expected_jobs(self.lines(e2e="false"), "pull_request") + 4 + 3)
        # Only the parts the scope left in the matrix: one, the tools', is one job.
        tools = json.dumps(matrix.scoped(matrix.DAILY_TESTS_PARTS, {"daily_tests_ai": "false",
                                                                    "daily_tests_others": "false"}))
        self.assertEqual(matrix.expected_jobs(self.lines(daily_tests="true", daily_tests_parts=tools), "pull_request"),
                         full + 1)
        # The pool probe's cards leg in its shards, on a pull request alone (#6114).
        probe = self.lines(pool_probe="true")
        self.assertEqual(matrix.expected_jobs(probe, "pull_request"), full + 2)
        self.assertEqual(matrix.expected_jobs(probe, "merge_group"), matrix.expected_jobs(self.lines(), "merge_group"))

    def test_the_command_reads_the_lines_and_prints_one_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "scope.lines"
            path.write_text("full=false\nbot=true\nnot a line\n", encoding="utf-8")
            run = subprocess.run([sys.executable, str(SCRIPT), "jobs", "pull_request", str(path)],
                                 text=True, capture_output=True, check=True)
        self.assertEqual(run.stdout, "jobs=1\n")

    def test_the_command_counts_the_matrices_the_scope_lines_do_not_hold(self):
        # ci.yml's `scope` step copies its own $GITHUB_OUTPUT, which holds no output of the `matrix`
        # step before it, so the command reads the matrices itself: a full pull request's count from
        # the scope's lines alone is the whole count, not the one without the 28 sharded jobs.
        scope = {name: value for name, value in self.lines().items() if name not in matrix.outputs()}
        self.assertEqual(len(scope), len(self.lines()) - len(matrix.outputs()))
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "scope.lines"
            path.write_text("".join(f"{name}={value}\n" for name, value in scope.items()), encoding="utf-8")
            run = subprocess.run([sys.executable, str(SCRIPT), "jobs", "pull_request", str(path)],
                                 text=True, capture_output=True, check=True)
        full = matrix.expected_jobs(self.lines(), "pull_request")
        self.assertEqual(run.stdout, f"jobs={full}\n")
        self.assertEqual(full - matrix.expected_jobs(scope, "pull_request"), len(BUILDS) + len(JOBS) + 6 + 3)

    def test_the_runner_gates_full_run_is_a_full_pull_requests_count(self):
        # cigate.FullJobs sizes a CI run whose `gate` job is not there to read yet: it is this count,
        # so a job added to ci.yml moves both (it stood at 57 when the count was 50).
        gate = (REPO_ROOT / "bot" / "go" / "internal" / "cigate" / "cigate.go").read_text(encoding="utf-8")
        held = re.search(r"(?m)^\tFullJobs +?= (\d+)$", gate)
        self.assertIsNotNone(held)
        self.assertEqual(int(held.group(1)), matrix.expected_jobs(self.lines(), "pull_request"))


class WorkflowTests(unittest.TestCase):
    def test_ci_yml_reads_every_output_and_names_no_group_itself(self):
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        for output in (*PAIR_OUTPUTS, "rust_build_binaries", "web_left_out", "db_suites",
                       "daily_tests_parts", "web_unit_shards", "e2e_smoke_shards", "fuzz_slice_shards",
                       "probe_cards_shards"):
            self.assertIn(f"${{{{ steps.matrix.outputs.{output} }}}}", text)
            self.assertIn(f"needs.changes.outputs.{output}", text)
        self.assertNotIn("- group: ", text)
        # The matrices are built from the scope, once it is final (#6084): after the scope step.
        self.assertIn('python3 .github/ci/matrix.py matrix "$RUNNER_TEMP/scope.lines"', text)
        changes = text[text.index("\n  changes:\n"):text.index("\n  gate:\n")]
        self.assertLess(changes.index("- id: scope\n"), changes.index("- id: matrix\n"))
        self.assertLess(changes.index("- id: matrix\n"), changes.index("- id: jobs\n"))
        self.assertIn('cat "$RUNNER_TEMP/matrix.txt" >> "$RUNNER_TEMP/scope.lines"', changes)
        self.assertIn('python3 .github/ci/rust_tests.py build "$RUNNER_TEMP/rust-tests.tar.zst"', text)
        self.assertIn("python3 .github/ci/rust_tests.py run", text)
        self.assertIn("name: rust-tests-${{ matrix.artifact }}", text)
        # No `rust (test …)` job compiles: none restores the Rust cache, and none runs cargo test.
        job = text[text.index("\n  rust-test:\n"):text.index("\n  rust-test-build-engine-rules:\n")]
        self.assertIn('rust-cache: "false"', job)
        self.assertNotIn("run: cargo", job)
        self.assertNotIn("cargo test $", job)

    def test_a_matrix_out_of_scope_starts_no_job_and_only_an_empty_one_may_skip(self):
        # #6084: each job whose matrix `changes` scopes is skipped by its own `if:` when the matrix is
        # empty, reads no line in a first step, and its summary takes a skip only for `[]`.
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")

        def job(name):
            body = text[text.index(f"\n  {name}:\n"):]
            return body[:body.index("\n\n")]

        for name, output, summary, result, held in (
            ("db-suite", "db_suites", "db", "SUITES", "SUITES_MATRIX"),
        ):
            with self.subTest(job=name):
                body = job(name)
                self.assertRegex(body, rf"\n    if: \$\{{\{{ .*needs\.changes\.outputs\.{output} != '\[\]' \}}\}}\n")
                self.assertIn(f"include: ${{{{ fromJSON(needs.changes.outputs.{output}) }}}}", body)
                self.assertNotIn("- id: scope", body)
                self.assertNotIn("steps.scope.outputs.run", body)
                checks = job(summary)
                self.assertIn(f"{held}: ${{{{ needs.changes.outputs.{output} }}}}", checks)
                self.assertIn(f"""if [ "${held}" = '[]' ]; then""", checks)
                branch = checks[checks.index(f"""if [ "${held}" = '[]' ]; then"""):]
                branch = branch[:branch.index("\n          fi\n")]
                self.assertIn(f'test "${result}" = skipped\n          else\n            test "${result}" = success', branch)
        # No job of ci.yml starts only to read its line and stop.
        self.assertNotIn("steps.scope.outputs.run", text)

    def test_the_store_contract_runs_the_servers_build_and_skips_only_on_its_line(self):
        # #9802: `db (store contract)` compiles nothing beside `rust (build tests server)`, whose archive holds
        # both binaries it runs, and `db` takes its skip only for `db_store` exactly `false`.
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")

        def job(name):
            body = text[text.index(f"\n  {name}:\n"):]
            return body[:body.index("\n\n")]

        body = job("db-store")
        self.assertIn("\n    name: db (store contract)\n    needs: [changes, gate, rust-test-build-server]\n", body)
        self.assertIn("SHARED: ${{ needs.rust-test-build-server.result != 'skipped' }}", body)
        self.assertIn("run: sh crates/server/tests/db/run.sh", body)
        [build] = matrix.outputs()["rust_test_build_server"]
        self.assertIn(f"name: rust-tests-{build['artifact']}\n", body)
        # A part that picks no target compiles every test binary of the package, `server_store` among them.
        self.assertTrue(any(rust_tests.split(part["test"])[0][:2] == ["-p", "jackioh-server"]
                            and not rust_tests.selects_targets(rust_tests.split(part["test"])[0])
                            for part in build["parts"]))
        summary = job("db")
        self.assertRegex(summary, r"\n    needs: \[.*\bdb-store\b")
        script = textwrap.dedent(summary[summary.index("        run: |\n") + len("        run: |\n"):])

        def passes(store, line="true", **env):
            told = {"FULL": "true", "DB": "true", "DB_DEPLOY": "false", "SUITES": "skipped", "SUITES_MATRIX": "[]",
                    "CRATES": "skipped", "DEPLOY": "skipped", "STORE": store, "DB_STORE": line, **env}
            return subprocess.run(["bash", "-e", "-c", script], capture_output=True,
                                  env={**os.environ, **told}).returncode == 0

        self.assertTrue(passes("success"))
        self.assertTrue(passes("skipped", line="false"))
        for result in ("failure", "cancelled", "skipped"):
            self.assertFalse(passes(result), result)
            self.assertFalse(passes(result, line=""), result)
            self.assertFalse(passes(result, SUITES="success", SUITES_MATRIX="[1]"), result)
        self.assertFalse(passes("success", SUITES="failure", SUITES_MATRIX="[1]"))

    def test_a_test_job_waits_for_its_own_build_alone(self):
        # #9215: each pair of PAIRS is a build and its test jobs, on the pair's own two matrices, with
        # the steps of the pair with no suffix, which holds every other build.
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")

        def job(name):
            body = text[text.index(f"\n  {name}:\n"):]
            return body[:body.index("\n\n")]

        for pair in (*matrix.PAIRS.values(), matrix.OTHER_BUILDS):
            suffix = "" if pair == matrix.OTHER_BUILDS else f"-{pair}"
            for kind, title in (("rust-test-build", "rust (build tests ${{ matrix.build }})"),
                                ("rust-test", "rust (test ${{ matrix.group }})")):
                with self.subTest(job=kind + suffix):
                    body = job(kind + suffix)
                    output = f"{kind}-{pair}".replace("-", "_")
                    needs = f"[changes, gate, rust-test-build{suffix}]" if kind == "rust-test" else "[changes, gate]"
                    self.assertIn(f"\n    name: {title}\n    needs: {needs}\n", body)
                    self.assertRegex(body, rf"\n    if: \$\{{\{{ .*needs\.changes\.outputs\.{output} != '\[\]' \}}\}}\n")
                    self.assertIn(f"include: ${{{{ fromJSON(needs.changes.outputs.{output}) }}}}", body)
                    self.assertIn(f"\n    steps: {'*' if suffix else '&'}{kind}-steps", body)
        # Between them the pairs hold every build and every test job once, each with its own build.
        out = matrix.outputs()
        for output, key in (("rust_test_build", "build"), ("rust_test", "group")):
            held = [entry[key] for name in PAIR_OUTPUTS if re.sub(r"_(engine_rules|cards_ai|server|tools|others)$", "", name) == output
                    for entry in out[name]]
            self.assertEqual(sorted(held), sorted(entry[key] for entry in out[output]))
        for pair in (*matrix.PAIRS.values(), matrix.OTHER_BUILDS):
            pair = pair.replace("-", "_")
            self.assertLessEqual({entry["build"] for entry in out[f"rust_test_{pair}"]},
                                 {entry["build"] for entry in out[f"rust_test_build_{pair}"]}, pair)
        self.assertEqual([entry["build"] for entry in out["rust_test_build_others"]], ["engine"])
        self.assertEqual(out["rust_test_others"], [])

    def test_rust_passes_only_when_every_pair_passed_or_its_matrix_is_empty(self):
        # The summary's own script, run on what GitHub would hand it (#9215).
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        summary = text[text.index("\n  rust:\n"):]
        summary = summary[:summary.index("\n\n")]
        script = textwrap.dedent(summary[summary.index("        run: |\n") + len("        run: |\n"):])
        pairs = re.search(r"\n          PAIRS: (.+)\n", summary).group(1)
        self.assertEqual(sorted(pairs.split()), sorted([*matrix.PAIRS.values(), matrix.OTHER_BUILDS]))
        jobs = [f"{kind}{'' if pair == matrix.OTHER_BUILDS else '-' + pair}" for pair in pairs.split()
                for kind in ("rust-test-build", "rust-test")]
        for job in jobs:
            self.assertRegex(summary, rf"\n    needs: \[.*\b{job}[,\]]")

        def passes(outputs, results, **env):
            needs = {"changes": {"result": "success", "outputs": outputs}, **{job: {"result": r} for job, r in results.items()}}
            told = {name: "success" for name in ("LINT", "BUILD", "CHECKS", "SCANS", "SLICE", "CLASSIFY")}
            told.update({"FULL": "true", "CLIPPY": "true", "SIMS": "true", "EVENT": "merge_group", "PULL": "false"}, **env)
            run = subprocess.run(["bash", "-e", "-c", script], text=True, capture_output=True,
                                 env={**os.environ, **told, "PAIRS": pairs, "NEEDS": json.dumps(needs)})
            return run.returncode == 0

        def held(**lines):
            return {name: json.dumps(value) for name, value in matrix.outputs(lines=lines).items()}

        def green(outputs):
            return {job: "skipped" if outputs[name] == "[]" else "success" for job, name in zip(
                jobs, [f"{kind}_{pair}".replace("-", "_") for pair in pairs.split() for kind in ("rust-test-build", "rust-test")])}

        whole, none = held(), held(**{line: "false" for line in RUST_LINES})
        self.assertTrue(passes(whole, green(whole)))
        self.assertTrue(passes(none, green(none)))
        # The scans may skip only on their own line, and the slice on a pull request only on `fuzz_full` (#9544).
        self.assertFalse(passes(whole, green(whole), SCANS="skipped"))
        self.assertFalse(passes(whole, green(whole), SCANS="failure"))
        self.assertTrue(passes(whole, green(whole), SCANS="skipped", SCANS_SCOPE="false"))
        pull = {"EVENT": "pull_request", "DAILY_SCOPE": "false", "DAILY": "skipped", "PROBE_SCOPE": "false",
                "PROBE": "skipped", "SLICE": "skipped"}
        self.assertTrue(passes(whole, green(whole), **pull, FUZZ_FULL_SCOPE="false"))
        self.assertFalse(passes(whole, green(whole), **pull, FUZZ_FULL_SCOPE="true"))
        self.assertTrue(passes(whole, green(whole), **{**pull, "SLICE": "success"}, FUZZ_FULL_SCOPE="true"))
        for job in jobs:
            for bad in ("failure", "cancelled", "skipped"):
                if green(whole)[job] != bad:
                    self.assertFalse(passes(whole, {**green(whole), job: bad}), (job, bad))
            self.assertFalse(passes(none, {**green(none), job: "failure"}), job)
            self.assertFalse(passes(whole, {k: v for k, v in green(whole).items() if k != job}), job)
        # A matrix `changes` never wrote is not an empty one.
        self.assertFalse(passes({}, green(none)))
        # The fuzz slice is held to the simulations' line, and to nothing on a pull request.
        self.assertFalse(passes(whole, green(whole), SLICE="skipped"))
        self.assertTrue(passes(whole, green(whole), SLICE="skipped", SIMS="false"))

    def test_the_left_out_web_tests_share_one_job_that_skips_only_when_all_are_off(self):
        # #6325: the promotion tests and web_left_out's parts run as steps of one job, which starts
        # when any is on; its summary takes a skip only when the matrix is `[]` and web_promote `false`.
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        body = text[text.index("\n  web-left-out:\n"):]
        body = body[:body.index("\n\n")]
        self.assertIn("(needs.changes.outputs.web_promote != 'false' || needs.changes.outputs.web_left_out != '[]') }}", body)
        self.assertIn("if: ${{ needs.changes.outputs.web_promote != 'false' }}\n", body)
        self.assertIn("if: ${{ !cancelled() && needs.changes.outputs.web_left_out != '[]' }}\n", body)
        self.assertIn("PARTS: ${{ needs.changes.outputs.web_left_out }}", body)
        self.assertIn("jq -r '[.[].paths] | join(\" \")'", body)
        self.assertNotIn("matrix", body.split("steps:")[0])
        self.assertEqual(matrix.WEB_LEFT_OUT, ("web_promote", *[part["line"] for part in matrix.WEB_LEFT_OUT_PARTS]))
        checks = text[text.index("\n  web:\n"):]
        checks = checks[:checks.index("\n\n")]
        self.assertIn("""if [ "$LEFT_OUT_MATRIX" = '[]' ] && [ "$WEB_PROMOTE" = false ]; then""", checks)
        self.assertIn('test "$LEFT_OUT" = skipped\n          else\n            test "$LEFT_OUT" = success', checks)
        lines = {"full": "true", "web": "true", "web_unit_shards": "[1]", "bot": "false"}
        off = dict(lines, web_promote="false", web_audio="false", web_fx="false")
        quiet = matrix.expected_jobs(off, "push")
        for name in matrix.WEB_LEFT_OUT:
            with self.subTest(line=name):
                self.assertEqual(matrix.expected_jobs(dict(off, **{name: "true"}), "push"), quiet + 1)
        self.assertEqual(matrix.expected_jobs(lines, "push"), quiet + 1)

    def test_the_job_count_knows_every_job_of_ci_yml(self):
        text = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        jobs = set(re.findall(r"(?m)^  ([a-z0-9-]+):\n", text[text.index("\njobs:\n"):]))
        self.assertEqual(jobs, matrix.COUNTED | matrix.NOT_COUNTED)
        self.assertFalse(matrix.COUNTED & matrix.NOT_COUNTED)
        self.assertIn('python3 .github/ci/matrix.py jobs "$EVENT" "$RUNNER_TEMP/scope.lines"', text)


if __name__ == "__main__":
    unittest.main()
