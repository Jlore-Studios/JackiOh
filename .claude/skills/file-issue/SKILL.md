---
name: file-issue
description: >
  Open a JackiOh GitHub issue: a night bot issue, a Squishy issue, a bug, a patch or a task for people.
  Use when someone says "make a night bot issue", "file an issue", "open an issue for this", "queue this
  for the bot" or "have the bot do it". It holds everything filing needs, so read nothing else first.
---

# File an issue

**This page is all you read.** Do not open `docs/issues-and-patches.md`, `bot/README.md`, the issue forms,
the spec or the code first: the bot's planner reads those when it plans the issue. Look something up only
when the request can't be understood without it. Don't ask the person to confirm a request that is clear.

## 1. Look for a duplicate (one call)

```sh
gh api -X GET search/issues -f per_page=10 --jq '.items[]|"#\(.number) \(.title)"' \
  -f q='repo:Jlore-Studios/JackiOh is:issue is:open in:title <two or three key words>'
```

If one already asks for the same thing, give the person its link instead of filing a second.

## 2. Create it (one call)

Set every label here, `bot:build` included: it queues the build as the issue opens. Triage then adds the
issue type, and the assignees for `human`.

```sh
gh api repos/Jlore-Studios/JackiOh/issues --jq .html_url \
  -f title='Patch: <what it does>' \
  -f 'labels[]=patch' -f 'labels[]=difficulty:medium' -f 'labels[]=bot:build' \
  -F body=@- <<'BODY'
<What happens today and what should happen instead, and why. Name the cards, screens, runs or issues the
person named, and quote their words where the wording matters.>

**Wanted**
- <one behavior per line>

**Done when**
- <what a test or a look at the screen can check>
BODY
```

**Title:** `Patch: ` and a short phrase for what it does, for every kind of issue. Never a version.

**Labels:** one from each of the first three rows, and the last only when asked for.

| Pick | Label |
|---|---|
| What it changes | `patch`: the game (cards, rules, the client, the server). `architecture`: the repository, tooling, CI, deploys. `night bot`: the bots themselves, not merely work for them |
| Who does it | `bot:build`: the night bot, for "a night bot issue". `squishy:build`: Squishy, when named. `human`: people. If the person didn't say who, add none and tell them it is not queued |
| How hard | `difficulty:hard`: engine rules, the AI, design across crates, a migration, or about 40 files or more. `difficulty:medium`: the rest. Torn, take hard |
| How soon | `priority:high`, `priority:medium` or `priority:low` |

**A bot can't change** `.github/`, `.harness/`, `.squishy/`, `bot/` or `.claude/`, nor use a secret, a
dashboard or an account. Work that needs only those is `human`, even when the person said "night bot": tell
them why. When only part of it does, file that part as its own `human` issue.

**Body:** the issue is the builder's spec, and a bot never asks a question back.

- For a bug, say how to make it happen, or give the match, run or screenshot that shows it.
- Say what the person decided and what they ruled out. Leave out how to build it, unless they said.
- Mark a guess of yours as a guess. Never invent a card's numbers or a rule: say it is left to the builder.
- `Blocked by #125` on its own line holds the build until that issue closes.
- A pass over every card is `difficulty:hard`, and names its proof (a table with a row and a verdict per
  card) and its measure (a length, a list of terms).
- No secrets and no personal details: the repository is public.
- End with the usual footer for a post written by Claude, if your session adds one.

## 3. Reply

The link, who it is queued for, and anything you guessed. Filing leaves no handoff comment.

Only a change that needs several pull requests in order needs more: `docs/issues-and-patches.md`, the
section "A patch that takes several pull requests".
