# Issues and patches

How an issue is titled and labeled, how a patch is numbered, and how a patch that takes several
pull requests is split up. It binds people and agents alike. The night bot's own `bot:*` labels are
in [`bot/README.md`](../bot/README.md#labels), the live labels a run puts on the item it holds
among them, one at a time by the kind of run (`bot:planning`, `bot:splitting`, `bot:building`,
`bot:revising`, `bot:fixing-ci`, `bot:resolving` for a merge conflict's resolution (#2948),
`bot:reviewing`; they replaced the retired working label in #2748),
`bot:merging` on a bot pull request whose auto-merge is on, `bot:waiting` on an item held for the
subscription that owns it, `bot:waiting-turn` on an approved draft waiting for an overlapping
pull request ahead of it to merge (#2948), and `bot:main-red` on a bot pull request red only where
`main` is red too, which gets no CI fix until `main` is green (#6048), and Squishy's `squishy:*`
ones (the same, plus its modes `squishy:split` and `squishy:split-bot`, and a split's parent,
`squishy:tree`) in [its section](../bot/README.md#squishy).

Open an issue through one of the forms **New issue** lists (`.github/ISSUE_TEMPLATE/`: Patch, Bug,
Architecture or CI, Night bot): each starts the title (`Patch: `), puts on the type labels and asks
for what a builder needs. Its Difficulty, Priority and Who does it dropdowns become the
`difficulty:*` and `priority:*` labels and `bot:build` (the night bot) or `human` (people), as a
person would set them by hand, and triage gives the issue its type (Task, Bug or Feature) as it
opens (`triage.yml`). "Decide later" leaves who does it to you. A pull request starts from
`.github/pull_request_template.md` ([Pull requests](#pull-requests)). `CONTRIBUTING.md` is the short
version of this page for people and agents.

## Labels

Every issue carries at least one type label:

| Label | For |
|---|---|
| `patch` | A numbered release of the game: cards, rules, the client, the server's features |
| `major version` | A `vX.Y.0` release that changes the game or the codebase broadly enough to bump the minor or major version (v0.2.0, v0.3.0, v1.0.0), and each of its parts |
| `architecture` | The repository, tooling, CI, deploys and agent setup |
| `night bot` | The night bot and Squishy themselves: `bot/`, `.harness/`, `.squishy/` and their workflows |
| `tracking` | A tracker, the production issue (beside `production merge`) and the status issues (the night bot's status issue, #148, and its usage issue, #2749): the bots may comment on one and rewrite their own, but never queue, plan, build or split it, whatever else it is labelled. The night bot puts it on its status issue and on the open production issue itself (#2748) |
| `production merge` | The production issue `promote-production.yml` keeps open (`Production: …`, with the queue of what is not live yet; a fresh one takes over each week, and the closed ones are its history) and the pull requests that promote main into production, which the super run tests. The workflow retitles the issue and comments on it, opens and merges the pull requests, and finds the open issue by this label, so leave it on, and leave its titles to the workflow. It also labels them `human` and assigns both people. Production moves by itself on each super run on the `_staging` branch that passes every gating job (each move of `_staging` starts one), at most every six hours and at least once a day (#6016), and sooner on a comment: `/promote [sha]`, `/skip-super <reason>` (the emergency way, past the super run) and `/cancel` (`docs/deploy-cloudflare.md`, section 2.1); `_staging` moves by itself every six hours to main's newest green commit (`promote-staging.yml`, #3275), and holds still while the super run on it is red, until the night bot's fix closes its issue |

A pull request also gets its **kind** and, for a card change, its **tier** from the classifier
(`cargo jackioh classify`, R1365000), which CI's `rust (classify)` puts on and keeps up to date with
every push (#1370); not a promotion into production, whose commits each had theirs on main (#3317). Nothing else sets them, and no label overrides the classifier:

| Label | For |
|---|---|
| `kind:cards` | It changes how a card plays (its data, its script, or an engine rule its games meet), its words, or how it looks (`apps/web/src/cards/`, R2529000) |
| `kind:ai` | It changes the practice and ladder AI's decisions |
| `kind:app` | It changes the client or the server, what players see and use |
| `kind:internal` | CI, the bots, tooling, docs, tests or a refactor |
| `tier:major` | A set ships: the next `v0.X.0` |
| `tier:micro` | Any other card change, whatever its size, its words alone or how cards look: the next letters, rolled up by the day's patch |
| `tier:patch` | The day's patch (`patches cut`, R3944000). No pull request is labeled it: the cut opens its own promotion |

The type labels stay for routing (the night bot's sweeps and the forms read them), though a `Patch:`
title names none.

The bots put these on for a person to act on; both bots share them (no `squishy:` copy):

| Label | For |
|---|---|
| `dequeued` | A pull request the merge queue took out without merging, whoever opened it and whatever took it out (a red or stuck build, a conflict, the night bot's evacuation, a person): `dequeued.yml` puts it on as the queue drops it, and an hourly sweep for one a conflict kept the event from (#7214). It comes off when the pull request is queued again, so the open ones carrying it are those that fell out and are not back in |
| `ready for merge` | A bot pull request its reviews approved that waits for a person to merge it: a path only a person reviews (`review_paths`), a migration that loses data (an `UPDATE` with no `WHERE` counts, #3009) or changes access, a new package, `main`'s protection, or GitHub refusing auto-merge; its comment names why (#2986) |
| `person merges` | The bot builds and reviews it, but a person merges its pull request |
| `origin: suggestion` | A suggestion the night bot opened that its judge approved, and the pull request built from it: it stays after `bot:suggestion` comes off, so the bot's own ideas can be told from people's (#8575) |
| `needs decision` | A bot asks a person to decide, and carries the answer out (#2986, #3009): a question, beside `bot:blocked`, whose comment explains the problem, numbers the options with their trade-offs, names the one it suggests and says how to answer. Setting it assigns `decision_assignees` (both people). A trusted person's reply (a number, or their own words; not a command) queues it again on the lane that asked, with the reply as the decision; with none, the bot goes ahead on its suggestion after `decision_wait_hours` (24 hours; a question with no suggestion never does), filing each other option as an issue for a person to approve. It comes off, with the people it assigned, then, when a person queues it with a command, and when the item closes. Never on a hand-over (`human required`). The status issue (#148) lists each at its top |
| `human required` | The bot decided it cannot do this (a change to `bot/` or `.github/`, a secret, a dashboard, an account): people do it. The bot archives its work on it (its pull request goes back to a draft with auto-merge off, and nothing of the bot's takes the item up), and its summary says why, where the work is and what a person must do; taking the label off and queueing it hands it back. The status issue (#148) lists each below the decisions |

The types can combine. A major version that changes the game is `major version` and `patch`, and a
patch whose work is all tooling (the codebase pass) is `patch` and `architecture`. The
`difficulty:*` labels (`medium`, `hard`: the weakest model tier that may plan, build and approve
it; `hard` is Claude Opus's alone), `human` (people do it, such as a decision or any change to `bot/`,
`.harness/` or `.github/`; the bot never queues, plans, builds or labels it), the `priority:*`
labels (the bot's pickup order) and the `bot:*` labels (the queue's, the live labels of a run
that holds an item, `bot:merging`, `bot:waiting`, `bot:waiting-turn` and the rest) are separate. Never add `bot:build` while
retitling or relabeling, because it queues a build.

Every label, with its color and description, is listed once, in `bot/go/internal/config`'s
`Labels`: the sweep creates one the repository lacks and deletes one it retired
(`RetiredLabels`), first moving the retired working label to the live label of the run that holds
the thread, on every thread, and `harness setup` also
restores a changed one.

**Who does an issue: one label each.** `bot:build` hands an issue to the night bot, which queues it;
so does assigning the bot or commenting `/harness build`. `human` hands it to people: triage
assigns MaxGoetzmann and jgoetzmann, unassigns the bot and takes the bot's queue labels off, and
the bot never touches it again (#664). A suggestion the bot opened (`bot:suggestion`) is approved
the same way: queue it, and `bot:suggestion` comes off; close it to say no. One its judge approved
also gets `origin: suggestion`, which stays, and its pull request carries it.

**How hard it is.** A person may set a `difficulty:*` label, and the bot never changes it.
Otherwise the night bot's planner rates the issue when it plans it, and it counts as medium until
then: **hard** for engine rules, the AI, design across crates, a migration, or about 40 files or
more; **medium** for the rest. Torn between the two, take the harder. A medium issue is planned,
built and approved by a medium model (Muse, Gemini, GPT or Sonnet; the approval that ships it may
be its own builder's lane's, 2026-11-02, but not a Muse approval of a Muse build, #8157), a hard one
by Claude Opus alone. The easy difficulty was
retired in #2748: an issue that still says easy is medium. Triage
gives no difficulty beyond the form's answer. Every ten minutes the sweep labels what is left bare
(#735): a planned issue with no difficulty gets `difficulty:medium`, and a bot pull request its
issue's label (or medium); an issue still waiting for its plan is left to the planner. An agent
that opens an issue labels it itself (`CLAUDE.md` rule 11). Three failures of an issue's own raise it a step (`bot/README.md`, Rating,
strikes and the step up).

## Issue type

Every issue also has one of the organization's issue types, which are not labels:

| Type | For |
|---|---|
| Task | A specific piece of work: most patches, tooling, docs |
| Bug | Something that behaves wrongly: a rule, a card, a crash, a failing job |
| Feature | Something new for players or for the team: a mode, a screen, a system |

A pull request has no type.

## Titles

| Kind | Title |
|---|---|
| Any change | `Patch: <what it does>` |
| A shipped card change | `Patch v<version>: <what it does>`, which `patches-ship.yml` gives its issue and its pull request once the version ships |
| Part of a change split over several issues | `Patch (part n of m): <what it does>`, a sub-issue of its tracker |
| A tool's own pull request | `patches ship: v0.3.18`, `patches cut: v0.6.3` (the day's patch, alone or after a ship's versions as `patches ship: v0.6.2c; patches cut: v0.6.3`), `Promote main to production: …`, `Revert "…"` |

"What it does" is a short phrase, such as `Patch: aimed random casts and the Deft keyword`. No title
names a version before it ships: a card change ships as the next micro, or the next major when it ships
a set ([Version numbers](#version-numbers)), and the issue and the pull request are retitled
`Patch v0.6.3b: aimed random casts and the Deft keyword` when it ships. The day's patch that rolls it up
retitles nothing. A change that ships no card
data never takes a version and keeps its `Patch:` title, unless it changes how cards look or ships a
system the owner names, which take one through a fragment (R2529000). Its kind (Cards, AI, App, Internal) is the
classifier's label on its pull request, never its title's.

A pull request takes the same titles ([Pull requests](#pull-requests)). The older prefixes
(`Patch v0.3.X: …`, `Patch v0.3.Y: …`, `vX.Y.0: …`, `Night bot: …`, `CI: …`, `Architecture: …`) no
longer pass the title check: the title retcon (#1372) retitled every thread to `Patch: `. `ci-duration.yml` finds its open issues by their exact titles (`Patch: CI's <job> job takes over 10 minutes`, one per job, and `Patch: CI's full merge-queue build is over its job or runner-minute ceiling`, #6033), so leave those titles alone, and
leave the `production merge` threads' titles to their workflow. Night bot suggestions
(`bot:suggestion`) are asked for conventional titles; retitle one that arrives without.

## Version numbers

A version is `v0.X.Y` plus letters. Each part has one trigger, and nothing else moves it: no title,
flag or label (#3944, R3944000).

| Part | Name | Made when | What it is | On Patch notes |
|---|---|---|---|---|
| **Major** | `v0.X.0` | a set ships (`SHIPPED_SETS`, R1420): `patches ship` names it at once | a new release line | its own entry: the line's poster, summary and technical changes |
| **Patch** | `v0.X.Y` | once a day, `patches cut`, or by hand (the fast-forward) | every micro since the newest major or patch, rolled into one | its own entry: release art, the micros' notes merged, the micros under it as its snapshots |
| **Micro** | `v0.X.Yb`, `c` … `z`, `aa` … | each merged card change that ships no set, whatever its size | one change, one snapshot | inside the patch that rolls it up; "Since the last patch" until then |

- **The day's patch is the release players read.** `patches-ship.yml` runs `patches cut` at 03:41 UTC,
  after the ship, so its pull request lands before the commit the daily production merge tests
  (`promote-staging.yml`, `super.yml`, `promote-production.yml`). It waits while production does not
  hold the newest major or patch yet, so each patch is one production release, and a day with no micro
  has no patch. Majors and patches get GitHub releases; micros get none (R3944002).
- **Fast-forward.** Actions -> patches ship -> Run workflow with `cut` ticked cuts the day's patch now,
  without waiting for production; `/promote` on the production issue then takes it live sooner. A major
  needs no fast-forward: it is named the moment its set ships.
- **Size never makes a patch.** A balance pass over 15 families, a change 50 cards play differently by,
  a rule every game meets and a system the owner names (`SYSTEM_RELEASES`, R2529000) are each a micro,
  and go out in that day's patch. The classifier still measures size (`cargo jackioh classify`,
  R1365000), but no version follows it: a pull request's tier label is `tier:major` or `tier:micro`.
- **A wrapped set** (`WRAPPED_SETS` in `crates/tools/src/classify.rs`, R2204000) opens no line: the
  owner may wrap a set into the current one, as Training Grounds joined Stinkyscape's v0.5, and its
  arrival is a micro. Wrapping is the owner's call, never a builder's.
- **Letters never run out** (R3631000): after v0.6.3, v0.6.3b … v0.6.3z, then v0.6.3aa … v0.6.3zz and
  v0.6.3aaa. A major or a patch moves the number.
- **Card statistics** (R1367000): a major or a patch opens a new window for every card, the day's patch
  included; a micro opens one only for the families it plays.
- **Before #3944**, a patch was named by size: 15 or more reprinted families (`PATCH_MIN_REPRINTS`,
  R2499000), 50 or more that played differently (`PATCH_MIN_CARDS`, R2455000) or a rule every game met
  (R1366000). Every version up to v0.6.2b keeps the name it shipped with, and the first daily patch rolls
  up v0.6.2b on.

A family is a card with its tokens. A card plays differently when its catalog entry changes a field
other than its wording (`name`, a face's `text`, `refs`, `printedRarity`, `index`), when it is added
or removed, or when its script or an engine rule changes how its games go, which the classifier's
second stage confirms against the base build. Each entry records its `tier`, its `plays` (the
families) and, on a major or patch that rolls micros up, its `includes` in `patches.json`, so readers
never parse a version, and the order of patches is still `patches.json`'s, never a comparison of
version strings (R105, R388).

- **A pull request's claims are checked.** A card change goes live through a pending fragment
  ([A patch that takes several pull requests](#a-patch-that-takes-several-pull-requests), Going
  live). CI's `rust (classify)` fails a pull request when a card plays differently and no fragment
  claims it, or when a fragment claims a play or a rule the base build does not show (R1370000), and
  `patches check` holds every catalog change to exactly one claim (R646) and every `includes` to the
  micros between its entry and the major or patch before it (R3944000).
- **A shipped version never reopens.** Every later change takes a later name.
- **Codebase projects take no version.** `docs/v0.3.0/` (the Rust rewrite) keeps its folder name,
  which code comments cite, but it names a codebase project, not a catalog version.
- **Older names.** #290 renamed the history once (R743): v0.2.4, v0.2.5, v0.2.10, v0.2.11, v0.2.12,
  v0.2.13, v0.2.14, v0.2.14b, v0.2.16, v0.2.16b and v0.2.17 are v0.2.1 to v0.2.7, v0.2.7b, v0.2.8,
  v0.2.8b and v0.2.9, and #88's v0.2.15 is v0.2.10; #85 renamed v0.1.0-r1, -r2 and -r3 to v0.1.0b,
  v0.1.0c and v0.1.0d. Commit messages and older titles keep the names they were written with.

## Version retcon

#1371 (part 7 of #1360, R1371000) renamed every shipped version to what the classifier (R1365000)
would have called it: a major where a set first ships, a patch where 10 or more card families (then
`PATCH_MIN_CARDS`) play differently, a micro for anything smaller or for wording alone. #2455 raised
the bar to 50 for later patches and renamed none (R2455000). `cargo jackioh patches
retcon` computed the map from the snapshots and, from the Rust scripts on, the scripts each patch's own
commits changed, and renamed every name the repository and the database hold. Docs, commit messages,
code comments and the older issue and pull request titles keep the old names; translate them with this
table. Old and new names overlap (the old v0.3.4 is the new v0.2.7b, while the new v0.3.4 is the old
v0.3.12), so read a bare version in an old text as old. A file without the `versions` marker
(`crates/cards/patches/aliases.json` holds the map its readers use) names the old way too.

| Old | New | Tier | Families |
|---|---|---|---:|
| v0.1.0 | v0.1.0 | major | 101 |
| v0.1.0b | v0.1.0b | micro | 3 |
| v0.1.0c | v0.1.0c | micro | 1 |
| v0.1.0d | v0.1.0d | micro | 9 |
| v0.1.1 | v0.1.1 | patch | 19 |
| v0.2.0 | v0.2.0 | major | 270 |
| v0.2.1 | v0.2.0b | micro | 0 |
| v0.2.2 | v0.2.1 | patch | 20 |
| v0.2.3 | v0.2.2 | patch | 19 |
| v0.2.4 | v0.2.2b | micro | 3 |
| v0.2.5 | v0.2.3 | patch | 17 |
| v0.2.6 | v0.2.3b | micro | 1 |
| v0.2.7 | v0.2.3c | micro | 2 |
| v0.2.7b | v0.2.3d | micro | 6 |
| v0.2.8 | v0.2.3e | micro | 1 |
| v0.2.8b | v0.2.3f | micro | 1 |
| v0.2.9 | v0.2.4 | patch | 17 |
| v0.2.10 | v0.2.5 | patch | 37 |
| v0.2.10b | v0.2.5b | micro | 4 |
| v0.2.10c | v0.2.5c | micro | 0 |
| v0.2.10d | v0.2.5d | micro | 2 |
| v0.2.11 | v0.2.5e | micro | 1 |
| v0.3.1 | v0.2.5f | micro | 1 |
| v0.3.2 | v0.2.6 | patch | 75 |
| v0.3.3 | v0.2.7 | patch | 13 |
| v0.3.4 | v0.2.7b | micro | 0 |
| v0.3.5 | v0.3.0 | major | 102 |
| v0.3.6 | v0.3.0b | micro | 0 |
| v0.3.7 | v0.3.0c | micro | 7 |
| v0.3.7b | v0.3.1 | patch | 30 |
| v0.3.8 | v0.3.2 | patch | 19 |
| v0.3.9 | v0.3.2b | micro | 1 |
| v0.3.10 | v0.3.3 | patch | 60 |
| v0.3.10b | v0.3.3b | micro | 4 |
| v0.3.11 | v0.3.3c | micro | 0 |
| v0.3.12 | v0.3.4 | patch | 12 |
| v0.3.13 | v0.3.4b | micro | 7 |
| v0.3.14 | v0.3.5 | patch | 13 |
| v0.3.15 | v0.4.0 | major | 27 |
| v0.3.16 | v0.4.0b | micro | 4 |
| v0.3.17 | v0.4.0c | micro | 3 |
| v0.3.17b | v0.4.0d | micro | 0 |

## The v0.5 retcon

#2532 (R2532000) renamed the v0.5 line a second time, by the tiers the classifier names now: a patch
at 15 or more reprinted families, 50 or more that play differently, or a rule every game meets
(R2455000, R2499000). `cargo jackioh patches retcon --from v0.5.0` computed it, every version before
v0.5.0 kept its name, and the three patches made by a rule alone were measured against their base
builds (1, 1 and 2 of 200 games diverged without a card) and are micros. Ten patches became six.
Docs, commit messages, comments and the older titles keep the names they were written with; translate
a v0.5 name in a text from before 2026-10-30 with this table. A file marked `versions: 2` names the
v0.5 line the old way too, and its readers map it through `aliases.json`'s `marked`.

| Old | New | Tier | Families |
|---|---|---|---:|
| v0.5.0 | v0.5.0 | major | 199 |
| v0.5.1 | v0.5.0b | micro | 24 |
| v0.5.2 | v0.5.1 | patch | 130 |
| v0.5.2b | v0.5.1b | micro | 4 |
| v0.5.3 | v0.5.2 | patch | 122 |
| v0.5.4 | v0.5.3 | patch | 21 |
| v0.5.5 | v0.5.4 | patch | 126 |
| v0.5.6 | v0.5.4b | micro | 20 |
| v0.5.6b | v0.5.4c | micro | 0 |
| v0.5.7 | v0.5.5 | patch | 62 |
| v0.5.8 | v0.5.5b | micro | 9 |
| v0.5.9 | v0.5.6 | patch | 176 |
| v0.5.9b | v0.5.6b | micro | 3 |
| v0.5.10 | v0.5.6c | micro | 6 |
| v0.5.10b | v0.5.6d | micro | 4 |
| v0.5.10c | v0.5.6e | micro | 43 |
| v0.5.10d | v0.5.6f | micro | 0 |
| v0.5.11 | v0.5.7 | patch | 69 |

## The v0.5.13 retcon

#3631 (R3631001) renamed the eight micros R3471000 had put on a new line after v0.5.12z by
R3631000's letters, so they stay on v0.5.12 and only a patch moves its number. `cargo jackioh patches
retcon --from v0.5.13` computes the map: every version before v0.5.13 kept its name, and the eight
are micros, as they were. Docs, commit messages, comments and the older titles keep the names they
were written with; translate one in a text from before 2026-11-10 with this table. The next patch is
v0.5.13 again, so a file marked `versions: 3` names this line the old way, and its readers map it
through `aliases.json`'s `marked`; `versions: 4` is today's.

| Old | New | Tier | Families |
|---|---|---|---:|
| v0.5.13 | v0.5.12aa | micro | 0 |
| v0.5.13b | v0.5.12ab | micro | 0 |
| v0.5.13c | v0.5.12ac | micro | 0 |
| v0.5.13d | v0.5.12ad | micro | 0 |
| v0.5.13e | v0.5.12ae | micro | 0 |
| v0.5.13f | v0.5.12af | micro | 0 |
| v0.5.13g | v0.5.12ag | micro | 0 |
| v0.5.13h | v0.5.12ah | micro | 0 |

## A patch that takes several pull requests

- **Tracker.** One issue, `Patch: <…>`, holds the scope and a checklist of the parts, one line per
  part issue.
- **Parts.** Each part is its own issue, `Patch (part n of m): <…>`, labeled like its
  tracker: `patch`, or `major version` with `patch` if the part changes the game. Add
  `architecture` to a part that is all tooling. Link each part as a sub-issue of the tracker:

  ```
  gh api repos/jgoetzmann/JackiOh/issues/<tracker>/sub_issues \
    -F sub_issue_id=$(gh api repos/jgoetzmann/JackiOh/issues/<part> --jq .id)
  ```

  n is the order the parts are meant to merge in. When a part is added or moved, update m on the
  rest. The night bot holds a part until the parts before it, the same parent's sub-issues, have
  closed (`bot/go/internal/queue`, `WaitsFor`), so a part that is not linked waits for nothing.
- **Pull requests.** A part's PR says `Closes #<part>` and `Part of #<tracker>`, never
  `Closes #<tracker>`. Close the tracker by hand once its last sub-issue is closed.
- **Going live.** A change to a card goes live through a pending fragment:
  `cargo jackioh patches "<title>"` writes `crates/cards/patches/pending/<slug>.json`, named after
  the title, claiming the catalog cards the branch changed. A card whose script or engine rule
  changed how it plays, with no catalog change, is claimed with `--plays <ids>`, and a rule every
  game meets with `--rule`, as `cargo jackioh classify --base origin/main --parent-bin <main's
  jackioh>` names them (R1366000). A change to how cards look is claimed with `--visual`, and a
  system the owner names with `--system <issue>` (R2529000). Cards whose statistics the owner
  restarts with nothing about them changed are claimed with `--restarts <ids>` (R8341012). After the branch merges `patches ship` promotes it, naming it
  the next micro (a major if it ships a set, R3944000), appending it to `patches.json` and bumping the
  catalog version everywhere it lives (`crates/cards/README.md` §6), and the next deploy reseeds the
  database; that day's `patches cut` rolls it into the day's patch. The PR that adds the fragment is the last part, and the patch is
  live when the promotion PR merges. A patch with no card data change is live when its last part
  merges.
- **Until then, players see nothing new.** Every earlier part leaves main playable and unchanged
  for players. Code nothing reaches yet is fine. A changed card, rule or screen waits for the last
  part. The alternative is the one v0.2.0 used: build on an integration branch named after the
  version, keep a draft PR to main open, and land the whole thing as the last part. A new set may
  instead be built on main behind the release gate (R1420), as the Meditative set was (#496,
  `docs/meditative-set.md` M3, shipped by #553) and the Meditative+ set was (#1173,
  `docs/meditative-plus-set.md` MP3, R1178000, shipped by #1187). Its cards are in the catalog but in no pool, deck, list or patch
  until its last part adds the set to `SHIPPED_SETS`, so its parts need no fragment, move no golden
  trace and can merge in any order. Work under the same tracker that players should see as soon as
  it lands is a patch of its own, titled without `(part n of m)`, and goes live when it merges.
- **After it.** Work that shouldn't hold the patch back, such as an e2e spec, an audit or a deploy
  check, can be split off as a part that merges after the version is live, provided it changes
  nothing for players. A change for players after that is a patch of its own.
- **Moving a part.** A part deferred to another version moves under that version's tracker. Unlink
  it and link it to the new tracker, retitle it, and leave a comment saying why.

## A task over every card

An issue that asks for a pass over the whole catalog (every card, every face, every term) is where
a run most easily does less than was asked and still reports it done: #814's first pass shortened
no card, decided nothing about bold, and checked consistency with a text-similarity threshold that
could not find what it was looking for (#950's audit). Such an
issue:

- **Names the deliverable that proves the pass**: a table in the pull request with a row per card
  or per group, its verdict and the reason, so a reviewer sees what was checked. "Every card
  checked" alone cannot be reviewed.
- **Gives the measure**: a length tier, a list of terms, a grouping method ("group cards by the
  verbs their scripts call", never "compare similar texts"). An example in the issue is a test
  case for the pass, not its scope.
- **Is `difficulty:hard`**: a pass over 480 entries touches about 40 files or more (CLAUDE.md
  rule 11).

A run that splits such an issue says in the tracker, part by part, what each part leaves out, so a
part that narrows the task shows the gap instead of hiding it.

## Patch notes players read

- **Players see the note, never the record (R724000, R724001).** A patch's `title`, `sources` and
  `notes` are the history's: they may name issues, rulings and commits. The Patch notes page shows
  its `player` note instead: `{ title, new, balance, changes, text, fixes }`.
- **Write it by hand in the fragment.** `cargo jackioh patches …` has no flag for it: open
  `pending/<slug>.json` and fill in `player`. Running the command again (when the cards change)
  keeps the note, `patches ship` carries it onto the shipped patch, and `patches check` fails until
  it has a title and at least one line, and on a blank line, a line over 200 characters, or a
  ruling (`R656`), an issue or card number (`#88`) or a `§`.
- **The title** is a short phrase with no version, which the page shows beside it: "Gary the Gambler
  buffed", not "Patch: Buff Gary the Gambler".
- **One fact per line, under its heading.**
  - `new`: the cards, tokens, keywords and tags the patch brings.
  - `balance`: a cost, stat, number or rarity, written from and to ("Hit Job costs (3), up from
    (2)."), and the owner's restart of cards nothing changed (`--restarts`, R8341012), one line
    naming each card in full ("Buff Billy and Ice Miner mk4 start their statistics over; nothing
    about them changed.").
  - `changes`: how a card or a rule plays.
  - `text`: wording only, nothing plays differently.
  - `fixes`: what was broken and now works.
- **Only what that patch changed.** Take it from the patch's snapshot diff (the cards behind its
  toggle) and its change, never from a pull request's title, and never say what the game does not
  do yet.
- **Today's words.** Deck and Tribute, "(N) Cost" and "costs (N)", Nerf and Buff (R373, R432,
  R1320): `apps/web/src/wording.test.ts` checks every note in `patches.json` and every pending
  fragment's, so an old word fails the fragment's own pull request, not its promotion.
- **A set is a release line.** A major version that brings a set adds its line to `RELEASES`
  (`apps/web/src/patches/releases.ts`), with a summary and its technical changes. The line opens at
  its major, the n-th major the n-th line (R1369000), so no version is written there. A set the owner
  wraps into the current line (R2204000) adds no line: it renames the line it joins and adds its own
  summary sentence and technical changes there. The page shows one bubble per line, newest open.
- **Technical changes.** A change players notice that ships no card data (a mode, a screen, the AI,
  the engine, sound) adds one line to the `technical` of its major version's line, the newest, in its
  own pull request, in the style of the lines there ("Background music and a main menu theme."). A
  major version's changes before its first card patch are its line's too: v0.3.0, the Rust rewrite,
  is Meditative's.
- **The technical log.** A pull request that ships no card data can carry one player line in its
  body, under a `## Player note` heading (or as `Player note: …`), written by these rules.
  `cargo jackioh patches log <base>..<head>` logs each App, AI and Internal commit of the range on the
  newest shipped X in `crates/cards/patches/technical.json`, with that line (R1369000); the page shows
  the App and AI lines under their X, and Internal ones stay in the record.
- **GitHub releases.** Every major and patch is a GitHub release that reads as the page reads it
  (`apps/web/src/patches/github.ts`): its note under the same headings, its technical log's player
  lines, its cards with what changed on each, and on a major its line's summary and technical changes.
  A daily patch's release lists the micros it rolls up as its snapshots, and its cards are theirs; a
  micro a patch rolls up, or the next one will, gets no release of its own (R3944002), and the micros
  released before #3944 keep theirs.
  `.github/workflows/releases.yml` writes them after a ship, a technical log or a production merge: a
  pre-release while only main (staging) holds the version, a release once production does, each
  tagged at the commit `shipped.json` records. Nothing there is written by hand: the next run puts
  back a release edited on GitHub, so a release reads better only when the note it is written from does.
- **Release art.** A picture follows a patch's tier (#2681, R3012001; the tier is the record's `tier`,
  R1369000, never a parsed version). A major version has a poster and a patch has release art in the same
  style at a patch's scale: a 1920×1080 SVG drawn by `apps/web/src/patches/releaseArt.ts` from the
  patch's snapshots and nothing else, the cards behind it the ones its `changes` name (an added or
  changed card as the patch's own snapshot holds it, a removed one as the snapshot before it held it);
  a daily patch's are the ones its micros name, against the snapshot before the first of them (R3944002).
  A patch shows at most seven, sampled evenly from a longer list; a major's poster shows its eleven rarest
  (the Mythic in the middle), the line's name large, and a frame. Glitch is never shown (R674). A patch
  whose record names no card to show gets card backs instead. Nothing moves, in the file or on the page:
  no animation, and a major's `<version>-still.svg` is the same bytes as its `<version>.svg`, kept for
  the links published while the art drifted. A micro patch (a letter after a version) gets no art: its
  notes sit under the patch that rolls it up on Patch notes (R3944001; one shipped before #3944, under
  the patch it follows, R3012000), and it has no GitHub release of its own. The micros shipped up to `RELEASE_ART_LEGACY_MICRO_LAST` keep the file their published links
  name (CLAUDE.md rule 13), drawn at a patch's scale; a micro after it has none. The build writes
  every file to `/release-art/<version>.svg` and the dev server draws one when asked; `github.ts` puts
  the file, on the host the release already names (staging while a pre-release, production after), at
  the head of each major's and patch's notes. Nobody adds an image per version or edits a release's
  art: the next `patches ship` adds the patch to `patches.json`, and the page, the build and the next
  release run have its picture (or, for a micro, none), which `releaseArt.test.ts` fails without.

## Win rates in a balance patch

A balance patch's `notes` that cite a card's win rate quote `cargo jackioh stats compare`, never two plain
`stats` runs' rows (R1284000): about 150 of 2,000 All Random games hold a given card, and #1149's own notes
put that noise at five points. Play the card into one seat's deck in every game on a worktree of the base
commit (`scripts/worktree.sh`), `cargo jackioh stats --force <id> --games N --out before.jsonl`, and the same
with `--out after.jsonl` on the branch; then `cargo jackioh stats compare --before before.jsonl --after
after.jsonl --card <id>`. Quote both rates and the paired difference with their intervals, and the line about
`SHADOW_BAN` or `SHADOW_WATCH` if it prints one. Quote the decided count with them, and never quote an inconclusive comparison as a win. A forced run's file is never `stats-import`ed: it is not a
sample of All Random. The base build needs the flag, so the first such comparison is the one after #1284 lands.

## Pull requests

- **Title.** A pull request's title becomes the subject of the squash commit it lands as, so it
  follows [Titles](#titles), usually as its issue's does. The `pr title` check
  (`.github/workflows/pr-title.yml`) fails one that doesn't and runs again when it is edited. Its
  pattern is triage's (`bot/go/internal/triage`, `Convention`), plus the titles tools give their own
  pull requests (`AutomatedPull`): `patches ship: v0.3.1` (`patches-ship.yml`),
  `Promote main to production: N commit(s) up to abc1234` (`scripts/promote-production.sh`) and
  `patches log: abc1234..def5678` (`promote-production.yml`), and GitHub's `Revert "…"` of
  a title that passes. The bots title theirs from the builder's answer when it follows the
  convention, else from the issue, else as `Patch: <what it does>` with the old prefix dropped,
  as the fix of a workflow's `CI: …` alert is (`triage.PullTitle`), and merge by squash, so
  their branch commits' subjects (`bot: build pass 1 for #85`) never become one on `main`.
- **Body.** The template asks for `Closes #n` (a part says `Closes #<part>` and
  `Part of #<tracker>`), what changed, the tests run, the risks, the rulings added or changed and
  what the fragment claims (no version: it is named when it ships), and the gates (CLAUDE.md,
  Commands).
- **Review.** `.github/CODEOWNERS` asks MaxGoetzmann and jgoetzmann to review any change to
  `.github/`, `bot/`, `.harness/` or `.squishy/`, the paths the bots may not change, and to
  `infra/`, `crates/server/migrations/` and the sign-in code (`crates/server/src/auth.rs`,
  `apps/web/src/net/auth.ts`), where a mistake reaches accounts and data (#2629). It asks; a review
  is required only if branch protection turns on "Require review from Code Owners".

## Ruling numbers

A ruling the spec does not make yet takes the lowest number free in its issue's block (CLAUDE.md
rule 3, R690000): issue N owns the thousand numbers R(N×1000) to R(N×1000+999), so issue #690 owns
R690000–R690999 and issue #900 owns R900000–R900999. A sub-issue (a split's, or a tracker's
part) uses its own number's block, not its parent's, and a pull request with no issue uses its own
number's; GitHub numbers issues and pull requests in one sequence, so no two blocks overlap. The
note is `spec/rulings/R<n>.md`, zero-padded to four digits at least (`R690000.md`). Branches on
different issues never take the same number, so merging `main` in never renumbers one. The numbers
taken before R690000 are sequential and below R2000: a branch that took one under the old rule
(the last row of `spec/INDEX.md` on `main` plus one) keeps it, and issue #1, whose block would
overlap them, has none.

Two branches can still take one number when they work on one issue. The one that merges second
renumbers before it merges: it merges `main` in, moves its note to the next number free in its
issue's block (the file name and its `id`), and renames its proving tests (`fn r<n>_…`, `it("R<n> …")`)
and every `R<n>` and `[[R<n>]]` its change cites. The clash shows as a conflict on the note, and `cargo jackioh spec check` fails on
whatever the renumbering missed: two notes with one `id`, a test or a citation with no note, a link
to nothing. No branch writes `spec/INDEX.md` or `spec/history/`, which every
ruling's branch once conflicted on: a branch's §11 paragraph goes in `spec/pending/<n>.md`, and
`spec-fold.yml` folds the paragraphs and rewrites the index on `main` daily (`spec/README.md`, Adding
a ruling). Numbers on `main` are never reused or renumbered (`spec/README.md`). Under the old rule
this happened on nearly every merge (#357 and #360 both took R744, and #360 moved to R745).

Before R690000, a tracker whose parts built side by side could hold a block of sequential numbers
for each part, so its parts never clashed with each other; a part now takes its own sub-issue's
block, and nothing new is held. A held number counts as in use: other work never takes one. Held
now:

| Tracker | Numbers | Blocks |
| --- | --- | --- |
| #496, the Meditative set | R780–R1429 | `docs/meditative-set.md` M10 |

## How v0.2.0 was split

These rules come from v0.2.0 (#40), which came before them.

- It was built on the `v0.2.0` integration branch, with a draft PR (#50), and landed in one piece
  with #71, which bumped the catalog to v0.2.0.
- The card history and Patch notes page (#39) shipped on main a day early (PR #43), and the patch
  then rebuilt it (R375). The rule above, that players see nothing new until the last part, is
  there to stop that.
- To land without waiting, the deploy (#69), the e2e specs (#66) and the Part A audit (#67) were
  split off and merged afterwards.
- Engine speed (#70) and the AI's sweep of record (#65) moved to v0.3.0 (#80), which rewrites the
  engine and AI.
- The designer's sign-off on the B9 defaults (#68) came off the tracker so it wouldn't hold the
  patch open. Any override ships as a revision, v0.2.0b.
