"""cf-spend.yml (#6009, R6009000): a site's issue opens when its container was awake too long, the
dollars issue is the backstop, each opens once, and the day's figures become the data branch's rows.
The dollars are the current billing period's and this project's services' alone (#5672, R5672000).
The steps run here against stand-ins for Cloudflare's API and `gh` (workflow_steps.py)."""

from __future__ import annotations

import datetime
import json
import re
import unittest

from tests.workflow_steps import REPO_ROOT, Runner, step_script, workflow, workflow_env

TEXT = workflow("cf-spend.yml")
ENV = workflow_env(TEXT)
AWAKE = step_script(TEXT, "read each site's awake hours, and open an issue for a container that stopped sleeping")
DOLLARS = step_script(TEXT, "read the billing period's usage, and open an issue when it is near the backstop")

TODAY = datetime.datetime.now(datetime.timezone.utc).date()
DAYS = [(TODAY - datetime.timedelta(days=back)).isoformat() for back in (3, 2, 1)]
APPLICATIONS = {"success": True, "result": [{"id": "app-production", "name": "jackioh-server"},
                                            {"id": "app-staging", "name": "jackioh-staging-server"},
                                            {"id": "app-other", "name": "someone-elses"}]}


def metrics(samples):
    """The container metrics' answer: `samples` is (day, application id, ten-second samples) each."""
    groups = [{"count": count, "dimensions": {"date": day, "applicationId": app}} for day, app, count in samples]
    return {"data": {"viewer": {"accounts": [{"containersMetricsAdaptiveGroups": groups}]}}, "errors": None}


def usage(start, through, costs):
    return {"success": True, "result": [
        {"BilledCost": cost, "BillingCurrency": "USD", "BillingPeriodStart": f"{start}T00:00:00Z",
         "ChargePeriodEnd": f"{through}T00:00:00Z", "ServiceName": service} for service, cost in costs]}


def answer(*rows):
    """The bill as Cloudflare gives it: (period's start, day charged, family, dollars) a row."""
    result = []
    for start, day, family, cost in rows:
        after = (datetime.date.fromisoformat(day) + datetime.timedelta(days=1)).isoformat()
        result.append({"BilledCost": cost, "BillingCurrency": "USD", "BillingPeriodStart": f"{start}T00:00:00Z",
                       "ChargePeriodStart": f"{day}T00:00:00Z", "ChargePeriodEnd": f"{after}T00:00:00Z",
                       "ServiceFamilyName": family, "ServiceName": f"{family} service"})
    return {"success": True, "result": result}


#: A period that ended over the backstop, and its issue as the workflow wrote it before #5672.
ENDED = [("2026-11-25", "2026-11-25", "Containers", 9.0), ("2026-11-25", "2026-12-24", "Containers", 5.97)]
ENDED_ISSUE = ("Cloudflare: this billing period's usage spend is on course for over $15",
               "Cloudflare's usage-based charges for the billing period that started on 2026-11-25 are **4.80 USD so far**")


def period(*costs, family="Containers"):
    """The period from 2026-12-25: a row a day from its first, each day's dollars."""
    first = datetime.date(2026, 12, 25)
    return [("2026-12-25", (first + datetime.timedelta(days=n)).isoformat(), family, cost) for n, cost in enumerate(costs)]


class AwakeTests(unittest.TestCase):
    def setUp(self):
        self.runner = Runner()

    def tearDown(self):
        self.runner.close()

    def run_step(self, samples, applications=APPLICATIONS, status=200, **env):
        routes = (("/graphql", {"body": json.dumps(metrics(samples))}),
                  ("/containers/applications", {"body": json.dumps(applications), "status": status}))
        return self.runner.run(AWAKE, {**ENV, "CLOUDFLARE_ANALYTICS_TOKEN": "stub", "TEST_ALERT_HOURS": "", **env}, routes)

    def rows(self):
        return json.loads((self.runner.temp / "rows" / "awake.json").read_text())

    def test_the_thresholds_are_the_issues(self):
        self.assertEqual((ENV["AWAKE_ALERT_HOURS"], ENV["AWAKE_DAYS"], ENV["SAMPLE_SECONDS"]), ("4", "3", "10"))
        # wrangler.jsonc names each site's container application.
        wrangler = (REPO_ROOT / "wrangler.jsonc").read_text(encoding="utf-8")
        for pair in ENV["SITE_CONTAINERS"].split():
            self.assertIn(f'"name": "{pair.split("=")[1]}"', wrangler)
        self.assertEqual([pair.split("=")[0] for pair in ENV["SITE_CONTAINERS"].split()], ["production", "staging"])

    def test_a_site_awake_over_four_hours_a_day_for_three_days_gets_its_issue_once(self):
        # Production: 19.7, 2 and 1.5 hours (7.7 a day). Staging: 3 hours each day. 360 samples an hour.
        samples = [(DAYS[0], "app-production", 7092), (DAYS[1], "app-production", 720), (DAYS[2], "app-production", 540),
                   *[(day, "app-staging", 1080) for day in DAYS], (DAYS[0], "app-other", 8640)]
        code, out, summary = self.run_step(samples)
        self.assertEqual(code, 0, out)
        self.assertIn(f"production's container was awake 7.7 hours a day from {DAYS[0]} to {DAYS[2]} (19.7, 2, 1.5); the alert is past 4", summary)
        self.assertIn("staging's container was awake 3 hours a day", summary)
        (issue,) = self.runner.created()
        self.assertEqual(issue["title"], "Cloudflare: production's container was awake over 4 hours a day")
        self.assertEqual(issue["label"], "human")
        self.assertIn("**7.7 hours a day**", issue["body"])
        self.assertIn(f"| {DAYS[0]} | 19.7 |", issue["body"])
        self.assertIn("about $8.66 a month", issue["body"])
        # The rows: every site, every day, and no application that is not a site's.
        self.assertEqual(self.rows(), [
            {"day": DAYS[0], "site": "production", "awake_hours": 19.7},
            {"day": DAYS[1], "site": "production", "awake_hours": 2},
            {"day": DAYS[2], "site": "production", "awake_hours": 1.5},
            *[{"day": day, "site": "staging", "awake_hours": 3} for day in DAYS]])
        # A second run adds nothing.
        code, out, _ = self.run_step(samples)
        self.assertEqual(code, 0, out)
        self.assertIn("#100 is open already", out)
        self.assertEqual(len(self.runner.created()), 1)

    def test_exactly_four_hours_is_not_over_and_a_day_with_no_sample_is_asleep(self):
        code, out, summary = self.run_step([(DAYS[0], "app-production", 4320)])
        self.assertEqual(code, 0, out)
        self.assertIn("production's container was awake 4 hours a day", summary)
        self.assertIn("staging's container was awake 0 hours a day", summary)
        self.assertEqual(self.runner.created(), [])
        self.assertEqual([row["awake_hours"] for row in self.rows()], [12, 0, 0, 0, 0, 0])

    def test_a_dispatch_with_a_low_test_threshold_opens_its_issue_once(self):
        samples = [(day, "app-staging", 360) for day in DAYS]
        for _ in range(2):
            code, out, _ = self.run_step(samples, TEST_ALERT_HOURS="0.5")
            self.assertEqual(code, 0, out)
        self.assertEqual([issue["title"] for issue in self.runner.created()],
                         ["Cloudflare: staging's container was awake over 0.5 hours a day"])

    def test_the_query_asks_for_the_last_three_whole_days(self):
        self.run_step([])
        (call,) = [call for call in self.runner.called("curl") if "/graphql" in call["url"]]
        self.assertIn("--data", call["args"])
        self.assertIn("Authorization: Bearer stub", call["args"])
        self.assertIn("containersMetricsAdaptiveGroups(limit: 1000, filter: {date_geq: $from, date_leq: $to})", AWAKE)
        self.assertEqual([row["day"] for row in self.rows()][:3], DAYS)

    def test_without_the_names_each_application_is_reported_by_its_id(self):
        code, out, summary = self.run_step([(day, "app-production", 3600) for day in DAYS], status=403,
                                           applications={"success": False, "errors": [{"code": 10000}]})
        self.assertEqual(code, 0, out)
        self.assertIn("::warning::the container applications answered 403", out)
        self.assertIn("app-production's container was awake 10 hours a day", summary)
        self.assertEqual(self.runner.created()[0]["title"], "Cloudflare: app-production's container was awake over 4 hours a day")

    def test_a_site_whose_application_is_gone_fails_the_run(self):
        code, out, _ = self.run_step([], applications={"success": True, "result": [APPLICATIONS["result"][0]]})
        self.assertEqual(code, 1)
        self.assertIn("::error::no container application is named jackioh-staging-server", out)

    def test_an_answer_that_is_not_the_metrics_fails_the_run_and_no_token_is_green(self):
        routes = (("/graphql", {"body": json.dumps({"data": None, "errors": [{"message": "not authorized"}]})}),)
        code, out, _ = self.runner.run(AWAKE, {**ENV, "CLOUDFLARE_ANALYTICS_TOKEN": "stub", "TEST_ALERT_HOURS": ""}, routes)
        self.assertEqual(code, 1)
        self.assertIn("::error::the container metrics answered 200", out)
        code, out, _ = self.runner.run(AWAKE, {**ENV, "CLOUDFLARE_ANALYTICS_TOKEN": "", "TEST_ALERT_HOURS": ""})
        self.assertEqual(code, 0)
        self.assertIn("::notice::CLOUDFLARE_ANALYTICS_TOKEN is not set", out)
        self.assertEqual(len(self.runner.called("curl")), 1)


class DollarsStep(unittest.TestCase):
    """The dollars step against one answer of the bill."""

    def setUp(self):
        self.runner = Runner()

    def tearDown(self):
        self.runner.close()

    def run_step(self, answer, **env):
        routes = (("/billable-usage", {"body": json.dumps(answer)}),)
        return self.runner.run(DOLLARS, {**ENV, "CLOUDFLARE_BILLING_TOKEN": "stub", "TEST_ALERT_DOLLARS": "", **env}, routes)

    def row(self):
        return json.loads((self.runner.temp / "rows" / "dollars.json").read_text())


class DollarsTests(DollarsStep):
    def test_the_backstop_is_both_containers_awake_a_quarter_of_the_month(self):
        self.assertEqual((ENV["CONTAINER_DOLLARS_A_MONTH"], ENV["BACKSTOP_AWAKE_PERCENT"]), ("27", "25"))
        self.assertIsNone(re.search(r"(?m)^  ALERT_DOLLARS:", TEXT))
        # 13.49 over a whole period is under 2 x 27 x 25%, 13.50 is at it.
        code, out, summary = self.run_step(usage("2026-11-01", "2026-12-01", [("Containers", 13.49)]))
        self.assertEqual(code, 0, out)
        self.assertIn("the backstop is at 13.50 USD", summary)
        self.assertEqual(self.runner.created(), [])
        code, out, _ = self.run_step(usage("2026-11-01", "2026-12-01", [("Containers", 13.0), ("Workers", 0.5)]))
        self.assertEqual(code, 0, out)
        (issue,) = self.runner.created()
        self.assertEqual(issue["title"], "Cloudflare: this billing period's usage spend is on course for over $13.50")
        self.assertIn("| Containers | 13.00 USD |", issue["body"])
        self.assertIn("the whole account's", issue["body"])
        self.assertEqual(self.row(), [{"day": TODAY.isoformat(), "site": "account", "usage_dollars": 13.5}])

    def test_a_projection_counts_after_three_days_and_one_issue_is_open_at_a_time(self):
        # Two days in: 2 dollars so far project nothing yet.
        code, out, summary = self.run_step(usage("2026-11-01", "2026-11-03", [("Containers", 2)]))
        self.assertEqual(code, 0, out)
        self.assertIn("on course for 2.00 USD", summary)
        # Ten days in: 5 dollars are on course for 15.
        answer = usage("2026-11-01", "2026-11-11", [("Containers", 5)])
        code, out, summary = self.run_step(answer)
        self.assertIn("5.00 USD, on course for 15.00 USD by 2026-12-01", summary)
        self.assertEqual(len(self.runner.created()), 1)
        code, out, _ = self.run_step(answer)
        self.assertIn("#100 is open already", out)
        self.assertEqual(len(self.runner.created()), 1)

    def test_the_issue_the_old_threshold_opened_still_counts_as_open(self):
        self.runner.open_issue("Cloudflare: this billing period's usage spend is on course for over $15")
        code, out, _ = self.run_step(usage("2026-11-01", "2026-12-01", [("Containers", 40)]))
        self.assertEqual(code, 0, out)
        self.assertIn("#100 is open already", out)
        self.assertEqual(len(self.runner.created()), 1)

    def test_a_dispatch_with_a_low_test_threshold_opens_its_issue_once(self):
        answer = usage("2026-11-01", "2026-12-01", [("Containers", 1)])
        for _ in range(2):
            code, out, _ = self.run_step(answer, TEST_ALERT_DOLLARS="0.5")
            self.assertEqual(code, 0, out)
        self.assertEqual([issue["title"] for issue in self.runner.created()],
                         ["Cloudflare: this billing period's usage spend is on course for over $0.5"])

    def test_no_charge_yet_is_a_row_of_zero_and_no_token_is_green(self):
        code, out, summary = self.run_step({"success": True, "result": []})
        self.assertEqual(code, 0, out)
        self.assertIn("No usage-based charges yet", summary)
        self.assertEqual(self.row()[0]["usage_dollars"], 0)
        code, out, _ = self.runner.run(DOLLARS, {**ENV, "CLOUDFLARE_BILLING_TOKEN": "", "TEST_ALERT_DOLLARS": ""})
        self.assertEqual(code, 0)
        self.assertIn("::notice::CLOUDFLARE_BILLING_TOKEN is not set", out)

    def test_a_refused_request_fails_the_run(self):
        code, out, _ = self.run_step({"success": False, "errors": [{"code": 9109, "message": "Unauthorized"}]})
        self.assertEqual(code, 1)
        self.assertIn("::error::billable-usage answered 200", out)


class PeriodTests(DollarsStep):
    """#5672, R5672000: Cloudflare answers with two billing periods, and the account serves other projects."""

    def test_only_the_current_period_is_read_when_the_answer_holds_two(self):
        # 14.97 of the ended period, then 2.00 over four days: on course for 15.50 over 31.
        code, out, summary = self.run_step(answer(*ENDED, *period(0.5, 0.5, 0.5, 0.5)))
        self.assertEqual(code, 0, out)
        self.assertIn("Cloudflare usage from 2026-12-25 to 2026-12-29: 2.00 USD, on course for 15.50 USD by 2027-01-25 "
                      "(4.0 days of usage behind it)", summary)
        self.assertEqual(self.row()[0]["usage_dollars"], 2)
        (issue,) = self.runner.created()
        self.assertIn("the billing period that started on 2026-12-25 are **2.00 USD so far, on course for 15.50 USD by 2027-01-25**", issue["body"])
        self.assertIn("| Containers service | 2.00 USD |", issue["body"])
        # The order of the rows decides nothing.
        code, out, again = self.run_step(answer(*reversed([*ENDED, *period(0.5, 0.5, 0.5, 0.5)])))
        self.assertEqual((code, again), (0, summary), out)

    def test_a_periods_first_days_project_nothing_and_leave_the_ended_periods_issue_open(self):
        self.runner.open_issue(*ENDED_ISSUE)
        for costs, spent in (((1.5,), "1.50"), ((1.5, 1.5), "3.00")):
            code, out, summary = self.run_step(answer(*ENDED, *period(*costs)))
            self.assertEqual(code, 0, out)
            self.assertIn(f": {spent} USD, on course for {spent} USD by 2027-01-25", summary)
            self.assertIn("stays open until this period has 3 days behind it", out)
        self.assertEqual([issue.get("state") for issue in self.runner.created()], [None])

    def test_an_ended_periods_open_issue_does_not_hide_the_current_periods_overrun(self):
        self.runner.open_issue(*ENDED_ISSUE)
        rows = answer(*ENDED, *period(1.3, 1.3, 1.3))
        code, out, _ = self.run_step(rows)
        self.assertEqual(code, 0, out)
        old, new = self.runner.created()
        self.assertEqual((old["state"], old["comment"]),
                         ("closed", "The billing period this issue is about has ended. #101 is about the one that started on 2026-12-25."))
        self.assertIn("started on 2026-12-25", new["body"])
        self.assertNotIn("state", new)
        # The next day's run adds nothing: the new issue is this period's.
        code, out, _ = self.run_step(rows)
        self.assertEqual(code, 0, out)
        self.assertIn("#101 is open already", out)
        self.assertEqual(len(self.runner.created()), 2)

    def test_an_ended_periods_issue_closes_once_the_current_one_is_on_course_under_the_backstop(self):
        self.runner.open_issue(*ENDED_ISSUE)
        code, out, _ = self.run_step(answer(*ENDED, *period(0.2, 0.2, 0.2)))
        self.assertEqual(code, 0, out)
        (old,) = self.runner.created()
        self.assertEqual(old["state"], "closed")
        self.assertIn("is at 0.60 USD, on course for 6.20 USD by 2027-01-25, under the 13.50 USD backstop", old["comment"])

    def test_the_current_periods_issue_stays_open_and_a_test_threshold_closes_nothing(self):
        self.runner.open_issue(ENDED_ISSUE[0], ENDED_ISSUE[1].replace("2026-11-25", "2026-12-25"))
        code, out, _ = self.run_step(answer(*ENDED, *period(0.2, 0.2, 0.2)))
        self.assertEqual(code, 0, out)
        self.runner.open_issue(*ENDED_ISSUE)
        code, out, _ = self.run_step(answer(*ENDED, *period(0.2, 0.2, 0.2)), TEST_ALERT_DOLLARS="500")
        self.assertEqual(code, 0, out)
        self.assertIn("a test closes nothing", out)
        self.assertEqual([issue.get("state") for issue in self.runner.created()], [None, None])

    def test_only_the_projects_services_count_and_another_projects_are_neither_named_nor_priced(self):
        others = period(0, 0, 40, family="Someone Elses")
        code, out, summary = self.run_step(answer(*ENDED, *period(0.1, 0.1, 0.1), *others))
        self.assertEqual(code, 0, out)
        self.assertIn(": 0.30 USD, on course for 3.10 USD", summary)
        self.assertIn("::notice::the account also has charges that are not this project's", out)
        self.assertEqual(self.runner.created(), [])
        # Over the backstop on its own services, its issue is silent on the others too.
        code, out, _ = self.run_step(answer(*period(5, 5, 5), *period(0, 0.1, 0, family="Workers"), *others))
        self.assertEqual(code, 0, out)
        (issue,) = self.runner.created()
        self.assertIn("| Workers service | 0.10 USD |", issue["body"])
        for text in (out, issue["body"]):
            self.assertNotIn("Someone Elses", text)
            self.assertNotRegex(text, r"\b(40|55)\.")

    def test_the_lookup_matches_only_the_issues_the_workflow_opened(self):
        # It closes what it finds, so an issue someone else gave that title is never its own.
        self.assertIn('--search "in:title \\"Cloudflare: this billing period\\" author:app/github-actions"', DOLLARS)


class WorkflowTests(unittest.TestCase):
    def test_the_job_may_write_the_data_branch_and_issues_and_nothing_else(self):
        self.assertIn("\npermissions:\n  contents: write\n  issues: write\n\n", TEXT)
        self.assertEqual(len(re.findall(r"(?m)^\s*permissions:", TEXT)), 1)
        self.assertIn("          sparse-checkout: .github/ci\n", TEXT)
        self.assertIn("""jq -cs 'add' "${files[@]}" | python3 .github/ci/pipeline_data.py rows hosts/usage.json""", TEXT)
        # Both halves and the record run whatever the one before did.
        self.assertEqual(TEXT.count("        if: ${{ !cancelled() }}\n"), 2)

    def test_it_only_reads_from_cloudflare(self):
        # A GET each for the bill and the applications, and one GraphQL query: no call that changes anything.
        self.assertEqual(re.findall(r"-X (\w+)", TEXT), ["POST"])
        self.assertEqual(len(re.findall(r"curl -sS", TEXT)), 3)
        self.assertIsNone(re.search(r"mutation", TEXT))


if __name__ == "__main__":
    unittest.main()
