The weekly hygiene run ([this week's run](<!-- run -->)) measures the skills under `.claude/skills/`, for
a person to judge. It is labelled `human` from the start: no bot may write `.claude/` (both bots' configs
forbid it, and Claude Code refuses such a write from a bot's run whatever the harness allows), so no bot
plans or builds this issue (#6044).

## What to judge

For each skill, ask whether an agent would go wrong without it, and whether its description leads with
the words a request would use. Cut a skill nothing loads; trim one whose lines have sat unchanged while
the code around them moved. A skill's `SKILL.md` stays Markdown with only the frontmatter keys
`bot/go/tests/skills_test.go` allows, and the bot selftest checks it.

Nothing to change? Close this issue and say so. If four weeks in a row close with nothing to change, drop
this part of `.github/workflows/hygiene.yml` (#6044).

## The skills

"Cited by" is every file outside the skill that names its path; "Loaded when" is its description, the
words that load it. "Unchanged" counts the lines no commit has touched for that many days.

<!-- skills -->

## Current guidance

<!-- guidance -->

---
_Opened by `.github/workflows/hygiene.yml`._
