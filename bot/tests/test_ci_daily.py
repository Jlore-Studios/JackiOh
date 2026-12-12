"""A pull request's daily-size checks (#6013, #6014): .github/ci/daily_tests.py, which picks the
daily tests of the Rust sources a diff changes, and ci.yml's jobs that run them, the daily fuzz and
the specs a pull request adds. A file's daily tests must never be a green run of nothing, the fuzz
must be the daily run's size, and none of the three may run in the merge queue's build. The daily
tests run in a job per part (#6182), and every daily file lands in exactly one part's job."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import re
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest import mock

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "daily_tests.py"
SCOPE = REPO_ROOT / "scripts" / "ci-scope.sh"

_spec = importlib.util.spec_from_file_location("ci_daily_tests", SCRIPT)
daily = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(daily)

_spec = importlib.util.spec_from_file_location("ci_matrix", REPO_ROOT / ".github" / "ci" / "matrix.py")
matrix = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(matrix)

DAILY = '#[test]\n#[ignore = "daily: a sweep"]\nfn sweeps() {}\n'


def tree(files):
    """A temporary root holding `files` (path to text), and `cargo metadata`'s part for the two
    packages the tests use: `a` with a library, a binary and the integration tests `it` and `perf`,
    and `a/sub`, a package inside it."""
    root = Path(tempfile.mkdtemp())
    for path, text in files.items():
        file = root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")

    def target(kind, name, path):
        return {"kind": [kind], "name": name, "src_path": str(root / path)}

    metadata = {"packages": [
        {"name": "a", "manifest_path": str(root / "crates/a/Cargo.toml"), "targets": [
            target("lib", "a", "crates/a/src/lib.rs"), target("bin", "a", "crates/a/src/main.rs"),
            target("test", "it", "crates/a/tests/it.rs"), target("test", "perf", "crates/a/tests/perf.rs")]},
        {"name": "sub", "manifest_path": str(root / "crates/a/sub/Cargo.toml"), "targets": [
            target("lib", "sub", "crates/a/sub/src/lib.rs")]},
    ]}
    return root, metadata


class Picking(unittest.TestCase):
    def test_only_a_changed_rust_source_that_holds_a_daily_test_counts(self):
        root, _ = tree({
            "crates/a/src/gate.rs": DAILY,
            "crates/a/src/plain.rs": "#[test]\nfn quick() {}\n",
            "crates/a/src/other.rs": '#[ignore = "flaky"]\n',
            "crates/a/tests/scan.rs": '//! every `#[ignore]` reads `#[ignore = "daily: <why>"]`\nconst MARK: &str = "#[ignore = \\"daily: ";\n',
            "crates/a/notes.md": DAILY,
            "apps/web/gate.rs": DAILY,
            "crates/tools/tests/pool_probe.rs": DAILY,
        })
        changed = ["crates/a/src/gate.rs", "crates/a/src/plain.rs", "crates/a/src/other.rs", "crates/a/tests/scan.rs",
                   "crates/a/notes.md",
                   "apps/web/gate.rs", "crates/tools/tests/pool_probe.rs", "crates/a/src/removed.rs"]
        self.assertEqual(daily.daily_files(changed, root), ["crates/a/src/gate.rs"])

    def test_a_module_is_named_for_its_file_its_folder_or_its_path_declaration(self):
        root, _ = tree({
            "crates/a/tests/it.rs": '#[path = "host_fuzz.rs"]\nmod host_soak;\nmod ai;\n',
            "crates/a/tests/host_fuzz.rs": DAILY,
            "crates/a/tests/ai/lethal.rs": DAILY,
            "crates/a/tests/actor/mod.rs": DAILY,
        })
        self.assertEqual(daily.module("crates/a/tests/host_fuzz.rs", "crates/a", root), "host_soak")
        self.assertEqual(daily.module("crates/a/tests/ai/lethal.rs", "crates/a", root), "lethal")
        self.assertEqual(daily.module("crates/a/tests/actor/mod.rs", "crates/a", root), "actor")

    def test_a_file_runs_in_its_own_package_and_side(self):
        root, metadata = tree({"crates/a/tests/it.rs": "mod lethal;\n"})
        files = ["crates/a/src/gate.rs", "crates/a/src/stats.rs", "crates/a/tests/lethal.rs", "crates/a/tests/perf.rs",
                 "crates/a/sub/src/map.rs"]
        features = ["--features", daily.FEATURES]
        self.assertEqual(daily.commands(files, metadata, root), [
            (["test", "-p", "a", "--lib", "--bins", *features], ["gate::", "stats::"],
             [("crates/a/src/gate.rs", "gate::"), ("crates/a/src/stats.rs", "stats::")]),
            (["test", "-p", "a", "--tests", *features], ["lethal::"], [("crates/a/tests/lethal.rs", "lethal::")]),
            # A target's root is the target, whole.
            (["test", "-p", "a", "--test", "perf", *features], [], [("crates/a/tests/perf.rs", None)]),
            (["test", "-p", "sub", "--lib", *features], ["map::"], [("crates/a/sub/src/map.rs", "map::")]),
        ])

    def test_a_librarys_own_root_runs_every_daily_test_of_its_side(self):
        root, metadata = tree({})
        (cargo, filters, files), = daily.commands(["crates/a/src/gate.rs", "crates/a/src/lib.rs"], metadata, root)
        self.assertEqual((cargo[:5], filters), (["test", "-p", "a", "--lib", "--bins"], []))
        self.assertEqual(files, [("crates/a/src/gate.rs", "gate::"), ("crates/a/src/lib.rs", None)])

    def test_a_file_outside_src_and_tests_or_any_package_is_refused(self):
        root, metadata = tree({})
        with self.assertRaises(SystemExit):
            daily.commands(["crates/a/benches/x.rs"], metadata, root)
        with self.assertRaises(SystemExit):
            daily.commands(["crates/b/src/x.rs"], metadata, root)

    def test_a_file_whose_filter_finds_no_test_is_named(self):
        names = daily.listed("ai::lethal::r1_finds_lethal: test\nperf::budget: test\n\n2 tests, 0 benchmarks\n")
        self.assertEqual(names, ["ai::lethal::r1_finds_lethal", "perf::budget"])
        files = [("crates/a/tests/ai/lethal.rs", "lethal::"), ("crates/a/tests/soak.rs", "soak::")]
        self.assertEqual(daily.unmatched(files, names), ["crates/a/tests/soak.rs"])
        self.assertEqual(daily.unmatched([("crates/a/tests/perf.rs", None)], names), [])
        self.assertEqual(daily.unmatched([("crates/a/tests/perf.rs", None)], []), ["crates/a/tests/perf.rs"])

    def test_every_daily_file_of_the_tree_has_a_run(self):
        """The real tree: each file that holds a daily test, but the pool probe, lands in a run, and a
        module's filter names it as some source declares it."""
        marked = subprocess.run(["git", "grep", "-l", "-E", r'^[[:space:]]*#\[ignore = "daily:', "--", "crates/*.rs"],
                                cwd=REPO_ROOT,
                                check=True, capture_output=True, text=True).stdout.split()
        files = daily.daily_files(marked)
        self.assertEqual(sorted(set(marked) - set(files)), sorted(daily.LEFT_OUT))
        try:
            metadata = json.loads(subprocess.run(
                ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"], cwd=REPO_ROOT,
                check=True, capture_output=True, text=True).stdout)
        except (OSError, subprocess.CalledProcessError) as error:
            self.skipTest(f"no cargo here: {error}")
        held = [path for _, _, run in daily.commands(files, metadata) for path, _ in run]
        self.assertEqual(sorted(held), sorted(files))
        for _, _, run in daily.commands(files, metadata):
            for path, wanted in run:
                if wanted is None:
                    continue
                name = wanted[: -len("::")]
                package = REPO_ROOT / path.split("/src/")[0].split("/tests/")[0]
                declared = any(re.search(rf"\bmod {re.escape(name)}\b", source.read_text(encoding="utf-8"))
                               for source in package.rglob("*.rs") if "target" not in source.parts)
                self.assertTrue(declared, f"{path}: no source of its package declares `mod {name}`")


def scope(files):
    """scripts/ci-scope.sh's lines, {name: value}, for a diff that adds `files` (path to text) to a
    repository of one empty commit."""
    with tempfile.TemporaryDirectory() as tmp:
        def git(*args):
            subprocess.run(["git", "-c", "user.name=ci", "-c", "user.email=ci@example.invalid",
                            "-c", "commit.gpgsign=false", *args], cwd=tmp, check=True, capture_output=True)

        git("init", "-q")
        git("commit", "-q", "--allow-empty", "-m", "base")
        git("tag", "base")
        for path, text in files.items():
            file = Path(tmp) / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8")
        git("add", "-A")
        git("commit", "-q", "-m", "head")
        out = subprocess.run(["sh", str(SCOPE), "base", "HEAD"], cwd=tmp, check=True, capture_output=True,
                             text=True).stdout
    return dict(line.split("=", 1) for line in out.splitlines())


class Parts(unittest.TestCase):
    """#6182: the daily tests run in a job per part, the AI's, the tools' and every other crate's, each
    on scripts/ci-scope.sh's line for it, and the script runs the files of the part it is given alone."""

    LINES = [f"daily_tests_{name}" for name in (*daily.PARTS, daily.OTHERS)]

    def test_a_file_is_in_the_part_of_its_folder(self):
        self.assertEqual(daily.part("crates/ai/tests/ai/lethal.rs"), "ai")
        self.assertEqual(daily.part("crates/tools/src/fuzz.rs"), "tools")
        self.assertEqual(daily.part("crates/tools/tests/perf.rs"), "tools")
        for path in ("crates/shared/tests/host_fuzz.rs", "crates/server/tests/actor/perf.rs",
                     "crates/run/src/map_fuzz_tests.rs", "crates/aim/src/x.rs"):
            self.assertEqual(daily.part(path), "others", path)

    def test_the_matrix_has_a_job_for_each_part_on_its_line(self):
        self.assertEqual([(entry["part"], entry["line"]) for entry in matrix.DAILY_TESTS_PARTS],
                         [(name, f"daily_tests_{name}") for name in (*daily.PARTS, daily.OTHERS)])
        declared = re.search(r'^LINES="([a-z0-9_ ]*)"$', SCOPE.read_text(encoding="utf-8"), re.M).group(1).split()
        for line in ("daily_tests", *self.LINES):
            self.assertIn(line, declared)

    def test_ci_scope_turns_on_the_line_of_each_daily_files_part(self):
        for path in ("crates/ai/tests/ai/lethal.rs", "crates/tools/src/gate.rs", "crates/shared/tests/host_fuzz.rs"):
            with self.subTest(path=path):
                lines = scope({path: DAILY})
                self.assertEqual(lines["daily_tests"], "true")
                self.assertEqual({line: lines[line] for line in self.LINES},
                                 {line: "true" if line == f"daily_tests_{daily.part(path)}" else "false"
                                  for line in self.LINES})
        # Two parts at once; and none for a file that holds no daily test, nor for the pool probe.
        lines = scope({"crates/ai/src/lib.rs": DAILY, "crates/run/src/map.rs": DAILY,
                       "crates/tools/src/plain.rs": "#[test]\nfn quick() {}\n"})
        self.assertEqual([line for line in self.LINES if lines[line] == "true"],
                         ["daily_tests_ai", "daily_tests_others"])
        lines = scope({"crates/tools/tests/pool_probe.rs": DAILY, "crates/ai/src/plain.rs": "#[test]\nfn quick() {}\n"})
        self.assertEqual({line: lines[line] for line in ("daily_tests", *self.LINES)},
                         dict.fromkeys(("daily_tests", *self.LINES), "false"))

    def run_main(self, part, changed):
        """daily_tests.py's main for `part` on a diff of `changed`, the real tree's files, with git and
        cargo faked: (its return, what it printed, the commands it ran)."""
        metadata = {"packages": [
            {"name": name, "manifest_path": str(REPO_ROOT / folder / "Cargo.toml"), "targets": [
                {"kind": ["lib"], "name": name.replace("-", "_"), "src_path": str(REPO_ROOT / folder / "src/lib.rs")}]}
            for name, folder in (("jackioh-ai", "crates/ai"), ("jackioh-tools", "crates/tools"))]}
        calls = []

        def run(args, **_):
            calls.append(args)
            if args[:2] == ["git", "diff"]:
                stdout = "".join(f"{path}\n" for path in changed)
            elif args[:2] == ["cargo", "metadata"]:
                stdout = json.dumps(metadata)
            else:
                stdout = "shadow_ban::sweeps: test\n" if "--list" in args else ""
            return subprocess.CompletedProcess(args, 0, stdout=stdout)

        printed = io.StringIO()
        with mock.patch.object(daily.subprocess, "run", run), contextlib.redirect_stdout(printed), \
                contextlib.redirect_stderr(io.StringIO()):
            code = daily.main(["daily_tests.py", "base", "head", *([part] if part else [])])
        return code, printed.getvalue(), calls

    def test_the_script_runs_only_the_files_of_its_part(self):
        changed = ["crates/ai/tests/ai/shadow_ban.rs", "crates/tools/src/fuzz.rs"]
        code, printed, calls = self.run_main("others", changed)
        self.assertEqual(code, 0)
        self.assertIn("in the part `others` holds a daily test: nothing to run", printed)
        self.assertEqual([args[:2] for args in calls], [["git", "diff"]])
        code, printed, calls = self.run_main("ai", changed)
        self.assertEqual(code, 0, printed)
        tests = [args for args in calls if args[:2] == ["cargo", "test"]]
        self.assertEqual(len(tests), 2)  # the list, then the run
        for args in tests:
            self.assertEqual(args[2:5], ["-p", "jackioh-ai", "--tests"])
        self.assertIn("shadow_ban::", tests[0])
        self.assertEqual(tests[1][-3:], ["--ignored", "--exact", "shadow_ban::sweeps"])
        self.assertNotIn("jackioh-tools", printed)
        # Without a part, every part's files; an unknown part is refused before anything runs.
        code, printed, calls = self.run_main(None, changed)
        self.assertIn("-p jackioh-tools", printed)
        self.assertIn("-p jackioh-ai", printed)
        code, _, calls = self.run_main("web", changed)
        self.assertEqual((code, calls), (2, []))


class Budget(unittest.TestCase):
    """#6114: a part's job runs the changed files' daily tests that fit its budget by their measured
    times, shortest first, and names each it leaves to the daily run and why."""

    def test_the_shortest_measured_run_first_while_the_budget_lasts(self):
        seconds = {"a::quick": 60, "a::mid": 100, "a::long": 400}
        run, left, rest = daily.choose(["a::long", "a::mid", "a::quick", "a::new"], set(), seconds, 180)
        self.assertEqual(run, ["a::new", "a::quick", "a::mid"])
        self.assertEqual([name for name, _ in left], ["a::long"])
        self.assertIn("400 s on a runner, past the 20 s left of", left[0][1])
        self.assertEqual(rest, 20)

    def test_a_test_the_owner_keeps_off_per_pr_ci_stays_daily(self):
        run, left, rest = daily.choose(["m::tests::held", "m::tests::other"], {"held"}, {}, 180)
        self.assertEqual((run, rest), (["m::tests::other"], 180))
        self.assertEqual(left, [("m::tests::held", "kept off per-PR CI by the owner (#4093)")])

    def test_the_owners_hold_is_read_from_the_mark_up_to_its_function(self):
        root, _ = tree({"crates/a/src/x.rs": (
            '#[test]\n#[ignore = "daily: off per-PR CI by owner decision (#4093)"]\nfn held() {}\n'
            '#[test]\n#[ignore = "daily: a sweep"]\nfn swept() {}\n'
            '#[test]\n#[ignore = "daily: two lines,\n   off per-PR CI (#4093)"]\nfn wrapped() {}\n')})
        self.assertEqual(daily.owner_held(["crates/a/src/x.rs"], root), {"held", "wrapped"})

    def test_every_measured_time_is_a_daily_test_of_the_tree(self):
        table = tomllib.loads(daily.TIMES.read_text(encoding="utf-8"))
        self.assertIsInstance(table["run"], int)
        marked = set()
        for source in (REPO_ROOT / "crates").rglob("*.rs"):
            if "target" in source.relative_to(REPO_ROOT).parts:
                continue
            text = source.read_text(encoding="utf-8", errors="replace")
            for mark in daily.MARK_LINE.finditer(text):
                fn = re.compile(r"\bfn\s+(\w+)").search(text, mark.start())
                marked.add(fn.group(1))
        self.assertTrue(table["seconds"])
        for name, took in table["seconds"].items():
            self.assertIn(name.rsplit("::", 1)[-1], marked, f"{name}: no daily test by that name")
            self.assertIsInstance(took, int)
            self.assertGreaterEqual(took, 60, name)

    def test_ci_runs_this_suite_when_a_source_with_a_daily_test_changes(self):
        # #6676 dropped three daily marks with `bot selftest` skipped, and the times above went stale
        # on main (#6725).
        ci = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertIn("                crates/*.rs)\n", ci)
        self.assertIn("""| grep -qF '""" + daily.MARK + """'; then bot=true; fi ;;\n""", ci)

    def test_the_script_names_what_it_leaves_and_runs_none_of_it(self):
        listing = "shadow_ban::slow: test\n"
        metadata = {"packages": [{"name": "jackioh-ai", "manifest_path": str(REPO_ROOT / "crates/ai/Cargo.toml"),
                                  "targets": [{"kind": ["lib"], "name": "jackioh_ai",
                                               "src_path": str(REPO_ROOT / "crates/ai/src/lib.rs")}]}]}
        calls = []

        def run(args, **kwargs):
            calls.append(args)
            if args[:2] == ["git", "diff"]:
                return subprocess.CompletedProcess(args, 0, stdout="crates/ai/tests/ai/shadow_ban.rs\n")
            if args[:2] == ["cargo", "metadata"]:
                return subprocess.CompletedProcess(args, 0, stdout=json.dumps(metadata))
            return subprocess.CompletedProcess(args, 0, stdout=listing if "--list" in args else "")

        printed = io.StringIO()
        with mock.patch.object(daily.subprocess, "run", run), contextlib.redirect_stdout(printed), \
                mock.patch.object(daily.tomllib, "loads", lambda _: {"seconds": {"shadow_ban::slow": 900}}):
            code = daily.main(["daily_tests.py", "base", "head", "ai"])
        self.assertEqual(code, 0, printed.getvalue())
        self.assertIn("left to the daily run: shadow_ban::slow: 900 s on a runner", printed.getvalue())
        self.assertEqual(len([args for args in calls if args[:2] == ["cargo", "test"]]), 1)  # the list alone


class Workflow(unittest.TestCase):
    """ci.yml's three jobs (#6014): each on its scripts/ci-scope.sh line, on a pull request alone."""

    def setUp(self):
        self.ci = (REPO_ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.super = (REPO_ROOT / ".github/workflows/super.yml").read_text(encoding="utf-8")

    def job(self, name):
        found = re.search(rf"^  {re.escape(name)}:\n(.*?)(?=^  [a-z0-9-]+:\n|\Z)", self.ci, re.S | re.M)
        self.assertIsNotNone(found, name)
        return found.group(1)

    def test_each_job_runs_on_its_line_and_never_in_the_merge_queue(self):
        for name, line in (("rust-fuzz-full", "fuzz_full"), ("rust-daily", "daily_tests"), ("e2e-new", "e2e_new"),
                           ("rust-pool-probe", "pool_probe")):
            condition = re.search(r"^    if: (.*)$", self.job(name), re.M).group(1)
            self.assertIn(f"needs.changes.outputs.{line} == 'true'", condition, name)
            self.assertIn("github.event_name == 'pull_request'", condition, name)
            self.assertIn("needs.changes.outputs.full == 'true'", condition, name)
            self.assertIn(f"      {line}: ${{{{ steps.scope.outputs.{line} }}}}\n", self.ci)
            self.assertNotIn("continue-on-error", self.job(name), f"{name} gates the pull request")

    def test_the_fuzz_is_the_daily_runs_size(self):
        """The super run's size, from scripts/super-limits.toml (#6079): `fuzz --daily` sizes each shard
        from the pool, so the job states no seed count, and its shards and minutes are the file's."""
        job = self.job("rust-fuzz-full")
        limits = tomllib.loads((REPO_ROOT / "scripts" / "super-limits.toml").read_text())
        shards = ", ".join(str(k) for k in range(1, limits["shards"]["fuzz"] + 1))
        self.assertIn(f"        shard: [{shards}]\n", job)
        self.assertIn(f"    timeout-minutes: {limits['minutes']['fuzz']}\n", job)
        self.assertIn(f'fuzz --daily "$SHARD" --minutes {limits["minutes"]["fuzz"]} | tee -a "$GITHUB_OUTPUT"', job)
        self.assertNotIn("FUZZ_SEEDS", job)
        self.assertIn("fuzz --daily", self.super)
        # The three waves, as super.yml's `fuzz` plays them.
        for wave in ('fuzz --from "$FROM" --seeds "$SEEDS" |', 'fuzz --from "$FROM" --seeds "$SEEDS" --handicap |',
                     'fuzz --duos --from "$FROM" --seeds "$SEEDS" |'):
            self.assertIn(wave, job)
            self.assertIn(wave, self.super)

    def test_the_base_scopes_the_fuzz_once_it_declares_the_line(self):
        """#2986: the pull request's own ci-scope.sh is asked only while the base's has no such line."""
        job = self.job("rust-fuzz-full")
        base = job.index('git show "$BASE:scripts/ci-scope.sh"')
        own = job.index('sh scripts/ci-scope.sh "$BASE" "$HEAD"')
        self.assertLess(base, own)
        self.assertIn("grep -qw fuzz_full", job[base:own])

    def test_the_base_scopes_the_probe_once_it_declares_the_line(self):
        job = self.job("rust-pool-probe")
        base = job.index('git show "$BASE:scripts/ci-scope.sh"')
        own = job.index('sh scripts/ci-scope.sh "$BASE" "$HEAD"')
        self.assertLess(base, own)
        self.assertIn("grep -qw pool_probe", job[base:own])

    def test_the_probe_job_runs_its_shard_at_the_daily_probes_flags(self):
        """#6114: each shard runs scripts/pool-probe.sh --shard, whose cards flags are the feature and
        the opt-levels crates/tools/tests/pool_probe.rs's cards leg builds with (`PROBE_FLAGS` and, since
        jackioh-cards isn't in `TEST_PROFILE_PACKAGES`, `CARDS_LIB_OPT_LEVELS`)."""
        job = self.job("rust-pool-probe")
        self.assertIn("    name: rust (pool probe, cards ${{ matrix.shard }}/${{ strategy.job-total }})\n", job)
        self.assertIn("        shard: ${{ fromJSON(needs.changes.outputs.probe_cards_shards) }}\n", job)
        self.assertIn('sh scripts/pool-probe.sh --shard "$SHARD"', job)
        script = (REPO_ROOT / "scripts" / "pool-probe.sh").read_text(encoding="utf-8")
        cards = re.search(r'^CARDS="([^"]+)"$', script, re.M).group(1).split()
        probe = (REPO_ROOT / "crates" / "tools" / "tests" / "pool_probe.rs").read_text(encoding="utf-8")
        words = []
        for name in ("PROBE_FLAGS", "CARDS_LIB_OPT_LEVELS"):
            flags = re.search(rf"const {name}: &\[&str\] = &\[(.*?)\];", probe, re.S).group(1)
            words += re.findall(r'"([^"]+)"', flags)
        held_back = re.search(r"const TEST_PROFILE_PACKAGES: &\[&str\] = &\[(.*?)\];", probe, re.S).group(1)
        self.assertNotIn('"jackioh-cards"', held_back)
        for flag in ("--features", "--config"):
            held = [words[i + 1] for i, word in enumerate(words) if word == flag]
            self.assertTrue(held, flag)
            self.assertEqual(held, [cards[i + 1] for i, word in enumerate(cards) if word == flag], flag)
        self.assertEqual(cards[:2], ["-p", "jackioh-cards"])

    def test_the_daily_tests_job_runs_the_script_on_the_pull_requests_diff(self):
        job = self.job("rust-daily")
        self.assertIn('python3 .github/ci/daily_tests.py "$BASE" "$HEAD" "$PART"', job)
        self.assertIn("fetch-depth: 0", job)

    def test_the_daily_tests_job_is_one_job_per_part_the_scope_left_in(self):
        """#6182, in #6084's shape: the parts come from the `changes` job's matrix, an empty one starts no
        job, and each part names its job, its failures and its cache."""
        job = self.job("rust-daily")
        self.assertIn("    name: rust (daily tests, ${{ matrix.part }})\n", job)
        self.assertRegex(job, r"\n    if: \$\{\{ .*needs\.changes\.outputs\.daily_tests_parts != '\[\]' \}\}\n")
        self.assertIn("        include: ${{ fromJSON(needs.changes.outputs.daily_tests_parts) }}\n", job)
        self.assertIn("      daily_tests_parts: ${{ steps.matrix.outputs.daily_tests_parts }}\n", self.ci)
        self.assertIn("      fail-fast: false\n", job)
        self.assertIn("          PART: ${{ matrix.part }}\n", job)
        self.assertIn("          job: rust (daily tests, ${{ matrix.part }})\n", job)
        self.assertIn("          cache-key: daily-tests-${{ matrix.part }}\n", job)

    def test_a_new_spec_runs_three_times(self):
        job = self.job("e2e-new")
        self.assertIn("        run: [1, 2, 3]\n", job)
        self.assertIn("node scripts/shard-specs.mjs --new)", job)
        self.assertIn("node scripts/shard-specs.mjs --component-new)", job)
        self.assertIn("specs: new", job)
        action = (REPO_ROOT / ".github/actions/e2e-shard/action.yml").read_text(encoding="utf-8")
        self.assertIn("new) list=(--new) ;;", action)
        # Cypress plays every spec on an empty `--spec`.
        self.assertIn('if [ -z "$specs" ]; then echo "::error::no spec to play"; exit 1; fi', action)

    def test_the_summaries_read_them_on_a_pull_request(self):
        rust = self.job("rust")
        self.assertRegex(rust, r"needs: \[.*rust-fuzz-full, rust-daily.*\]")
        self.assertIn('if [ "$FUZZ_FULL_SCOPE" = false ]; then test "$FUZZ_FULL" = skipped; '
                      'else test "$FUZZ_FULL" = success; fi', rust)
        self.assertIn('if [ "$DAILY_SCOPE" = false ]; then test "$DAILY" = skipped; else test "$DAILY" = success; fi',
                      rust)
        self.assertRegex(rust, r"needs: \[.*rust-daily, rust-pool-probe.*\]")
        self.assertIn('if [ "$PROBE_SCOPE" = false ]; then test "$PROBE" = skipped; else test "$PROBE" = success; fi',
                      rust)
        e2e = self.job("e2e-smoke")
        self.assertRegex(e2e, r"needs: \[.*e2e-new\]")
        self.assertIn('if [ "$NEW_SCOPE" = false ]; then test "$NEW" = skipped; else test "$NEW" = success; fi', e2e)


if __name__ == "__main__":
    unittest.main()
