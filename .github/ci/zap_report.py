#!/usr/bin/env python3
"""The ZAP scan of staging (#10426): what zap-baseline.yml hands ZAP, and what it says of the findings.

    python3 .github/ci/zap_report.py config --site <url>
    python3 .github/ci/zap_report.py report --site <url> --folder <dir> --repo <owner/name> --commit <sha> --ref <ref>

`config` prints the settings file ZAP starts with: the two headers of the Access service token (ACCESS_ID
and ACCESS_SECRET in the environment) on each request to the site over https and on no other, and no
posted form.

`report` reads what ZAP left in the folder (report.json, and its output in output.txt), prints how many
findings each level has, and sends the findings to the repository's code scanning.

The repository, its runs' logs and their summaries are public, and the findings are not. So this prints the
four counts and nothing else of a finding: no name, rule, address, parameter or evidence. A request GitHub
refuses prints its status, never its answer, and an unexpected error prints its kind alone. Code scanning
alerts are open only to people with write access. Even there the service token and any signed token (Access
answers with one, in a cookie) are taken out of a finding's text.

Python's standard library only; bot/tests/test_zap_report.py tests it.
"""

from __future__ import annotations

import argparse
import base64
import gzip
import html
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Any, Callable, NamedTuple
from urllib.parse import urlsplit

TOOL = "ZAP"
# What tells this scan's alerts from CodeQL's, so a later run closes the ones it no longer finds.
CATEGORY = "zap-baseline/staging"
# Where every alert points, since a finding is about an address and an alert must name a file.
PLACE = ".github/workflows/zap-baseline.yml"
HEADERS = (("CF-Access-Client-Id", "ACCESS_ID"), ("CF-Access-Client-Secret", "ACCESS_SECRET"))
# ZAP's risk codes, highest first: the level's name, SARIF's level and the security severity GitHub sorts
# by (7.0 and up is high, 4.0 medium, under that low; an informational one has none).
LEVELS = {
    "3": ("High", "error", "8.0"),
    "2": ("Medium", "warning", "5.5"),
    "1": ("Low", "note", "2.0"),
    "0": ("Informational", "note", None),
}
# ZAP's confidence code for a finding marked as a false positive.
FALSE_POSITIVE = "0"
# The fewest addresses a scan that got into the site meets: the page, and the scripts, styles, icons and
# fonts it names. One that Access turned away meets the page, robots.txt and sitemap.xml.
MIN_ADDRESSES = 6
ADDRESSES = re.compile(r"(?m)\bTotal of (\d+) URLs|\bfound (\d+) URLs")
# The most places one alert lists, and the most of each field's text it holds.
PLACES = 20
TEXT = 2000
SIGNED_TOKEN = re.compile(r"eyJ[\w-]{8,}\.[\w-]+(?:\.[\w-]*)?")
REMOVED = "(removed)"
# How often, and how many times, GitHub is asked whether it has read the upload.
POLL_SECONDS = 5
POLLS = 36

Run = Callable[..., str]


class Finding(NamedTuple):
    rule: str
    name: str
    risk: str
    text: str


def gh(*args: str) -> str:
    done = subprocess.run(["gh", *args], capture_output=True, text=True)
    if done.returncode != 0:
        status = re.search(r"\(HTTP (\d{3})\)", done.stderr)
        raise SystemExit(f"gh {args[0]} failed ({'HTTP ' + status.group(1) if status else 'no answer'})")
    return done.stdout


def config(site: str, env: dict[str, str]) -> str:
    """ZAP's settings, as a properties file."""
    host = re.escape(urlsplit(site).netloc).replace("\\", "\\\\")  # a properties file eats a backslash
    lines = ["spider.postform=false"]
    for i, (header, name) in enumerate(HEADERS):
        value = env.get(name, "")
        if not re.fullmatch(r"[\w.-]+", value, re.ASCII):
            raise SystemExit(f"{name} is not set, or is not a service token's half")
        rule = f"replacer.full_list({i})."
        lines += [f"{rule}description={header}", f"{rule}enabled=true", f"{rule}matchtype=REQ_HEADER",
                  f"{rule}matchstr={header}", f"{rule}regex=false", f"{rule}replacement={value}",
                  f"{rule}url=^https://{host}(?::443)?(?:[/?#].*)?$"]
    return "\n".join(lines) + "\n"


def cleaner(env: dict[str, str]) -> Callable[[Any], str]:
    """What takes the service token, and any signed token, out of a text."""
    secrets = [env[name] for _, name in HEADERS if env.get(name)]

    def clean(value: Any) -> str:
        text = str(value or "")
        for secret in secrets:
            text = text.replace(secret, REMOVED)
        return SIGNED_TOKEN.sub(REMOVED, text)[:TEXT]

    return clean


def plain(value: Any) -> str:
    """ZAP's descriptions are HTML paragraphs."""
    return html.unescape(re.sub(r"<[^>]+>", " ", str(value or ""))).strip()


def findings(report: dict[str, Any], site: str, clean: Callable[[Any], str]) -> list[Finding]:
    """One for each kind of finding ZAP reports, as its own reports count them."""
    host = urlsplit(site).hostname
    found: dict[str, Finding] = {}
    for scanned in report["site"]:
        if scanned["@host"] != host:
            raise SystemExit("the report holds an address outside the site, so the scan is not counted")
        for alert in scanned["alerts"]:
            if alert.get("confidence") == FALSE_POSITIVE:
                continue
            places = []
            for place in alert.get("instances", [])[:PLACES]:
                parts = [f"{place.get('method', '')} {place.get('uri', '')}".strip()]
                parts += [f"{field}: {place[field]}" for field in ("param", "evidence", "otherinfo") if place.get(field)]
                places.append("- " + clean("; ".join(parts)))
            text = "\n\n".join(filter(None, (
                clean(plain(alert.get("desc"))),
                f"Met {alert.get('count', len(places))} times. The first {len(places)}:\n" + "\n".join(places),
                "Fix: " + clean(plain(alert.get("solution"))),
            )))
            rule = str(alert.get("alertRef") or alert["pluginid"])
            risk = str(alert["riskcode"])
            if risk not in LEVELS:
                raise SystemExit("the report holds a risk level this script does not know")
            if rule in found:  # the same finding on the site's http address
                before = found[rule]
                text, risk = f"{before.text}\n\n{text}", max(risk, before.risk)
            found[rule] = Finding(rule, clean(alert["name"]), risk, text)
    return sorted(found.values(), key=lambda f: (-int(f.risk), f.rule))


def counts(found: list[Finding]) -> dict[str, int]:
    return {name: sum(f.risk == risk for f in found) for risk, (name, _, _) in LEVELS.items()}


def summary(found: list[Finding]) -> str:
    rows = "\n".join(f"| {name} | {n} |" for name, n in counts(found).items())
    return f"| Level | Findings |\n| --- | --- |\n{rows}"


def sarif(found: list[Finding]) -> dict[str, Any]:
    """The findings in code scanning's format, one alert each."""
    rules, results = [], []
    for f in found:
        name, level, severity = LEVELS[f.risk]
        properties: dict[str, Any] = {"tags": ["security", "zap"]}
        if severity:
            properties["security-severity"] = severity
        rules.append({
            "id": f"zap/{f.rule}", "name": f.name, "shortDescription": {"text": f.name},
            "fullDescription": {"text": f"{name}: {f.name}"}, "help": {"text": f.text},
            "defaultConfiguration": {"level": level}, "properties": properties,
        })
        results.append({
            "ruleId": f"zap/{f.rule}", "level": level, "message": {"text": f"{name}: {f.name}\n\n{f.text}"},
            "locations": [{"physicalLocation": {"artifactLocation": {"uri": PLACE}, "region": {"startLine": 1}}}],
            "partialFingerprints": {"primaryLocationLineHash": f"zap-{f.rule}"},
        })
    return {
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json", "version": "2.1.0",
        "runs": [{"tool": {"driver": {"name": TOOL, "informationUri": "https://www.zaproxy.org/docs/docker/baseline-scan/", "rules": rules}},
                  "automationDetails": {"id": f"{CATEGORY}/"}, "results": results}],
    }


def upload(found: list[Finding], folder: Path, repo: str, commit: str, ref: str, run: Run, sleep: Callable[[float], None]) -> None:
    """Sends the findings to code scanning and waits until GitHub has read them. None sends an empty scan,
    which closes the last one's alerts."""
    packed = base64.b64encode(gzip.compress(json.dumps(sarif(found)).encode())).decode()
    body = folder / "upload.json"
    body.write_text(json.dumps({"commit_sha": commit, "ref": ref, "sarif": packed, "tool_name": TOOL}), encoding="utf-8")
    try:
        sent = json.loads(run("api", "-X", "POST", f"repos/{repo}/code-scanning/sarifs", "--input", str(body)))
    finally:
        body.unlink()
    for _ in range(POLLS):
        state = json.loads(run("api", f"repos/{repo}/code-scanning/sarifs/{sent['id']}")).get("processing_status")
        if state == "complete":
            return
        if state == "failed":
            raise SystemExit("GitHub could not read the findings, so no alert holds them: run the scan again")
        sleep(POLL_SECONDS)
    raise SystemExit("GitHub had not read the findings after three minutes: look in Security -> Code scanning before running the scan again")


def report(args: argparse.Namespace, env: dict[str, str], run: Run = gh, sleep: Callable[[float], None] = time.sleep) -> None:
    folder = Path(args.folder)
    met = [int(a or b) for a, b in ADDRESSES.findall((folder / "output.txt").read_text(encoding="utf-8", errors="replace"))]
    if max(met, default=0) < MIN_ADDRESSES:
        raise SystemExit("the scan met too few addresses to have got into the site, so it is not counted")
    found = findings(json.loads((folder / "report.json").read_text(encoding="utf-8")), args.site, cleaner(env))
    print(summary(found), flush=True)
    upload(found, folder, args.repo, args.commit, args.ref, run, sleep)
    print("\nWhat each one is: Security -> Code scanning, tool ZAP, for people with write access.")


def main(argv: list[str]) -> None:
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("config", "report"):
        command = commands.add_parser(name)
        command.add_argument("--site", required=True)
        if name == "report":
            for flag in ("--folder", "--repo", "--commit", "--ref"):
                command.add_argument(flag, required=True)
    args = parser.parse_args(argv)
    env = dict(os.environ)
    try:
        if args.command == "config":
            sys.stdout.write(config(args.site, env))
        else:
            report(args, env)
    except Exception as error:  # a traceback in the public log could quote the report
        raise SystemExit(f"zap_report.py failed: {type(error).__name__}") from None


if __name__ == "__main__":
    main(sys.argv[1:])
