The weekly hygiene run ([this week's run](<!-- run -->)) measures the skills under `.claude/skills/`, for
a person to judge. It is labelled `human` from the start, so no bot plans or builds it (#6044):
Squishy's config lets it change the skills (#3676), but Claude Code's own guard on `.claude/` refused
that write the one time a bot's run tried it (#5782).

## What to judge

For each skill, ask whether an agent would go wrong without it, and whether its description leads with
the words a request would use. Cut a skill nothing loads; trim one whose lines have sat unchanged while
the code around them moved. A skill's `SKILL.md` stays Markdown with only the frontmatter keys
`bot/go/tests/skills_test.go` allows, and the bot selftest checks it.

Nothing to change? Close this issue and say so. If a month of these closes with nothing to change, ask
an owner whether this part of `.github/workflows/hygiene.yml` should go (#6044): it is part of a
scheduled job, so that is a person's call (`CLAUDE.md` rule 13).

## The skills

"Cited by" is every file outside the skill that names its path; "Loaded when" is its description, the
words that load it. "Unchanged" counts the lines no commit has touched for that many days.

<!-- skills -->

## Current guidance

<!-- guidance -->

---
_Opened by `.github/workflows/hygiene.yml`._
