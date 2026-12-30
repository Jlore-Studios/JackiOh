"""The weekly hand-over of each language's words (.github/hygiene/translations.py, #9617): which languages
are on, what the command's listing says, and that a language has one open issue at most, whoever has taken
it. The hand-over runs against a stand-in for GitHub's REST API that keeps its issues between two runs."""

from __future__ import annotations

import importlib.util
import re
import unittest
from pathlib import Path
from unittest import mock

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "hygiene" / "translations.py"
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "translations.yml"
_spec = importlib.util.spec_from_file_location("translations", SCRIPT)
translations = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(translations)

TEMPLATE = translations.TEMPLATE.read_text(encoding="utf-8")
PLAN = "<!-- jackioh-bot:plan -->\n## Plan\n\nIn two batches.\n<!-- /jackioh-bot:plan -->"
#: What the command prints for a language with words to translate, and for one with none.
#: crates/tools/src/translations.rs holds the command to the first (r9599000_the_listing_is_as_the_weekly_job_reads_it).
BEHIND = """es: 2 missing (1 cards, 0 terms, 0 card sentences, 1 interface sentences; 30 words), 1 outdated (12 words), 1 leftover
  outdated card core-001 "Big D"
  leftover card core-000
  missing card core-002 "Speciesist"
  missing interface sentence "Go back"
"""
CURRENT = "es: nothing missing or outdated\n"


class GitHub:
    """The REST calls the script makes, answered from `issues` and `pulls`."""

    def __init__(self, issues=(), pulls=()):
        self.issues = {issue["number"]: issue for issue in issues}
        self.pulls = list(pulls)
        self.writes: list[tuple[str, str]] = []

    def __call__(self, *args, body=None):
        path = args[-1]
        if "-X" in args:
            method = args[args.index("-X") + 1]
            self.writes.append((method, path))
            if path.endswith("/comments"):
                return {}
            if method == "PATCH":
                issue = self.issues[int(path.rsplit("/", 1)[1])]
                issue.update(body)
                return issue
            number = 100 + len(self.issues)
            self.issues[number] = issue_of(number, body["body"], body["labels"], title=body["title"])
            return self.issues[number]
        if "/issues?" in path:
            assert "creator=github-actions%5Bbot%5D" in path and "state=open" in path, path
            return [[i for i in self.issues.values()
                     if i["state"] == "open" and i["user"]["login"] == "github-actions[bot]"]]
        if "/pulls?" in path:
            return [self.pulls]
        return self.issues[int(path.rsplit("/", 1)[1])]


def issue_of(number, body, labels, *, title="Patch: x", author="github-actions[bot]", state="open"):
    return {"number": number, "title": title, "body": body, "state": state, "user": {"login": author},
            "labels": [{"name": name} for name in labels]}


def weekly(number=7, *labels, **more):
    """A language's weekly issue as an earlier run left it."""
    more.setdefault("body", "<!-- weekly-translations:es -->\nold list")
    return issue_of(number, more.pop("body"), labels or translations.LABELS, **more)


def run(github, listing=BEHIND, *, dry_run=False, languages=None):
    languages = languages or {"es": "Español"}
    batches = {tag: translations.batch(tag, listing.replace("es: ", f"{tag}: ", 1)) for tag in languages}
    with mock.patch.object(translations, "gh", github):
        return translations.hand_over("o/r", languages, batches, TEMPLATE, "https://run", dry_run=dry_run)


class HandOverTests(unittest.TestCase):
    def test_a_language_with_words_gets_one_issue_and_a_second_run_opens_no_other(self):
        github = GitHub()
        self.assertEqual(run(github), ["es: 3 entries, 42 words; opened #100"])
        opened = github.issues[100]
        self.assertEqual([label["name"] for label in opened["labels"]],
                         ["patch", "bot:build", "difficulty:medium", "priority:low"])
        self.assertTrue(opened["title"].startswith("Patch: Español (es) "))
        for part in ("**3 missing or outdated entries, 42 English words**", "https://run", 'outdated card core-001 "Big D"',
                     'missing interface sentence "Go back"', "--lang es --out"):
            self.assertIn(part, opened["body"])
        self.assertNotIn("leftover card core-000", opened["body"])
        self.assertEqual(re.findall(r"<!-- .*? -->", opened["body"]), ["<!-- weekly-translations:es -->"])

        self.assertEqual(run(github), ["es: 3 entries, 42 words; rewritten #100, which still waits"])
        self.assertEqual(list(github.issues), [100])

    def test_each_language_has_its_own(self):
        github = GitHub([weekly()])
        run(github, languages={"es": "Español", "zh-TW": "繁體中文"})
        self.assertEqual(sorted(translations.language_of(i) for i in github.issues.values()), ["es", "zh-TW"])

    def test_none_for_a_language_that_is_up_to_date(self):
        leftover = ("es: 0 missing (0 cards, 0 terms, 0 card sentences, 0 interface sentences; 0 words), 0 outdated"
                    " (0 words), 1 leftover\n  leftover card core-000\n")
        for listing in (CURRENT, leftover):
            github = GitHub()
            self.assertEqual(run(github, listing), ["es: up to date, no issue"])
            self.assertEqual(github.writes, [])

    def test_a_waiting_one_is_rewritten_with_its_plan_kept_and_no_label_added(self):
        waiting = weekly(7, "patch", "bot:build", "bot:planned", body=f"<!-- weekly-translations:es -->\nold list\n\n{PLAN}\n")
        github = GitHub([waiting])
        run(github)
        self.assertEqual(github.writes, [("PATCH", "repos/o/r/issues/7")])
        self.assertNotIn("old list", waiting["body"])
        self.assertIn("core-002", waiting["body"])
        self.assertTrue(waiting["body"].endswith(f"\n\n{PLAN}\n"))
        self.assertEqual([label["name"] for label in waiting["labels"]], ["patch", "bot:build", "bot:planned"])

    def test_a_waiting_one_closes_once_nothing_is_left(self):
        github = GitHub([weekly()])
        self.assertEqual(run(github, CURRENT), ["es: up to date; closed #7"])
        self.assertEqual(github.issues[7]["state"], "closed")

    def test_one_a_run_or_a_person_has_taken_is_left_alone(self):
        for label in ("bot:planning", "bot:building", "bot:pr-open", "bot:blocked", "squishy:build", "human",
                      "human required"):
            for listing in (BEHIND, CURRENT):
                with self.subTest(label, listing=listing[:20]):
                    github = GitHub([weekly(7, "patch", "bot:planned", label)])
                    self.assertIn(f"#7 left alone, it is `{label}`", run(github, listing)[0])
                    self.assertEqual(github.writes, [])

    def test_a_language_whose_bot_pull_request_is_open_is_left_alone_even_with_its_issue_closed(self):
        pulls = [{"number": 9, "head": {"ref": "bot/issue-7"}}, {"number": 10, "head": {"ref": "claude/other"}}]
        for state in ("open", "closed"):
            github = GitHub([weekly(state=state)], pulls)
            self.assertIn("#9 is open for it", run(github)[0])
            self.assertEqual(github.writes, [])
        # Another issue's pull request holds no language.
        github = GitHub([issue_of(7, "Something else", ["patch"], state="closed")], pulls)
        self.assertIn("opened #", run(github)[0])

    def test_an_issue_somebody_else_opened_is_never_taken_for_ours(self):
        github = GitHub([weekly(author="stranger")])
        self.assertIn("opened #101", run(github)[0])
        self.assertIn("old list", github.issues[7]["body"])

    def test_a_dry_run_writes_nothing(self):
        for issues, listing, said in (([], BEHIND, "opened an issue"), ([weekly()], BEHIND, "rewritten #7"),
                                      ([weekly()], CURRENT, "closed #7")):
            github = GitHub(issues)
            self.assertIn(f"(dry run) would have {said}", run(github, listing, dry_run=True)[0])
            self.assertEqual(github.writes, [])


class DescriptionTests(unittest.TestCase):
    def test_a_long_list_is_cut_at_a_line_to_fit_an_issue(self):
        lines = [f'missing card core-{n:05} "A card with a name"' for n in range(8000)]
        found = translations.Batch(len(lines), 92_000, lines)
        for plan in ("", "<!-- jackioh-bot:plan -->" + "p" * 45_000 + "<!-- /jackioh-bot:plan -->"):
            text = translations.description("es", "Español", found, TEMPLATE, "https://run", plan)
            self.assertLessEqual(len(text), translations.BODY_LIMIT)
            self.assertIn(plan, text)
            shown = re.findall(r"^missing card .*$", text, re.M)
            self.assertGreater(len(shown), 100)
            self.assertEqual(shown, lines[:len(shown)])
            self.assertIn(f"…and {8000 - len(shown)} more, cut to fit an issue", text)
            self.assertIn("**8,000 missing or outdated entries, 92,000", text)

    def test_a_sentence_with_backticks_stays_inside_the_block(self):
        self.assertEqual(translations.fenced(['missing interface sentence "```"'], 100),
                         '````text\nmissing interface sentence "```"\n````')


class ListingTests(unittest.TestCase):
    def test_a_listing_it_cannot_read_stops_the_run(self):
        for listing in ("", "fr: nothing missing or outdated\n", "es: 3 missing\n", BEHIND.replace("2 missing", "3 missing")):
            with self.subTest(listing[:30]), self.assertRaises(ValueError):
                translations.batch("es", listing)

    def test_a_language_with_no_file_yet_counts_whole(self):
        found = translations.batch("es", BEHIND.replace("es: ", "es: no file yet; "))
        self.assertEqual((found.entries, found.words), (3, 42))


class LiveTests(unittest.TestCase):
    TAGS = 'export type Locale = "en" | "zh-CN" | "es" | "fr";'
    LOCALES = """export const LOCALES = {
  en: { name: "English", load: () => Promise.resolve({}) },
  "zh-CN": {
    name: "简体中文",
    // hidden: true would hide it.
    load: async () => {
      const [dictionary] = await Promise.all([]);
      return dictionary;
    },
  },
  es: { name: "Español", load: fromData("es") },
  fr: {
    name: "Français",
    hidden: true,
  },
} as const satisfies Record<Locale, LocaleSpec>;
"""

    def test_a_hidden_language_and_english_are_left_out(self):
        self.assertEqual(translations.live(self.LOCALES, self.TAGS), {"zh-CN": "简体中文", "es": "Español"})
        self.assertIn("fr", translations.live(self.LOCALES.replace("    hidden: true,\n", ""), self.TAGS))

    def test_a_list_it_cannot_read_whole_stops_the_run(self):
        for locales in ("", self.LOCALES.replace("  es: {", "  es: spec({"), self.LOCALES.replace('name: "Español", ', "")):
            with self.assertRaises(ValueError):
                translations.live(locales, self.TAGS)

    def test_the_clients_own_list_reads_whole(self):
        found = translations.live(translations.LOCALES_FILE.read_text(encoding="utf-8"),
                                  translations.TAGS_FILE.read_text(encoding="utf-8"))
        self.assertIn("zh-CN", found)
        self.assertNotIn("en", found)


class WorkflowTests(unittest.TestCase):
    def test_it_runs_weekly_and_writes_with_the_runs_own_token(self):
        text = WORKFLOW.read_text(encoding="utf-8")
        self.assertRegex(text, r'(?m)^  schedule:\n    - cron: "[1-9]\d? \d+ \* \* [0-6]"$')
        self.assertIn("GH_TOKEN: ${{ github.token }}", text)
        self.assertNotIn("secrets.", text)
        self.assertIn("translations.py live", text)
        self.assertIn('translations.py file "$RUNNER_TEMP/lists"', text)


if __name__ == "__main__":
    unittest.main()
