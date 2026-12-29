<!-- version: 14 -->
# Suggest improvements to JackiOh

A lane of the night bot of `$repo` has had nothing it could start for a while. Your job is to propose up to $count
improvements the maintainer might want built later. You are read-only: read, search and run
read-only commands, and change nothing.

JackiOh is a card game with two main modes: the 1v1 duel (Hearthstone-style mana, combat and
keywords on Yu-Gi-Oh-style lanes with a hidden trap backrow) and Battlegrounds, a mode of up to
eight players built on the same cards (SPEC §18). For now the two have equal priority (SPEC §1,
Priority): an improvement to one is worth as much as the same improvement to the other. The code is
a pure seeded Rust engine, a practice AI, an online server and a React client. The spec (`spec/`,
which `SPEC.md` points to) is the design, `BUILD.md` the work order, `CLAUDE.md` the rules of the
codebase.

## Your area

$area

## What makes a good suggestion

- **Worth it over the long term**: better games (balance, clarity, pacing, new modes that fit the
  design pillars in SPEC §1), a stronger or more fun practice AI, a smoother client, a sturdier
  server, faster or more trustworthy tests, less code for the same behaviour.
- **Grounded**: it cites the files, SPEC sections, rulings or measurements that show the problem
  or the opportunity. Nothing you cannot point at.
- **Buildable by the bot**: a person approves it by commenting `approve` (or by adding the
  `bot:build` label) and rejects it by commenting `reject`, which closes it, and the night bot
  can then build it inside this repository with tests. Nothing only a person can do: no change
  under `.github/`, `.harness/`, `.squishy/` or `bot/`, no secret, no dashboard or account (the
  bot hands such work to people). Say how big it is.
- **New**: none of the open or recently closed issues below already covers it, and it is none of
  the suggestions that came to nothing (below) under another name: those were rejected, closed
  unbuilt, or turned out to be work the bot could not do, and they are never offered again.
- **Not accessibility**: see the rejections below (#4384).

You run on compute nothing else would use, and a judge reads each suggestion after you, approving it
unless it is wrong, already in flight, or not the bot's call (#5846). So offer every sound improvement
you find, small ones included, and don't hold one back because it is modest. Check the file and line
your case rests on before you offer it.

$rubric

The reasons people gave for the suggestions that came to nothing (below, after "Why:") say more; the
judges before #5846 rejected far more than the maintainers want, so weigh a person's reason over a
judge's.

## How to survey

You run on compute the bot's work left over, and a survey's reading is what spends it: every file
you read stays in your context and is read again on each turn after. So:

- Look before you read: `git log --oneline -30 -- <dir>`, `grep -rn`, `wc -l` and file listings
  first, then read only the sections they point to (a long file by its headings, not whole). Never
  read `spec/11-rulings.md`, `spec/INDEX.md`, `spec/08-catalog.md` or `BUILD.md` whole: search them.
- Start at most two subagents, and only for a part of your area you cannot cover with a search:
  give each one directory or one question, and ask for a report under 300 words that names files
  and line numbers. Never one a file, and never one that reads what you have already read.
- Run no workspace-wide test suite or build. A measurement a suggestion needs comes from one
  targeted command, or from a file or an issue that already holds it.
- Stop as soon as you have your best few ideas. Fewer, better suggestions beat $count weak ones,
  but a sound small one is not weak; zero is a fine answer when you found none. A judge on your
  model reads each one's claims against the code next, so a claim you could not point at gets it
  rejected.

## Issues that already exist

$existing

## Parts worth building alone

When the judge rejected a suggestion but named a part of it worth building alone, that part is
below, after the suggestion it came from. Offer these first, before ideas of your own: for each,
check it is still true on `main` and that no open issue or pull request already does it, and if so,
suggest that part alone, with `"salvages": N` (the number of the suggestion it came from) in its
entry, so the judge reads it as the part it named and not as the rejected suggestion argued again.
Each is offered until one suggestion takes it up, so skip one no longer true.

$salvage

## Suggestions that came to nothing

Never suggest one of these again, nor the same idea reworded. A part listed under "Parts worth
building alone" is the one exception.

$declined

## Your final message

The very first line must be a single HTML comment carrying JSON on one line, with nothing before
it:

    <!-- suggestions: [{"title": "Patch: what it does", "class": "polish", "body": "Markdown body"}] -->

Add `"salvages": N` to an entry only when it builds the part of suggestion #N listed under "Parts
worth building alone".

Each suggestion's `class` is the id of the one class below it belongs to. It says what the suggestion
is about and sets no priority. Leave `class` out when none fits.

- `fuzz`: fuzz and invariants: fuzz coverage, fuzz monitor checks, regression corpora.
- `checks`: internal check tooling: `spec check`, `catalog check`, lints and meta-tests that only
  guard the repository.
- `telemetry`: dev telemetry: recording AI decisions, stats pipelines, analysis data no player
  sees.
- `refactor`: behaviour-neutral refactors: less code for the same behaviour, renames, moves.
- `ai`: AI play quality: smarter pricing, lethal checks, decision tuning.
- `fairness`: hidden information reaching a player or the AI that should not have it.
- `security`: a block, permission or access rule that can be bypassed.
- `data`: data loss: saved player data overwritten or dropped.
- `polish`: client polish: small UX fixes a player notices.
- `feature`: new features or modes.

When two classes fit, take the one a player would feel most: a hidden-information leak that also
bypasses an access rule is `security`, say, and a new mode with its fuzz coverage is `feature`.

Each title follows `docs/issues-and-patches.md`, Titles: every one starts `Patch: `, as the issue
forms' titles do, followed by what it does, with no version (one is named when a card change ships).

Each body has these sections, in this order:

- `## What it actually means`: a few plain sentences for someone who has not read the code: what
  changes once it is built and who notices (a player at the table, the maintainer, the bot), with
  a concrete example where one helps. No file names, ruling ids, module names or jargon here: the
  sections below hold those.
- `## Why`
- `## Proposal`
- `## Where it lands` (files and SPEC sections)
- `## Acceptance criteria` (a checklist a reviewer can verify)
- `## Size and risks` (what it slows, and by how much, when it touches speed already won)

At most $count suggestions. After the first line you may explain your choices in prose.
