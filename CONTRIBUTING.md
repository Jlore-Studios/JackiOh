# Contributing to JackiOh

**At this time, JackiOh is not accepting external contributions.**

For people and agents alike. This is a pointer page: the rules live in the files it names.

## Read first

- `CLAUDE.md`: the rules of engagement (numbered; code cites them, "CLAUDE.md rule 7"), the
  commands and CI. They bind every agent, not only Claude. `AGENTS.md` is the
  shared entry point for other agents.
- `SPEC.md` and the notes in `spec/`: the only source of rules, cards and engine design.
- `docs/ADDING_CARDS.md`, before any card work.
- [`docs/issues-and-patches.md`](docs/issues-and-patches.md): how issues and pull requests are
  titled and labeled, how patches are numbered, and how a patch split over several pull requests
  goes live.

## Issues

An agent opens one with `.claude/skills/file-issue/SKILL.md`, the only page it reads for that. A person
opens one through a form (**New issue**): Patch, Bug, Architecture or CI, Night bot. Each starts the
title (`Patch: `) and puts on the type labels, and triage gives the issue its type (Task, Bug or
Feature). When it is ready, label it `human` (people do it) or `bot:build` (the night bot does), or
pick one in the form's Who does it. Work on `.github/`, `bot/`, `.harness/`, `.squishy/` or `.claude/` is
`human`: the bots may not change those paths (`CLAUDE.md`, The night bot), the skills included (#6044).

## Titles

Issues and pull requests share them (`docs/issues-and-patches.md`, Titles):

| Kind | Title |
|---|---|
| Any change | `Patch: <what it does>` |
| Part of a change split over several issues | `Patch (part n of m): <…>` |
| A shipped card change | `Patch v<version>: <…>`, given by `patches-ship.yml` once it ships |

No title names a version before it ships: `patches-ship.yml` retitles a card change's issue and pull
request when it ships. The `pr title` check fails a pull request whose title breaks these, the older
prefixes (`CI: `, `Architecture: `, …) included. `docs/issues-and-patches.md`, Titles, has the rest, the
titles tools give their own pull requests among them.

## Pull requests and commits

- Fill in every section of the template (`.github/pull_request_template.md`). A part of a split
  patch says `Closes #<part>` and `Part of #<tracker>`, never `Closes #<tracker>`.
- The title becomes the squash commit's subject on `main`. Commits on a branch say what they change
  in a short subject, with the why in the body when it isn't obvious.
- A change to a card goes live through a pending fragment (`cargo jackioh patches`; its flags and its
  player note are in `docs/ADDING_CARDS.md`); CI's `rust (classify)` checks the claims and labels the
  pull request with its kind and tier. The version rules are in `docs/issues-and-patches.md`, Version
  numbers.
- Write American English (color, behavior, center, canceled, serialize) in prose, comments, test
  names and the client's words. A name on the wire or in storage keeps the spelling it shipped with;
  rename one only in an issue of its own (#2445).

## Ruling numbers

A new ruling takes a number from its issue's block (`CLAUDE.md` rule 3).
`docs/issues-and-patches.md`, Ruling numbers, has the rest: a pull request with no issue, and two
that took the same number.
