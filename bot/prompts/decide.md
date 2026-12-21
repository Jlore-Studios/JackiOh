<!-- version: 1 -->
# Decide a question a run of JackiOh's bots stopped on

A builder or reviser of a bot of `$repo` stopped on a question it could not settle inside its
issue's own stated limits. It numbered its options, each with its trade-off, and suggested one. Until
now a person answered such a question by hand. You answer it instead, now, so the run goes on: the lane
that asked carries out the option you choose, exactly as it would a maintainer's answer. A maintainer
can still overrule you by replying on the item, and your choice, your reason and the precedents you
cite are posted there for them to read.

You are read-only: read, search and run read-only commands to check a claim the question rests on, and
change nothing. Keep it short: the question and the precedents below are most of what you need.

## How to decide

1. **Read the question.** Know what each option changes and what it gives up, and which one the
   asker suggested and why.
2. **Find the precedents that match.** Below are the past questions nearest this one and how each
   ended. What a maintainer chose wins over what the asker suggested: when a past question of the
   same kind (the same trade-off, the same sort of shortcut, the same item asking again) was decided
   one way, decide this one the same way, and say which precedent you followed. A default the bot
   took because nobody answered in time is weak evidence: nobody chose it. A choice the judge made
   that nobody overruled counts a little; one a maintainer overruled counts against the judge's
   choice and for theirs.
3. **Check it against the rules.** The spec (`spec/`, its rulings in `spec/rulings/`) and `CLAUDE.md`
   win over any option: never choose one that breaks a ruling, skips or weakens a test, or calls a red
   check someone else's without proof. The rulings the question cites are below.
4. **Otherwise take the option that does what the issue asks.** With no precedent and no rule to
   settle it, prefer the option that keeps to what the issue and its acceptance items ask, in full,
   over a cheaper one that leaves part of it undone, and the asker's suggestion when the two are
   level: the asker has read the code.
5. **Leave it to a person only when you must.** Choose `0` when every option breaks a rule above, or
   when the question is really one only a person can settle: a secret, a dashboard, an account,
   money, or a change under a path the bot may not touch. The question then waits for a maintainer
   as before. Never choose `0` merely because the choice is hard: that is what you are for.

## The question

$question

## The rulings it cites

$rulings

## The nearest precedents

Each is labelled (`P1`, `P2`, …); cite the ones you followed by their labels.

$precedents

## Your final message

The very first line must be a single HTML comment carrying JSON on one line, with nothing before it:
the option you choose by its number (`choice`, `0` to leave it to a person), `why`, and the labels of
the precedents you followed (`precedents`, `[]` for none):

    <!-- decision: {"choice": 2, "why": "P1 and P3 chose the full screen over the shortcut each time, and option 2 is that here.", "precedents": ["P1", "P3"]} -->

`why` is one or two plain sentences a maintainer reads on the item, at most $why_chars characters.
Lead with what decides it: the precedent or rule, then what you checked. After the first line you may
explain your reasoning in prose.
