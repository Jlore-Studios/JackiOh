"""The gather ledger (#6019, #6020; R6019000, R6020000): a part of gather.yml counts the games it
played, kept and lost to the deadline; one job writes a line a part to `gather/<YYYY-MM>.jsonl` on the
data branch; the filing adds a line a batch a database folded, and files no day while a part the
ledger says kept games is not among the artifacts. The steps run here against stand-ins for `gh` and
`jackioh-server` and a bare repository for the data branch (workflow_steps.py)."""

from __future__ import annotations

import datetime
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from tests.workflow_steps import REPO_ROOT, Runner, step_script, workflow, workflow_env

sys.path.insert(0, str(REPO_ROOT / ".github" / "ci"))
import gather_ledger  # noqa: E402

GATHER = workflow("gather.yml")
FILING = workflow("gather-production.yml")
COUNT = step_script(GATHER, "count the part's games")
WRITE_PARTS = step_script(GATHER, "write a line a part")
FILE_DAYS = step_script(FILING, "file each finished gather day the databases have not taken")
HAND_OVER = step_script(FILING, "hand the folded batches to the ledger")
WRITE_BATCHES = step_script(FILING, "write a line a batch")
DATA = REPO_ROOT / ".github" / "ci" / "pipeline_data.py"
TODAY = datetime.datetime.now(datetime.timezone.utc).date()
YESTERDAY = (TODAY - datetime.timedelta(days=1)).isoformat()

#: The importer's line for a batch it folded, and for one a database holds already.
FOLDED = "stats:import: read {n} records, folded {n} into the totals, left out 0 already imported (batch {batch})"
AGAIN = "stats:import: read {n} records; this file (batch {batch}) was imported before, so nothing was folded"

#: `jackioh-server stats-import --totals-only --batch-name <name> [--newest-major-only] <file>`: folds
#: every record, or says the batch was filed before when STUB_AGAIN is set. Each call is kept.
SERVER = '''#!/usr/bin/env python3
import os, sys
name, file = sys.argv[4], sys.argv[-1]
n = sum(1 for _ in open(file))
with open(os.environ["STUB_SERVER_CALLS"], "a") as calls:
    calls.write(f"{os.environ['DATABASE_URL']} {name} {n}\\n")
batch = "b" + name.replace(":", "")
if os.environ.get("STUB_AGAIN"):
    print(f"stats:import: read {n} records; this file (batch {batch}) was imported before, so nothing was folded")
else:
    print(f"stats:import: read {n} records, folded {n} into the totals, left out 0 already imported (batch {batch})")
'''

#: The same server with `stats-fold --dir <dir> --batch-name <name> [--newest-major-only] <file>` too
#: (R8150002); each call is kept as `<command> <database or directory> <name> <flag or -> <records>`.
FOLD_SERVER = '''#!/usr/bin/env python3
import os, sys
args = sys.argv[1:]
file = args[-1]
n = sum(1 for _ in open(file))
flag = "--newest-major-only" if "--newest-major-only" in args else "-"
name = args[args.index("--batch-name") + 1]
where = args[args.index("--dir") + 1] if args[0] == "stats-fold" else os.environ["DATABASE_URL"]
with open(os.environ["STUB_SERVER_CALLS"], "a") as calls:
    calls.write(f"{args[0]} {where} {name} {flag} {n}\\n")
word = "folded" if args[0] == "stats-fold" else "imported"
command = "fold" if args[0] == "stats-fold" else "import"
batch = "b" + name.replace(":", "")
print(f"stats:{command}: read {n} records, folded {n} into the totals, left out 0 already {word} (batch {batch})")
'''

#: `gh api … runs` answers the gather runs (STUB_RUNS, as the step's --jq leaves them), `gh run
#: download <id> … -D <dir>` copies the run's artifacts from STUB_ARTIFACTS/<id>, or fails without them.
GH = '''#!/usr/bin/env python3
import os, shutil, sys
args = sys.argv[1:]
if args[0] == "api":
    sys.stdout.write(os.environ["STUB_RUNS"])
elif args[:2] == ["run", "download"]:
    source = os.path.join(os.environ["STUB_ARTIFACTS"], args[2])
    if not os.path.isdir(source):
        sys.exit(1)
    shutil.copytree(source, args[args.index("-D") + 1])
else:
    sys.stderr.write("unexpected gh " + " ".join(args) + "\\n")
    sys.exit(2)
'''


def part_line(**fields):
    line = {"kind": "part", "day": YESTERDAY, "run": "900", "number": 41, "attempt": 1, "part": 1,
            "version": "v0.9.1", "played": 120, "kept": 100, "discarded": 18, "unrecorded": 2, "files": 2,
            "seconds": 18000}
    return {**line, **fields}


def records(folder, name, count, version="v0.9.1"):
    Path(folder).mkdir(parents=True, exist_ok=True)
    text = "".join(json.dumps({"id": f"dev:{version}:gather:{name}:{n}", "patch": version}) + "\n" for n in range(count))
    (Path(folder) / f"{name}.jsonl").write_text(text, encoding="utf-8")


class LedgerReadingTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="gather-ledger-")
        self.days = Path(self.dir.name)

    def tearDown(self):
        self.dir.cleanup()

    def test_a_day_whose_parts_all_hold_their_games_misses_nothing(self):
        records(self.days / "900" / "gather-41-1", "a", 60)
        records(self.days / "900" / "gather-41-1", "b", 40)
        self.assertEqual(gather_ledger.missing([part_line()], YESTERDAY, self.days), [])

    def test_a_part_whose_artifact_is_gone_or_short_is_named_with_its_version(self):
        records(self.days / "900" / "gather-41-2", "a", 30)
        ledger = [part_line(), part_line(part=2, kept=50), part_line(part=3, kept=0)]
        self.assertEqual(gather_ledger.missing(ledger, YESTERDAY, self.days), [
            "version v0.9.1, run 41 part 1: the ledger has 100 games kept and its artifact holds 0",
            "version v0.9.1, run 41 part 2: the ledger has 50 games kept and its artifact holds 30",
        ])

    def test_another_days_parts_and_a_filings_lines_are_not_this_days(self):
        ledger = [part_line(day="2026-01-01"), {"kind": "filing", "day": YESTERDAY, "version": "v0.9.1"}]
        self.assertEqual(gather_ledger.missing(ledger, YESTERDAY, self.days), [])

    def test_a_part_played_twice_is_read_by_its_last_attempt(self):
        records(self.days / "900" / "gather-41-1", "a", 80)
        ledger = [part_line(attempt=2, kept=80), part_line(attempt=1, kept=100)]
        self.assertEqual(gather_ledger.missing(ledger, YESTERDAY, self.days), [])
        # A rerun on a later day moved the part there: this day no longer expects it.
        moved = [part_line(), part_line(attempt=2, day=TODAY.isoformat())]
        self.assertEqual(gather_ledger.missing(moved, YESTERDAY, self.days / "none"), [])

    def test_a_folded_batch_is_a_line_and_one_filed_before_is_none(self):
        output = "\n".join([
            f"gather day {YESTERDAY}, version v0.9.1 into staging's: " + FOLDED.format(n=4200, batch="ab12"),
            f"gather day {YESTERDAY}, version v0.9.2 into staging's: " + AGAIN.format(n=10, batch="cd34"),
            # A line the importer logged before its answer does not hide it.
            f"gather day {YESTERDAY}, version v0.9.3 into staging's: warning: slow connection",
            "stats:import: read 7 records, folded 5 into the totals, left out 2 already imported (batch ef56)",
        ])
        self.assertEqual(gather_ledger.filed(output, 77), [
            {"kind": "filing", "day": YESTERDAY, "version": "v0.9.1", "site": "staging", "batch": "ab12",
             "read": 4200, "folded": 4200, "left_out": 0, "filing_run": "77"},
            {"kind": "filing", "day": YESTERDAY, "version": "v0.9.3", "site": "staging", "batch": "ef56",
             "read": 7, "folded": 5, "left_out": 2, "filing_run": "77"},
        ])
        self.assertEqual(gather_ledger.filed(f"gather day {YESTERDAY}: no records\n", 77), [])

    def test_file_day_sh_prints_what_the_ledger_reads(self):
        server = self.days / "server"
        server.write_text(SERVER, encoding="utf-8")
        server.chmod(server.stat().st_mode | stat.S_IXUSR)
        records(self.days / "day" / "900" / "gather-41-1", "a", 3)
        records(self.days / "day" / "900" / "gather-41-2", "b", 2, version="v0.9.2")
        out = subprocess.run(
            ["sh", str(REPO_ROOT / "training" / "file-day.sh"), str(server), YESTERDAY, str(self.days / "day")],
            capture_output=True, text=True, check=True,
            env={**os.environ, "STATS_IMPORT_DATABASE_URL": "", "PRODUCTION_STATS_IMPORT_DATABASE_URL": "production",
                 "STUB_SERVER_CALLS": str(self.days / "calls")}).stdout
        self.assertEqual(
            [(line["version"], line["site"], line["folded"], line["batch"]) for line in gather_ledger.filed(out, 1)],
            [("v0.9.1", "production", 3, f"bgather-day{YESTERDAY}v0.9.1"), ("v0.9.2", "production", 2, f"bgather-day{YESTERDAY}v0.9.2")])


    def test_a_batch_folded_into_a_sites_files_is_a_line_too(self):
        # R8150002: `stats-fold` prints stats-import's line under its own name.
        output = (f"gather day {YESTERDAY}, version v0.9.1 into production's: "
                  "stats:fold: read 9 records, folded 8 into the totals, left out 1 already folded (batch aa11)\n"
                  f"gather day {YESTERDAY}, version v0.9.2 into production's: "
                  "stats:fold: read 4 records; this file (batch bb22) was folded before, so nothing was folded\n")
        self.assertEqual(gather_ledger.filed(output, 5), [
            {"kind": "filing", "day": YESTERDAY, "version": "v0.9.1", "site": "production", "batch": "aa11",
             "read": 9, "folded": 8, "left_out": 1, "filing_run": "5"},
        ])

    def test_file_day_sh_folds_into_a_seeded_directory_and_leaves_that_database_alone(self):
        # R8150002: a seeded directory takes the day with `stats-fold`; one with no index passes to the database.
        server = self.days / "server"
        server.write_text(FOLD_SERVER, encoding="utf-8")
        server.chmod(server.stat().st_mode | stat.S_IXUSR)
        records(self.days / "day" / "900" / "gather-41-1", "a", 3)
        seeded = self.days / "production-stats"
        seeded.mkdir()
        (seeded / "index.json").write_text("{}", encoding="utf-8")
        unseeded = self.days / "staging-stats"
        unseeded.mkdir()
        out = subprocess.run(
            ["sh", str(REPO_ROOT / "training" / "file-day.sh"), str(server), YESTERDAY, str(self.days / "day")],
            capture_output=True, text=True, check=True,
            env={**os.environ, "STATS_IMPORT_DATABASE_URL": "staging", "PRODUCTION_STATS_IMPORT_DATABASE_URL": "production",
                 "STATS_DIR": str(unseeded), "PRODUCTION_STATS_DIR": str(seeded),
                 "STUB_SERVER_CALLS": str(self.days / "calls")}).stdout
        calls = (self.days / "calls").read_text(encoding="utf-8").splitlines()
        self.assertEqual(calls, [
            f"stats-import staging gather-day:{YESTERDAY}:v0.9.1 --newest-major-only 3",
            f"stats-fold {seeded} gather-day:{YESTERDAY}:v0.9.1 - 3",
        ])
        self.assertEqual([(line["site"], line["folded"]) for line in gather_ledger.filed(out, 1)],
                         [("staging", 3), ("production", 3)])


class Lane(unittest.TestCase):
    def setUp(self):
        self.runner = Runner()
        self.remote = self.runner.data_branch()

    def tearDown(self):
        self.runner.close()

    def ledger(self, month=YESTERDAY[:7]):
        result = subprocess.run([sys.executable, str(DATA), "read", f"gather/{month}.jsonl"], capture_output=True, text=True,
                                env={"PATH": "/usr/bin:/bin:/usr/local/bin", "PIPELINE_DATA_REMOTE": self.remote})
        return [json.loads(line) for line in result.stdout.splitlines()]

    def seed(self, lines, month=YESTERDAY[:7]):
        subprocess.run([sys.executable, str(DATA), "lines", f"gather/{month}.jsonl"], check=True, capture_output=True,
                       input="".join(json.dumps(line) + "\n" for line in lines), text=True,
                       env={"PATH": "/usr/bin:/bin:/usr/local/bin", "PIPELINE_DATA_REMOTE": self.remote})


class PartTests(Lane):
    def count(self, played, files, part=3):
        """The count step after a part whose tool listed `played` (game, record or none) and wrote
        `files` (name, records)."""
        work = self.runner.temp / "part"
        shutil.rmtree(work, ignore_errors=True)
        for name, count in files:
            records(work, name, count)
        work.mkdir(exist_ok=True)
        (self.runner.temp / "played").write_text("".join(f"{n} {kept}\n" for n, kept in played), encoding="utf-8")
        env = {**workflow_env(GATHER), "DIR": str(work), "PATCH": "v0.9.1", "PART": str(part), "NUMBER": "41",
               "RUN_ID": "900", "ATTEMPT": "1",
               "STARTED": str(int(datetime.datetime.now(datetime.timezone.utc).timestamp()) - 18000)}
        code, out, summary = self.runner.run(COUNT, env)
        self.assertEqual(code, 0, out)
        return json.loads((self.runner.temp / "figures" / f"part-{part}.json").read_text()), summary

    def test_a_part_says_what_it_played_kept_and_lost_to_the_deadline(self):
        played = [(n, "none" if n in (7, 130) else "record") for n in range(1, 131)]
        figures, summary = self.count(played, [("gather-v0.9.1-1", 49), ("gather-v0.9.1-51", 50)])
        seconds = figures.pop("seconds")
        self.assertTrue(18000 <= seconds < 18060, seconds)
        self.assertEqual(figures, {"kind": "part", "run": "900", "number": 41, "attempt": 1, "part": 3, "version": "v0.9.1",
                                   "played": 130, "kept": 99, "discarded": 29, "unrecorded": 2, "files": 2})
        self.assertIn("130 games played: 99 kept in 2 files, 29 discarded at the deadline (22.3%), 2 ended with no record.",
                      summary)

    def test_a_part_that_played_nothing_still_leaves_its_figures(self):
        (self.runner.temp / "played").unlink(missing_ok=True)
        figures, summary = self.count([], [])
        self.assertEqual((figures["played"], figures["kept"], figures["discarded"], figures["files"]), (0, 0, 0, 0))
        self.assertIn("0 games played: 0 kept in 0 files, 0 discarded at the deadline (0.0%)", summary)

    def test_the_parts_lines_go_to_the_month_of_the_runs_day_once(self):
        self.runner.stub("gh", f"#!/bin/sh\necho {YESTERDAY}\n")
        figures = self.runner.temp / "figures"
        figures.mkdir()
        for part in (1, 2):
            line = part_line(part=part)
            del line["day"]
            (figures / f"part-{part}.json").write_text(json.dumps(line) + "\n", encoding="utf-8")
        env = {"RUN_ID": "900", "PIPELINE_DATA_REMOTE": self.remote}
        code, out, summary = self.runner.run(WRITE_PARTS, env)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.ledger(), [part_line(part=1), part_line(part=2)])
        self.assertIn(f"2 parts of {YESTERDAY} written to the gather ledger", summary)
        # The job run again writes nothing twice.
        self.assertEqual(self.runner.run(WRITE_PARTS, env)[0], 0)
        self.assertEqual(len(self.ledger()), 2)

    def test_a_run_whose_parts_left_no_figures_writes_nothing(self):
        code, out, _ = self.runner.run(WRITE_PARTS, {"RUN_ID": "900", "PIPELINE_DATA_REMOTE": self.remote})
        self.assertEqual(code, 0, out)
        self.assertIn("::warning::no part left its figures", out)
        self.assertEqual(self.ledger(), [])


class FilingTests(Lane):
    def setUp(self):
        super().setUp()
        self.runner.stub("gh", GH)
        self.artifacts = self.runner.root / "artifacts"
        self.calls = self.runner.root / "server-calls"
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=REPO_ROOT, capture_output=True, text=True, check=True).stdout.strip()
        self.runs = f"900 41 {head} completed {YESTERDAY}\n"
        for site in ("staging", "production"):
            scripts = self.runner.temp / site / "training"
            scripts.mkdir(parents=True)
            shutil.copy(REPO_ROOT / "training" / "file-day.sh", scripts / "file-day.sh")
            server = self.runner.temp / f"{site}-server"
            server.write_text(SERVER, encoding="utf-8")
            server.chmod(server.stat().st_mode | stat.S_IXUSR)

    def file(self, **env):
        for leftover in ("gather-days", "warnings", "filed.jsonl"):
            path = self.runner.temp / leftover
            shutil.rmtree(path, ignore_errors=True) if path.is_dir() else path.unlink(missing_ok=True)
        base = {**workflow_env(FILING), "STATS_IMPORT_DATABASE_URL": "staging", "PRODUCTION_STATS_IMPORT_DATABASE_URL": "production",
                "SHORT_DAYS": "", "GITHUB_RUN_ID": "77", "STUB_RUNS": self.runs, "STUB_ARTIFACTS": str(self.artifacts),
                "STUB_SERVER_CALLS": str(self.calls), "PIPELINE_DATA_REMOTE": self.remote, **env}
        code, out, summary = self.runner.run(FILE_DAYS, base)
        warnings = self.runner.temp / "warnings"
        filed = self.runner.temp / "filed.jsonl"
        return code, out, summary, (warnings.read_text() if warnings.exists() else ""), \
            ([json.loads(line) for line in filed.read_text().splitlines()] if filed.exists() else [])

    def server_calls(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    def test_a_day_whose_parts_are_all_there_is_filed_and_each_batch_is_a_line(self):
        records(self.artifacts / "900" / "gather-41-1", "a", 100)
        records(self.artifacts / "900" / "gather-41-2", "b", 40)
        self.seed([part_line(), part_line(part=2, kept=40)])
        code, out, summary, warnings, filed = self.file()
        self.assertEqual((code, warnings), (0, ""), out)
        batch = f"gather-day:{YESTERDAY}:v0.9.1"
        self.assertEqual(self.server_calls(), [f"staging {batch} 140", f"production {batch} 140"])
        self.assertEqual(filed, [
            {"kind": "filing", "day": YESTERDAY, "version": "v0.9.1", "site": site, "batch": "b" + batch.replace(":", ""),
             "read": 140, "folded": 140, "left_out": 0, "filing_run": "77"} for site in ("staging", "production")])
        # The lines reach the ledger through the job that may write it, in the month of their day.
        handed = self.runner.run(HAND_OVER, {})
        self.assertEqual(handed[0], 0, handed[1])
        output = (self.runner.temp / "output").read_text()
        lines = re.search(r"lines<<(\w+)\n(.*)\n\1\n", output, re.S).group(2)
        code, out, _ = self.runner.run(WRITE_BATCHES, {"LINES": lines, "PIPELINE_DATA_REMOTE": self.remote})
        self.assertEqual(code, 0, out)
        self.assertEqual([line for line in self.ledger() if line["kind"] == "filing"], filed)

    def test_a_day_filed_before_adds_no_line(self):
        records(self.artifacts / "900" / "gather-41-1", "a", 100)
        code, out, _, _, filed = self.file(STUB_AGAIN="1")
        self.assertEqual((code, filed), (0, []), out)
        self.assertEqual(self.runner.run(HAND_OVER, {})[0], 0)
        self.assertFalse((self.runner.temp / "output").exists())

    def test_a_part_the_ledger_names_and_the_artifacts_lack_stops_its_day_and_is_named(self):
        # Part 2's artifact was deleted: the ledger says it kept 40 games.
        records(self.artifacts / "900" / "gather-41-1", "a", 100)
        self.seed([part_line(), part_line(part=2, kept=40)])
        code, out, summary, warnings, filed = self.file()
        self.assertEqual(code, 1, out)
        self.assertEqual(self.server_calls(), [])
        self.assertEqual(filed, [])
        self.assertIn(f"gather day {YESTERDAY} was not filed, since games the ledger names are not among the artifacts: "
                      "version v0.9.1, run 41 part 2: the ledger has 40 games kept and its artifact holds 0", warnings)
        self.assertIn(f"- day {YESTERDAY}: not filed", summary)

    def test_a_run_whose_artifacts_cannot_be_had_stops_its_day_too(self):
        self.seed([part_line()])
        code, out, _, warnings, _ = self.file()
        self.assertEqual(code, 1, out)
        self.assertEqual(self.server_calls(), [])
        self.assertIn("run 41 part 1: the ledger has 100 games kept and its artifact holds 0", warnings)

    def test_a_person_files_a_short_day_as_it_is(self):
        records(self.artifacts / "900" / "gather-41-1", "a", 100)
        self.seed([part_line(), part_line(part=2, kept=40)])
        code, out, summary, warnings, filed = self.file(SHORT_DAYS=f"2026-01-01 {YESTERDAY}")
        self.assertEqual((code, warnings), (0, ""), out)
        self.assertEqual(len(self.server_calls()), 2)
        self.assertEqual([line["folded"] for line in filed], [100, 100])
        self.assertIn(f"- day {YESTERDAY}: filed as it is (short_days), though 1 parts are short of the ledger", summary)

    def test_a_day_with_no_line_in_the_ledger_is_filed_as_before(self):
        records(self.artifacts / "900" / "gather-41-1", "a", 5)
        code, out, _, warnings, filed = self.file()
        self.assertEqual((code, warnings, len(filed)), (0, "", 2), out)


class WorkflowTests(unittest.TestCase):
    def test_a_file_holds_fifty_games_and_the_tool_lists_each_game_it_finishes(self):
        self.assertEqual(workflow_env(GATHER)["GATHER_FILE_GAMES"], "50")
        play = step_script(GATHER, "play (cargo jackioh stats --series gather)")
        self.assertIn('--played "$RUNNER_TEMP/played"', play)
        self.assertIn("if: ${{ always() && steps.play.outputs.dir != '' }}", GATHER.split("- name: count the part's games")[1][:120])

    def test_only_the_ledger_jobs_may_write_the_repository(self):
        # R8150002: the filing's `stats` job writes the sites' statistics files back, held to the same.
        for text, writers in ((GATHER, ("ledger",)), (FILING, ("ledger", "stats"))):
            self.assertEqual(len(re.findall(r"(?m)^      contents: write$", text)), len(writers))
            self.assertIsNone(re.search(r"(?m)^  contents: write$", text))
            for name in writers:
                job = re.split(r"(?m)^  [a-z]+:\n", text.split(f"\n  {name}:\n")[1])[0]
                self.assertIn("      contents: write\n", job.split("    steps:\n")[0])
                # It runs main's script or git alone: no build, no site's script and no database's address.
                for word in ("cargo", "file-day.sh", "DATABASE_URL"):
                    self.assertNotIn(word, job)

    def test_the_filing_reads_no_database_for_the_ledger(self):
        for script in (REPO_ROOT / ".github" / "ci" / "gather_ledger.py", DATA):
            text = script.read_text(encoding="utf-8")
            for word in ("psql", "DATABASE_URL", "supabase"):
                self.assertNotIn(word, text, script.name)

    def test_a_failed_ledger_write_reaches_a_person(self):
        self.assertRegex(GATHER, r"    if: \$\{\{ vars\.RELEASE_LINE_OWNER != 'false' && \(failure\(\)\) \}\}\n"
                                 r"    name: [^\n]+\n    needs: \[gather, ledger\]\n")
        self.assertIn('sh training/gather-alert.sh "$GATHER_LEDGER_TITLE"', FILING)


if __name__ == "__main__":
    unittest.main()
