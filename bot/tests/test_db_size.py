"""db-size.yml (#6009, R6009000): each site's size becomes a row of the data branch, the egress and
Disk IO figures a person gives a dispatch are recorded and held to 80% of their budgets, and one issue
asks for the monthly check when the figures are a month old. The steps run here against stand-ins for
`psql` and `gh` and a bare repository for the data branch (workflow_steps.py)."""

from __future__ import annotations

import datetime
import json
import re
import subprocess
import sys
import unittest

from tests.workflow_steps import REPO_ROOT, Runner, step_script, workflow, workflow_env

TEXT = workflow("db-size.yml")
ENV = workflow_env(TEXT)
MEASURE = step_script(TEXT, "measure the database, and open an issue when it is near the cap")
RECORD = step_script(TEXT, "record the day's size on the data branch")
USAGE = step_script(TEXT, "record the month's figures, warn near either budget, and ask for the check when it is due")
SCRIPT = REPO_ROOT / ".github" / "ci" / "pipeline_data.py"
TODAY = datetime.datetime.now(datetime.timezone.utc).date()

#: `psql … -c <query>`: the size query answers STUB_BYTES, the tables query one row.
PSQL = '''#!/usr/bin/env python3
import os, sys
query = sys.argv[-1]
print(os.environ["STUB_BYTES"] if "pg_database_size" in query else "| public.card_totals | 2500 MB |")
'''


class Site(unittest.TestCase):
    def setUp(self):
        self.runner = Runner()
        self.runner.stub("psql", PSQL)
        self.remote = self.runner.data_branch()
        self.sites("", "")

    def sites(self, production, staging):
        """The sites' settings: which database kind each is on, in the file's order."""
        self.settings = self.runner.root / "wrangler.jsonc"
        self.settings.write_text(f'"DATABASE_KIND": "{production}",\n"DATABASE_KIND": "{staging}",\n')

    def tearDown(self):
        self.runner.close()

    def data(self):
        result = subprocess.run([sys.executable, str(SCRIPT), "read", "hosts/usage.json"], capture_output=True,
                                text=True, env={"PATH": "/usr/bin:/bin:/usr/local/bin", "PIPELINE_DATA_REMOTE": self.remote})
        return json.loads(result.stdout or "[]")


class SizeTests(Site):
    def measure(self, megabytes, site="staging", **env):
        base = {**ENV, "SITE": site, "SECRET": "STATS_IMPORT_DATABASE_URL", "DATABASE_URL": "postgres://stub",
                "STUB_BYTES": str(megabytes * 1048576), "TEST_ALERT_PERCENT": "", "PIPELINE_DATA_REMOTE": self.remote,
                "SITES": str(self.settings), **env}
        measured = self.runner.run(MEASURE, base)
        recorded = self.runner.run(RECORD, base)
        return measured, recorded

    def test_the_days_size_is_a_row_of_the_data_branch_and_a_second_run_changes_it_in_place(self):
        (code, out, summary), (recorded, record_out, _) = self.measure(2544)
        self.assertEqual((code, recorded), (0, 0), out + record_out)
        self.assertIn("staging's database holds 2544 MB of 8192 MB (31%); the alert is at 90%", summary)
        self.measure(2857, site="production")
        self.measure(2550)
        self.assertEqual(self.data(), [{"day": TODAY.isoformat(), "site": "production", "database_mb": 2857},
                                       {"day": TODAY.isoformat(), "site": "staging", "database_mb": 2550}])
        self.assertEqual(self.runner.created(), [])

    def test_a_database_near_its_cap_opens_its_issue_once_and_is_still_recorded(self):
        for _ in range(2):
            (code, out, _), (recorded, _, _) = self.measure(7400)
            self.assertEqual((code, recorded), (0, 0), out)
        (issue,) = self.runner.created()
        self.assertEqual(issue["title"], "Supabase: staging's database is over 90% of its 8192 MB plan")
        self.assertIn("| public.card_totals | 2500 MB |", issue["body"])
        self.assertEqual(self.data()[0]["database_mb"], 7400)

    def test_a_dispatch_with_a_low_test_threshold_opens_its_issue_once(self):
        for _ in range(2):
            (code, out, _), _ = self.measure(2544, TEST_ALERT_PERCENT="10")
            self.assertEqual(code, 0, out)
        self.assertEqual([issue["title"] for issue in self.runner.created()],
                         ["Supabase: staging's database is over 10% of its 8192 MB plan"])

    def test_a_site_on_amplify_has_no_database_here_and_the_other_is_still_measured(self):
        self.sites("", "amplify")
        (code, out, _), _ = self.measure(7400)
        self.assertEqual(code, 0, out)
        self.assertIn("::notice::staging is on AWS Amplify", out)
        self.assertEqual((self.data(), self.runner.created()), ([], []))
        (code, out, _), _ = self.measure(2544, site="production")
        self.assertEqual((code, len(self.data())), (0, 1), out)

    def test_a_site_whose_secret_is_unset_is_skipped_and_records_nothing(self):
        (code, out, _), (recorded, record_out, _) = self.measure(1, DATABASE_URL="")
        self.assertEqual((code, recorded), (0, 0))
        self.assertIn("::notice::STATS_IMPORT_DATABASE_URL is not set", out)
        self.assertIn("nothing is recorded", record_out)
        self.assertEqual(self.data(), [])


class SettingsTests(unittest.TestCase):
    def test_the_sites_settings_name_production_first_and_staging_second(self):
        text = (REPO_ROOT / ENV["SITES"]).read_text(encoding="utf-8")
        kinds = [match.start() for match in re.finditer(r'"DATABASE_KIND": "[a-z]*"', text)]
        self.assertEqual(len(kinds), 2)
        self.assertTrue(kinds[0] < text.index('"staging": {') < kinds[1])


class UsageTests(Site):
    def usage(self, egress="", production="", staging="", **env):
        return self.runner.run(USAGE, {**ENV, "EGRESS_GB": egress, "PRODUCTION_DISK_IO": production,
                                       "STAGING_DISK_IO": staging, "TEST_ALERT_PERCENT": "",
                                       "PIPELINE_DATA_REMOTE": self.remote, "SITES": str(self.settings), **env})

    def seed(self, rows):
        subprocess.run([sys.executable, str(SCRIPT), "rows", "hosts/usage.json"], input=json.dumps(rows), text=True,
                       check=True, capture_output=True,
                       env={"PATH": "/usr/bin:/bin:/usr/local/bin", "PIPELINE_DATA_REMOTE": self.remote})

    def test_the_budgets_are_the_plans_and_the_alert_is_at_eighty_percent(self):
        self.assertEqual((ENV["EGRESS_CAP_GB"], ENV["USAGE_ALERT_PERCENT"], ENV["CHECK_EVERY_DAYS"]), ("250", "80", "31"))

    def test_a_persons_figures_are_recorded_and_under_the_alert_open_nothing(self):
        code, out, summary = self.usage(egress="120.5", production="35", staging="79.9")
        self.assertEqual(code, 0, out)
        self.assertIn("the organization's egress is 120.5 GB of 250 GB this billing period (48%); the alert is at 80%", summary)
        self.assertIn("staging's Disk IO budget was 79.9% consumed", summary)
        self.assertIn(f"last given on {TODAY}, 0 day(s) ago", summary)
        self.assertEqual(self.runner.created(), [])
        self.assertEqual(self.data(), [
            {"day": TODAY.isoformat(), "site": "organization", "egress_gb": 120.5},
            {"day": TODAY.isoformat(), "site": "production", "disk_io_percent": 35},
            {"day": TODAY.isoformat(), "site": "staging", "disk_io_percent": 79.9}])

    def test_eighty_percent_of_either_budget_opens_its_issue_once(self):
        for _ in range(2):
            code, out, _ = self.usage(egress="200", production="80", staging="12")
            self.assertEqual(code, 0, out)
        self.assertEqual([issue["title"] for issue in self.runner.created()], [
            "Supabase: the organization's egress is over 80% of its 250 GB plan",
            "Supabase: production's Disk IO budget is over 80% consumed"])
        self.assertTrue(all(issue["label"] == "human" for issue in self.runner.created()))
        self.assertIn("**200 GB of the 250 GB", self.runner.created()[0]["body"])

    def test_a_dispatch_with_a_low_test_threshold_opens_its_issue_once(self):
        for _ in range(2):
            code, out, _ = self.usage(egress="30", TEST_ALERT_PERCENT="10")
            self.assertEqual(code, 0, out)
        self.assertEqual([issue["title"] for issue in self.runner.created()],
                         ["Supabase: the organization's egress is over 10% of its 250 GB plan"])

    def test_no_check_is_due_once_both_sites_are_on_amplify(self):
        self.sites("amplify", "amplify")
        code, out, _ = self.usage()
        self.assertEqual((code, self.runner.created()), (0, []), out)

    def test_with_no_figure_ever_given_it_asks_for_the_check_once(self):
        for _ in range(2):
            code, out, summary = self.usage()
            self.assertEqual(code, 0, out)
        self.assertIn("no egress or Disk IO figure has been given yet", summary)
        (issue,) = self.runner.created()
        self.assertEqual(issue["title"], "Supabase: the monthly egress and Disk IO check is due")
        self.assertIn("gh workflow run db-size.yml -f egress_gb=<GB> -f production_disk_io=<percent> -f staging_disk_io=<percent>", issue["body"])
        self.assertEqual(self.data(), [])

    def test_the_check_is_due_when_the_last_figures_are_a_month_old(self):
        fresh = (TODAY - datetime.timedelta(days=30)).isoformat()
        self.seed([{"day": fresh, "site": "organization", "egress_gb": 90},
                   {"day": TODAY.isoformat(), "site": "staging", "database_mb": 2544}])
        code, out, summary = self.usage()
        self.assertEqual(code, 0, out)
        self.assertIn(f"last given on {fresh}, 30 day(s) ago", summary)
        self.assertEqual(self.runner.created(), [])
        self.runner.close()
        self.setUp()
        stale = (TODAY - datetime.timedelta(days=31)).isoformat()
        self.seed([{"day": stale, "site": "organization", "egress_gb": 90}])
        code, out, _ = self.usage()
        self.assertEqual(code, 0, out)
        (issue,) = self.runner.created()
        self.assertIn(f"The last figures are from {stale}.", issue["body"])

    def test_a_figure_that_is_no_number_fails_the_run(self):
        code, out, _ = self.usage(egress="lots")
        self.assertEqual(code, 1)
        self.assertIn('::error::a figure is a number, not "lots"', out)
        self.assertEqual(self.data(), [])


class WorkflowTests(unittest.TestCase):
    def test_the_jobs_may_write_the_data_branch_and_issues_and_nothing_else(self):
        self.assertIn("\npermissions:\n  contents: write\n  issues: write\n\n", TEXT)
        self.assertEqual(len(re.findall(r"(?m)^\s*permissions:", TEXT)), 1)
        self.assertEqual(TEXT.count("          sparse-checkout: |\n            .github/ci\n            wrangler.jsonc\n"), 2)

    def test_the_usage_job_reads_no_database_and_no_supabase_api(self):
        job = TEXT[TEXT.index("\n  usage:\n"):]
        for word in ("psql", "DATABASE_URL", "curl", "supabase.com", "secrets."):
            self.assertIsNone(re.search(re.escape(word), job), word)
        # The header says what was tried, so nobody tries it again.
        for route in ("GET /v1/organizations/{slug}/usage", "GET /v1/projects/{ref}/usage"):
            self.assertTrue(route in TEXT, route)


if __name__ == "__main__":
    unittest.main()
