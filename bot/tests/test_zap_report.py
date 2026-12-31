"""ZAP's scan of staging (.github/workflows/zap-baseline.yml and .github/ci/zap_report.py, #10426): passive,
of staging alone, and as the repository is public and its findings are not, nothing a run prints says more
than how many findings each level has."""

from __future__ import annotations

import argparse
import base64
import contextlib
import gzip
import importlib.util
import io
import json
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tests.workflow_steps import Runner, step_script, workflow, workflow_env

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "zap_report.py"

_spec = importlib.util.spec_from_file_location("zap_report", SCRIPT)
zap_report = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(zap_report)

SITE = "https://staging.jackioh.com"
TOKEN = {"ACCESS_ID": "0123abcd.access", "ACCESS_SECRET": "feedfacecafe"}
JWT = "eyJhbGciOiJSUzI1NiJ9.eyJhIjoxfQ.c2ln"
#: What a finding says: none of these may be printed.
DETAILS = ("Leaky Header", "10999", "/secret-page", "x-leak", "stack trace", "Do not leak", "leaks a header", "10998")


def alert(rule="10999", risk="2", name="Leaky Header", confidence="2", **more):
    """A finding as ZAP's JSON report gives it."""
    return {"pluginid": rule, "alertRef": rule, "name": name, "riskcode": risk, "confidence": confidence,
            "desc": "<p>The page leaks a header.</p>", "solution": "<p>Do not leak.</p>", "count": "1",
            "instances": [{"uri": f"{SITE}/secret-page", "method": "GET", "param": "x-leak", "evidence": "stack trace"}], **more}


def zap(*alerts, host="staging.jackioh.com"):
    return {"site": [{"@name": f"https://{host}", "@host": host, "@port": "443", "alerts": list(alerts)}]}


class GitHub:
    """A stand-in for `gh` that keeps what is uploaded."""

    def __init__(self, *states):
        self.states, self.calls, self.sent = list(states or ("complete",)), [], []

    def __call__(self, *args):
        self.calls.append(args)
        if "POST" in args:
            self.sent.append(json.loads(Path(args[args.index("--input") + 1]).read_text()))
            return json.dumps({"id": "abc", "url": "x"})
        return json.dumps({"processing_status": self.states.pop(0) if len(self.states) > 1 else self.states[0]})

    def sarif(self):
        return json.loads(gzip.decompress(base64.b64decode(self.sent[-1]["sarif"])))


class ReportCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def play(self, report, github=None, output="Total of 17 URLs\nWARN-NEW: Leaky Header [10999] x 1\n"):
        """(what it printed, how it stopped, the GitHub it spoke to)."""
        github = github or GitHub()
        (self.folder / "report.json").write_text(json.dumps(report))
        (self.folder / "output.txt").write_text(output)
        args = argparse.Namespace(site=SITE, folder=str(self.folder), repo="o/r", commit="c0", ref="refs/heads/main")
        out, stopped = io.StringIO(), ""
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            try:
                zap_report.report(args, TOKEN, github, lambda _: None)
            except SystemExit as error:
                stopped = str(error)
        return out.getvalue(), stopped, github


class SaidTests(ReportCase):
    def assertSaysNothing(self, text):
        for detail in (*DETAILS, *TOKEN.values(), JWT):
            self.assertNotIn(detail, text)

    def test_it_prints_the_counts_by_level_and_nothing_of_a_finding(self):
        said, stopped, _ = self.play(zap(alert(), alert("10998", "3"), alert("1", "0"), alert("2", "0"), alert("3", "1", confidence="0")))
        self.assertEqual(stopped, "")
        self.assertIn("| High | 1 |\n| Medium | 1 |\n| Low | 0 |\n| Informational | 2 |\n", said)
        self.assertSaysNothing(said)
        # Every line is one of these, so nothing else can slip in.
        for line in filter(None, said.splitlines()):
            self.assertRegex(line, r"^(\| Level \| Findings \||\| --- \| --- \||\| (High|Medium|Low|Informational) \| \d+ \||What each one is: Security -> Code scanning, tool ZAP, .*)$")

    def test_what_stops_it_says_nothing_of_a_finding(self):
        for report, github in ((zap(alert(), host="secret-page.example"), None), (zap(alert(risk="9")), None),
                               (zap(alert()), GitHub("failed")), (zap(alert()), GitHub("pending"))):
            said, stopped, _ = self.play(report, github)
            self.assertNotEqual(stopped, "")
            self.assertSaysNothing(said + stopped)

    def test_an_unexpected_error_prints_its_kind_alone(self):
        (self.folder / "output.txt").write_text("Total of 17 URLs")
        (self.folder / "report.json").write_text(json.dumps(zap({"Leaky Header": 1})))
        with self.assertRaises(SystemExit) as stopped, mock.patch.dict("os.environ", TOKEN):
            zap_report.main(["report", "--site", SITE, "--folder", str(self.folder), "--repo", "o/r", "--commit", "c", "--ref", "r"])
        self.assertEqual(str(stopped.exception), "zap_report.py failed: KeyError")
        self.assertTrue(stopped.exception.__suppress_context__)

    def test_a_refused_request_prints_its_status_alone(self):
        done = mock.Mock(returncode=1, stdout="", stderr="gh: Leaky Header is invalid (HTTP 422)")
        with mock.patch.object(zap_report.subprocess, "run", return_value=done), self.assertRaises(SystemExit) as stopped:
            zap_report.gh("api", "x")
        self.assertEqual(str(stopped.exception), "gh api failed (HTTP 422)")


class CountedTests(ReportCase):
    def test_a_scan_access_turned_away_is_not_counted(self):
        for output in ("Total of 4 URLs\n", "ZAP did not start\n"):
            said, stopped, github = self.play(zap(alert()), output=output)
            self.assertEqual((said, github.calls), ("", []))
            self.assertIn("too few addresses", stopped)

    def test_a_scan_that_met_another_host_is_not_counted(self):
        said, stopped, github = self.play(zap(alert(), host="jackioh.com"))
        self.assertEqual((said, github.calls), ("", []))
        self.assertIn("outside the site", stopped)

    def test_one_finding_on_both_http_and_https_is_one(self):
        both = {"site": zap(alert(risk="1"))["site"] + zap(alert(risk="2"))["site"]}
        said, _, github = self.play(both)
        self.assertIn("| Medium | 1 |\n| Low | 0 |", said)
        self.assertEqual(len(github.sarif()["runs"][0]["results"]), 1)


class PrivateTests(ReportCase):
    def test_each_finding_is_an_alert_with_its_details_and_level(self):
        _, _, github = self.play(zap(alert(), alert("10998", "0", name="Note")))
        [sent] = github.sent
        self.assertEqual((sent["commit_sha"], sent["ref"], sent["tool_name"]), ("c0", "refs/heads/main", "ZAP"))
        [run] = github.sarif()["runs"]
        self.assertEqual(run["tool"]["driver"]["name"], "ZAP")
        self.assertEqual(run["automationDetails"]["id"], "zap-baseline/staging/")
        [medium, note] = run["results"]
        self.assertEqual((medium["ruleId"], medium["level"], note["level"]), ("zap/10999", "warning", "note"))
        for detail in ("Medium: Leaky Header", "/secret-page", "x-leak", "stack trace", "The page leaks a header.", "Do not leak."):
            self.assertIn(detail, medium["message"]["text"])
        self.assertEqual([rule["properties"].get("security-severity") for rule in run["tool"]["driver"]["rules"]], ["5.5", None])
        self.assertTrue((REPO_ROOT / zap_report.PLACE).is_file())

    def test_no_token_is_in_an_alert(self):
        instance = {"uri": SITE, "method": "GET", "evidence": f"CF_Authorization={JWT}", "otherinfo": " ".join(TOKEN.values())}
        _, _, github = self.play(zap(alert(instances=[instance])))
        sent = json.dumps(github.sarif())
        for secret in (*TOKEN.values(), JWT):
            self.assertNotIn(secret, sent)
        self.assertIn(zap_report.REMOVED, sent)

    def test_no_finding_is_sent_too_so_the_last_scans_alerts_close(self):
        said, stopped, github = self.play(zap())
        self.assertEqual(stopped, "")
        self.assertIn("| High | 0 |", said)
        self.assertEqual(github.sarif()["runs"][0]["results"], [])

    def test_the_upload_leaves_no_file_and_waits_until_it_is_read(self):
        _, stopped, github = self.play(zap(alert()), GitHub("pending", "pending", "complete"))
        self.assertEqual(stopped, "")
        self.assertEqual(len(github.calls), 4)
        self.assertEqual(sorted(path.name for path in self.folder.iterdir()), ["output.txt", "report.json"])


class ConfigTests(unittest.TestCase):
    def settings(self):
        lines = zap_report.config(SITE, TOKEN).splitlines()
        return {key: value.replace("\\\\", "\\") for key, value in (line.split("=", 1) for line in lines)}

    def test_the_token_goes_to_staging_over_https_and_nowhere_else(self):
        settings = self.settings()
        for i, (header, name) in enumerate(zap_report.HEADERS):
            rule = f"replacer.full_list({i})."
            self.assertEqual((settings[rule + "matchstr"], settings[rule + "replacement"]), (header, TOKEN[name]))
            sent = re.compile(settings[rule + "url"])
            for url in (SITE, f"{SITE}/", f"{SITE}/play?x=1", f"{SITE}:443/a"):
                self.assertTrue(sent.search(url), url)
            for url in ("https://jackioh.com/", "http://staging.jackioh.com/", "https://staging.jackioh.com.evil.example/",
                        "https://stagingxjackioh.com/", "https://evil.example/https://staging.jackioh.com/"):
                self.assertFalse(sent.search(url), url)

    def test_no_form_is_posted(self):
        self.assertEqual(self.settings()["spider.postform"], "false")

    def test_a_missing_or_odd_token_stops_it_unprinted(self):
        for odd in ("", "a\nspider.postform=true"):
            with self.assertRaises(SystemExit) as stopped:
                zap_report.config(SITE, {**TOKEN, "ACCESS_SECRET": odd})
            self.assertEqual(str(stopped.exception), "ACCESS_SECRET is not set, or is not a service token's half")


#: Stands in for docker: writes what ZAP would, and leaves with the code DOCKER_CODE names.
DOCKER = r'''#!/usr/bin/env python3
import json, os, sys
with open(os.environ["STUB_CALLS"], "a") as calls:
    calls.write(json.dumps({"tool": "docker", "args": sys.argv[1:]}) + "\n")
print("WARN-NEW: Leaky Header [10999] x 1\n\thttps://staging.jackioh.com/secret-page")
print("stack trace", file=sys.stderr)
sys.exit(int(os.environ["DOCKER_CODE"]))
'''


class WorkflowTests(unittest.TestCase):
    def setUp(self):
        self.text = workflow("zap-baseline.yml")
        self.code = re.sub(r"(?m)^\s*#.*\n", "", self.text)

    def test_it_starts_by_hand_alone_and_takes_no_input(self):
        self.assertIn("\non:\n  workflow_dispatch: {}\n\npermissions: {}\n", self.code)
        self.assertNotIn("inputs", self.code)

    def test_it_scans_staging_and_production_leads_nowhere(self):
        self.assertEqual(workflow_env(self.text)["SITE"], SITE)
        rest = self.code.replace(SITE, "").replace("--add-host jackioh.com:127.0.0.1 --add-host www.jackioh.com:127.0.0.1", "")
        self.assertNotIn("jackioh.com", rest)
        self.assertEqual(re.findall(r'(?<= -t )\S+', self.code), ['"$SITE/"'])

    def test_it_runs_the_passive_scan_alone_from_a_pinned_image(self):
        self.assertEqual(re.findall(r"zap-[\w-]+\.py", self.code), ["zap-baseline.py"])
        self.assertRegex(workflow_env(self.text)["ZAP_IMAGE"], r"^zaproxy/zap-stable@sha256:[0-9a-f]{64}$")
        self.assertIn("zap-baseline.py --autooff ", self.code)

    def test_it_keeps_no_artifact_and_no_cache(self):
        self.assertEqual(re.findall(r"uses: (\S+)", self.code), ["actions/checkout@v7"])

    def scan(self, code):
        runner = Runner()
        self.addCleanup(runner.close)
        runner.stub("docker", DOCKER)
        done, said, summary = runner.run(step_script(self.text, "scan"), {**workflow_env(self.text), **TOKEN, "DOCKER_CODE": str(code)})
        return runner, done, said + summary

    def test_the_scan_prints_nothing_zap_says_and_leaves_no_token(self):
        for code in (0, 1, 2):
            runner, done, said = self.scan(code)
            self.assertEqual((done, said), (0, ""))
            [call] = runner.called("docker")
            for secret in TOKEN.values():
                self.assertNotIn(secret, " ".join(call["args"]))
            self.assertEqual([path.name for path in (runner.temp / "zap").iterdir()], ["output.txt"])

    def test_a_scan_that_did_not_finish_fails_and_still_prints_nothing_zap_says(self):
        _, done, said = self.scan(3)
        self.assertEqual(done, 1)
        self.assertRegex(said, r"^::error::ZAP did not finish its scan \(exit code 3\)\.[^\n]*\n$")
        for detail in DETAILS:
            self.assertNotIn(detail, said)


if __name__ == "__main__":
    unittest.main()
