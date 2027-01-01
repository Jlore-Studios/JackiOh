# The JackiOh night bot

`@jgoetzmann-bot` works through the issues you hand it, on whichever subscription is free: up to
eight Claude accounts (Opus and Sonnet), ChatGPT (Codex CLI), Google (Antigravity CLI,
`agy`) and Meta (Muse Code), each with its own hours and limits ([Subscriptions](#subscriptions)).
Up to eight runs go at once on GitHub's runners (a pool Squishy shares) and up to six on the bot's
own AWS boxes; neither waits on the other. (The AI's training lanes run outside the harness:
[`archive/aws-machine/`](archive/aws-machine/README.md#the-training-box).)

Every model has a tier (medium or strong) and every item a difficulty (medium or hard), which
decides who may plan, build and review it ([Difficulty and tiers](#difficulty-and-tiers)). A medium
model plans a medium or unrated item first (strong only when no medium one can take it; strong
alone for hard) and rates an unrated item by [how hard it is](#how-hard-it-is). One subscription
owns the item end to end (a cut-off item waits for it up to two hours, [Ownership and the
hold](#ownership-and-the-hold)), and one model of it works it on one lane (#2903): plan, build, the
repository's checks, a draft pull request (so CI starts), then the change's **own review run** on
the same model, a fresh adversarial session that reviews, fixes and reviews again until its verdict
rounds run out or it approves ([The own review run](#the-own-review-run)). An approval at the
item's tier (medium or strong for a medium item, strong for hard) ships it: the run test-merges it
with `main` and the open pull requests ahead of it, resolves `main` once if it conflicts or waits
its turn behind one ahead (#2948), marks it ready and turns auto-merge on. With no approval, the
kept work gets a final audit on another subscription of its tier (else its own); blocking findings
become a revision on the auditor's subscription. Three failures escalate an item: Opus is
consulted at `xhigh` and plans it anew, Opus builds that plan at `high`, and a failure after that blocks it ([Rating, strikes and escalation](#rating-strikes-and-escalation)). A
change merges once CI passes and an approval at its tier covers the same commit; the last approver
owns the merge and gets a red check or merge-queue failure first. Opus on another subscription
spot-checks every 5th merged medium or hard change, blocking nothing ([The after-merge
spot-check](#the-after-merge-spot-check)). With nothing to do, it proposes improvements as issues,
for as long as lanes stand idle and their windows have room no work would use, with no cap on how
many in all (#6293).

Model sessions run on the AWS machine, each subscription a Linux user with its own runner
([`archive/aws-machine/`](archive/aws-machine/README.md)); everything holding a GitHub write token runs on GitHub's
runners. It is modelled on [bright-bots-harness](https://github.com/jgoetzmann/bright-bots-harness).

```mermaid
flowchart TD
  Y["You: bot:build, assign, /harness, a mention, bot:revise"] --> E["bot-commands.yml<br/>trust check, queue label, reply"]
  E --> PL["plan: claim an item and a subscription"]
  PL --> B["planner, then builder on the same lane and model;<br/>the repository's checks (2 fix passes)"]
  B --> H["deliver: push, draft PR, bot:reviewing"]
  H --> R["own review run (3 verdict rounds, 10 for hard)"]
  R -- "approved" --> FC["test-merge with main and PRs ahead"]
  FC -- "clean" --> CI["ready, auto-merge, CI"]
  FC -- "conflicts" --> WT["bot:waiting-turn"] --> CI
  R -- "rounds out" --> X["final audit (bot:cross-review)"] --> CI
  CI -- "green" --> M["merged; every 5th medium/hard spot-checked"]
  CI -- "red: CI fix, merge owner first" --> R
  PL -- "a lane spare" --> S["suggestion surveys"]
```

## Giving it work

Any of these queues an issue for the next run a free subscription can take (the reply says when):

- add **`bot:build`** (an issue form's Who does it can); `human` hands it to people
  ([Triage](#triage)). On a `bot:suggestion` any of these approves it. With
  `suggestions.auto_approve.votes` on, a comment of only **`approve`** approves one and
  **`reject`** closes it; it is off as committed, and the judge decides
  ([Suggestions that approve themselves](#suggestions-that-approve-themselves));
- **assign** `@jgoetzmann-bot`;
- comment **`/harness build`** or **`@jgoetzmann-bot <what you want>`**; your words join the
  request.

A queued issue with open sub-issues is built as one issue, like any other. To have its pieces
built, queue them as issues of their own: each is its own pull request into `main` (#5852 removed
the method that landed parts on one branch and reconciled them).

To change one of its pull requests, comment **`@jgoetzmann-bot <what to change>`** or
**`/harness revise <notes>`**, request changes in a review, or add **`bot:revise`**. It revises its
own when CI fails on its head (a red required job stops that CI run within three minutes; the fix
runs the failing check first, no flake re-run: [Stopping red CI early](#stopping-red-ci-early)),
and when `main` leaves it conflicted (`bot:resolving`; an approved change's resolution takes no new
review: [the review rule](#difficulty-and-tiers)). A CI fix or resolution goes first to the
subscription whose approval shipped the head; the fix is a new commit its own review run ships, and
no test is skipped or disabled to get green (CLAUDE.md rule 12). After three CI fixes on one pull
request it labels it `bot:blocked`. Asking for a revision turns auto-merge off until it lands. It
revises a person's pull request if the branch is in this repository, but never turns on auto-merge
for someone else's.

Every run that changes code runs in two: one builds, checks and pushes (a new pull request opens as
a draft), and its [own review run](#the-own-review-run) reviews, fixes and approves, with
`bot:reviewing` in between. A conflict resolution on an approved change stays one run. A comment left during a run queues another pass to answer it, and auto-merge waits for it. A
revision asked for while a pull request awaits its own review run goes first, with its own review
run.

An item waits for its owner while only its 5-hour session keeps it (`bot:waiting`, [Ownership and
the hold](#ownership-and-the-hold)). To pass it on, comment **`/harness handoff`** (anyone may take
it), **`/harness handoff medium`** or **`/harness handoff hard`** (at that difficulty, your label),
or **`/harness handoff human`** (to people).

Add **`--force`** to `build`, `revise` or `suggest` to start now, outside a subscription's hours if
need be (usage caps still hold). A forced item stays forced until done.

Label an issue **`difficulty:medium`** or **`difficulty:hard`** ([Difficulty and
tiers](#difficulty-and-tiers)); unlabelled, the planner rates it by [how hard it
is](#how-hard-it-is) and it counts as medium until then. `difficulty:hard` keeps planning, building,
every revision and the shipping approval for strong models. The bot never changes your label. A
stale `easy` rating reads as medium.

### Priority and `human`

Queued work goes **`priority:high`**, **`priority:medium`**, unlabelled, **`priority:low`**; the
highest of several counts, and other `priority:*` labels count as none. Inside a tier the usual
order holds ([who takes what](#subscriptions)); a forced item goes first. Priority never changes
eligibility.

**The production gate** goes before all (#3275): the issues "CI: daily super run failed", "CI:
super run failed on a production candidate" (`super.yml`) and "CI: production promotion failed"
(`promote-production.yml`), matched by exact title (`GateTitles` in
[`go/internal/queue`](go/internal/queue/candidates.go)), are built before any `priority:high` item.
The queue and status issue call the tier `production gate`.

**`human`** gives work to people (a decision, an account, a secret, a change under `bot/`,
`.harness/` or `.github/`, work a person is building). It is never queued, planned or built, gets no
`bot:*` stage label, and a conflicted `human` pull request is not revised; a request gets one reply.
Take the label off to hand it to the bot.

**`tracking`** (#2748) marks trackers, the production countdown and the status issues (#148, the
usage history). The bot may comment and rewrite its own, but every queue path treats it as `human`
(`queue.IsHuman`). The dashboard labels the status issue; the sweep, the open `production merge`
issue.

**`human required`** is the bot handing over what it cannot do (#793): a change under `bot/`,
`.harness/`, `.squishy/` or `.github/`, a secret, a dashboard setting or an account. It drops its own
labels (`bot:blocked`, `bot:build`, its live label, `bot:needs-plan`, the modes), unassigns itself,
assigns both people and comments naming them (@MaxGoetzmann and @jgoetzmann) with what to do. It does
so when the plan's **Files to touch** lists only forbidden paths or opens with `**Human
required:**` (the plan goes into the description; nothing is built), when a builder or reviser
stops with `"human_required": true`, or when the path guard reverts a build's whole change. It is
then treated as `human`. To return it, a person takes the label off and queues it
([`go/internal/human/`](go/internal/human/)).

The bot **archives its work** (`go/internal/queue/archive.go`): its pull request
goes back to a draft, auto-merge off, no queue label, branch kept; the records drop queue state,
holds, turns, lane reservations (`build_next`, `own_review`, `turn`), owners, CI fixes and
kept session, and keep an `archived` entry (when, why, branch, pull request, head). Nothing takes
it up until a person requeues it, whose claim drops the entry. One summary comment says why it
stopped, where its work is and what a person must do. The status issue lists open `human required`
items under **Needs a person**.

### No questions

No run asks a person to decide: nobody read the questions, and the wait cost the session its cache.
The model that is doing the work decides, in that session (`prompts/system.md`, **Decide for
yourself**): the cheapest option that does what the issue asks, inside its limits. The pull request says
what it decided and what it rejected.

- **A builder or reviser that stops on a question anyway** (`"status": "blocked"` without
  `"human_required": true`) is told at once, in the same session, to decide it and go on
  (`work.Worker.decideNow`), once. Nothing goes to GitHub. One that asks again goes on with what is on
  the branch: the checks and the reviewer judge it.
- **A builder that finds nothing needs changing** ends with `"status": "close"`, and the bot closes the
  issue as completed with what it checked (`deliver.closeUnbuilt`). It counts only with no change on the
  branch. Reopening it and `/harness build <what is still wrong>` builds it again.
- **Only what a person alone can do** (a secret, a dashboard, an account, money, a forbidden path) stops a
  run: the hand-over [above](#priority-and-human).

To change what a run decided, say so on its pull request (`/harness revise <notes>`).

**Dependencies.** An unforced issue waits while one it names is open ("Blocked by #125", "Depends
on #12 and #14"; not in the Plan section), one GitHub's dependencies
say blocks it, or an earlier part of its patch (`Patch v0.2.X (part 3 of 4): …`,
[docs/issues-and-patches.md](../docs/issues-and-patches.md)). Revisions and reviews never wait.

Labels match in any case and are read at every pickup; a running run is never stopped. The bot's
pull request starts with the issue's difficulty and priority labels, so its revisions and reviews
follow them; a label changed on the issue later, `human` included, does not reliably reach the pull
request (a later build copies added labels, never removed ones): change it there too. A night run's `peek` and `plan` steps log the chosen item's tier, difficulty and
models, any escalation, and items passed over.

The issue is the spec. The builder reads its body, trusted people's comments, `CLAUDE.md` and
`SPEC.md`.

### Code scanning alerts

`codeql.yml` files one public issue for each new critical or high CodeQL alert, labelled `bot:build`; the
alert itself only people with write access may read. The `work` job reads it with its own token
(`security-events: read`) and puts it in the system prompt of each of the run's calls
([`go/internal/work/alert.go`](go/internal/work/alert.go)), never in the plan, an artifact anyone can
download.

- **Only an issue a workflow opened** (`github-actions[bot]`) with one `<!-- codeql-alert: n -->` mark: a mark
  in anyone else's issue would put an alert's words into a run they can read.
- **Nothing public says what is wrong.** The model is told so (`work.AlertRules`), and `redact` drops the
  rule's id, name and description and the alert's message, word for word, from all a run writes. A model that
  puts the flaw in its own words is not caught, and the pull request's diff shows the fix while CI runs.
- **A false positive is read twice, then dismissed.** Any call of a run on an open alert (planner, builder,
  reviewer or final auditor, so also one reading the bot's own fix) may say the alert is false. A fresh session
  then reads the alert at `main`, told nothing of the first read ([`prompts/alert.md`](prompts/alert.md)), on the
  subscription's strongest reviewing model; for a critical alert that must be a strong one, so a critical alert's
  issue is `difficulty:hard`. When both agree, deliver keeps the verdict on the state branch (`alert_verdict`),
  lets go of the item and starts [`code-alerts.yml`](../.github/workflows/code-alerts.yml).
- **They disagree, one is unsure, or no strong model can read a critical one**: people get it (`human required`).
  So they do when somebody reopened the issue, or when a dismissal keeps failing for 24 hours. A comment that
  arrives during the run is answered first, and its verdict is not kept.
- **The job that dismisses runs no model.** `code-alerts.yml` (hourly, and by dispatch;
  [`go/internal/alerts`](go/internal/alerts/alerts.go)) has two jobs. `dismiss` alone may write to alerts and
  may write nothing else: it dismisses the one alert an open workflow-opened issue names, on the kept verdict and
  no label, comment or marker, never for an issue that is people's, queued or was reopened. `close` closes an
  issue only once GitHub says each of its alerts is dismissed or fixed, whoever did that, and the bot's own open
  pull request for a dismissed one. So a failed dismissal leaves the issue open. Both obey a halt, and print
  numbers and HTTP statuses alone.
- **To have a dismissed alert looked at again**, reopen it under Security -> Code scanning, then its issue. The bot
  dismisses nothing of a reopened issue. An issue reopened while its alert is still closed closes again.
- **An alert the run may not read** (403, 404) goes to people too; any other failure to read it sends the item
  back to the queue.

An alert in test code files no issue: GitHub's own classification, or `rust_test_code` for Rust, whose tests
sit beside the code. It stays under Security -> Code scanning until a person dismisses it.

An issue that lists more than one alert (over `CAP` in a scan) is `human`. Squishy's `work` job has no such
token, so do not queue one for it. An alert in a `forbidden_paths` file is people's, as any change there is.

### Suggestions that approve themselves

`suggestions.auto_approve` in `.harness/config.json` has the judge decide each suggestion as it
opens. As committed (`votes: false`, #5483) its word is final: approved ones are queued, rejected
ones closed. With `votes` on, a person's `approve` or `reject` decides too, and a comment or 👎
holds one back.

1. **The reasons are kept.** The rest of a `reject` or `approve` comment, or a trusted person's
   first comment after closing, is kept (`declined.Reason`, `declined.ApprovalReason`) and read by
   every survey. The survey (`prompts/suggest.md`) and the judge (`prompts/judge.md`) share one
   rubric, `prompts/rubric.md`, taken as `$rubric`. Since #5846 it rejects only a few things (a
   wrong claim, overlap, a decision undone, speed already won given back for less than it is
   worth, a design call, accessibility, and since #6906 a guard with no bug behind it, a report
   nothing reads, and one more case of something already built);
   the rest it lists are approved, with what the plan should keep small or measure first.
2. **A judge reads each new suggestion** (#5104, #5483), on the subscription's review
   seat or the survey's, and approves when in doubt (#5846): surveys run on compute nothing else
   would use, so a rejected sound suggestion leaves it idle. It checks the claim in the code, checks `existing` issues, pull
   requests and the other suggestions, reads the rulings it would undo, applies the rubric, and
   reads the latest `window` (100) decisions with their reasons (`suggest.decided`), which win over
   the rubric. It says `approve` or `reject` and why, in the issue's footer; a failed call loses no
   suggestion (item 5).
3. **One it would approve goes ahead by itself.** With `wait_hours` at 0 (committed), delivery
   queues it at once (`plan.AutoApprove`); above 0, the sweep does after the wait (with `votes` on,
   a vote, a comment not the bot's or a 👎 holds it for a person, for good). It is queued as a
   person's `approve` would, under every gate, and `/harness stop` takes it out. The judge's approval
   also puts `origin: suggestion` on it (#8575), which outlives `bot:suggestion` and goes on to its
   pull request.
4. **At `priority:low`, with no daily cap.** `per_day` caps approvals in 24 hours
   (`suggest.auto_approved`); 0, as committed, caps none. Surveys run only on spare lanes. Approvals
   log as `auto-approved`, which the judge counts as no person's decision.
5. **A suggestion the judge never answered is judged again.** After a cap (`callHeadroom`),
   failure or missing verdict, one more call (`work.JudgeAttempts`, 2); then the next survey
   rejudges it before its own work (`plan.Unjudged`, the plan's `rejudge`: at most
   `plan.RejudgeMax`, 3, oldest first; never one a person commented on or 👎'd, nor one another
   survey claimed, `plan.RejudgeClaimed`), posting a comment carrying `<!-- jackioh-judge -->`. After `plan.RejudgeTries` (3) it closes
   (`suggest.judge_tries`).
6. **One the judge rejects is closed as it opens.** Its `why` leads with what decides it and is
   asked to stay within `verdicts.WhyAsk` (300) characters; the harness keeps up to
   `verdicts.WhyChars` (`declined.ReasonChars`, 500) and marks a cut with "…".
   `plan.CloseRejected` comments why, closes it as not planned and logs `auto-rejected`
   (`declined.AutoRejected`); `plan.AutoReject` closes older ones left to a person.
7. **A part worth building alone comes back** (#5979). When only part of a suggestion is worth
   building, the judge approves it and names that part in `why`; when one of the reasons that always reject sinks
   it and a part survives on its own, it rejects it and names that part in `salvage`: the closing comment says it ("**Worth building
   alone:**") and the log keeps it on the suggestion's entry. Every survey is offered the parts no
   suggestion has taken up yet (`declined.SalvageLines`, newest first, at most
   `declined.SalvageLimit`, 10) before its own ideas, the one exception to never offering a
   suggestion that came to nothing again. One that takes a part up says so with `"salvages": N`; the
   judge reads it beside the part it named (a `Salvages` line), the issue's footer names #N, and
   delivery marks the part taken (`declined.Salvaged`, the entry's `salvaged_by`), so it is offered
   once. A number the survey was not offered counts for nothing.

`enabled: false`, or no `auto_approve`, judges and approves nothing. Squishy makes no suggestions.

## No request is lost

- **Commands** in a comment, a diff line comment, or an edit adding one get 👀, a reply and 🚀;
  model work also gets 👍 and later reactions ([what the reactions mean](#what-the-reactions-mean)).
  A failed command says so; the comment's other commands still run.
- **Naming the bot mid-sentence** gets a reply on how to phrase a request.
- **The sweep** runs every ten minutes (`harness sweep`, or from the Actions tab), reads the last
  three days and answers what no handler did:
  - an unclaimed trusted command (comment, diff comment or review), and a bare `approve` or
    `reject` on a suggestion (#929);
  - an assignment nothing queued (on what people hold, `human` say, it answers once and takes itself off);
  - a newer review asking for changes on a bot pull request;
  - a failed, cancelled or broken CI run (`bot selftest` included) on a bot pull request's head
    (not one it stopped, unless an approval shipped that head unfixed, #5484), and a running one
    with a required job red, which it stops ([Stopping red CI early](#stopping-red-ci-early));
  - a `config.Labels` label the repository lacks (checked when the list changes), and a
    `config.RetiredLabels` one, which it deletes, first moving `bot:working` to the holding run's
    live label;
  - `bot:merging` on a pull request no longer merging, which it removes; `tracking` on the
    production countdown;
  - `bot:waiting` and its comment, on while only the owner's 5-hour session holds an item, off
    once the owner can start or the hold ends ([Ownership and the hold](#ownership-and-the-hold)).

  It leaves anything under ten minutes old to its handler. When `harness peek` finds work and no
  `bot-night` run is queued or going, it dispatches one.
- **Labels are the queue**, so `bot:build` and `bot:revise` are never lost.
- **A request made while a run works the thread** (a command, naming the bot, a changes-requested
  review, a queue label) on the issue, its pull request or the issue a pull request closes gets
  another pass after the run, and auto-merge waits. A plain comment starts no pass. `/harness stop`
  holds the thread until the run stops.
- **Each request runs once**: claimed in the state file first. An edit runs only its added lines,
  and only when the comment's author made it.
- **A run that dies** leaves its item to the next run, at the back of the queue; two in a row block
  it. A failure outside any item (a missing secret, the CLI not starting, a broken install on
  `main`) charges nothing and pauses that subscription 50 minutes, longer each time in a row
  ([who takes what](#subscriptions)).
- **A stop or halt after the last checkpoint** still counts: deliver checks again.
- **`--force`** and **`/harness run`** are written down first, so the next hourly `bot-night` run
  picks up one GitHub refuses.

## Commands

One command per line in any issue or PR comment, as `/harness <verb>`, `/harness-<verb>` or
`@jgoetzmann-bot <verb>`, in a list, backticks or bold. Quoted lines and fenced code are ignored.

| Verb | What it does | Where | Level |
|---|---|---|---|
| `build [notes]` | queue this issue (on a PR, same as `revise`) | issue | 2 |
| `revise <notes>` | queue a revision of this pull request | PR | 2 |
| `review [strong\|medium] [notes]` | queue a review run of this bot pull request's head, by that tier or stronger, and no revision | PR | 2 |
| `rebuild` | close this bot pull request (or the issue's), keep its branch as `bot/old/issue-<n>-<date>`, and build the issue again from `main` | issue or PR | 2 |
| `stop` | take it out of the queue; a running job gives up at its next checkpoint | issue or PR | 2 |
| `handoff [medium\|hard\|human]` | release this item (its issue's, on a bot PR) from its owner and any hold (`bot:waiting`) to the next subscription that may build it; `medium`/`hard` sets that difficulty label, which the bot never changes; `human` acts as a `human` label. A running run keeps it and the handoff follows its delivery ([Ownership and the hold](#ownership-and-the-hold)) | issue or PR | 2 |
| `suggest` | ask for a suggestion survey the next time a lane is free | anywhere | 2 |
| `approve`, `reject` | alone on a line, no prefix, on an open suggestion: queue it, or close it unbuilt; only with `suggestions.auto_approve.votes` on (off as committed) | suggestion | 2 |
| `status` | halt state, each subscription's runs with links, hours and usage, the queue | anywhere | 1 |
| `help [verb]` | the commands, or one in detail with an example | anywhere | 1 |
| `halt [reason]` | stop all model work until `start` | anywhere | 3 |
| `start [subscription]` | lift a halt (`--force` also starts a run); with a subscription (`resume claude-3`), lift only its suspension | anywhere | 3 |
| `run [#n]` | start a run now, outside a subscription's hours if need be | anywhere | 3 |
| `suspend <subscription> [reason]` | no new work on that subscription until `resume <subscription>`; its run stops at the next checkpoint, keeps its work, and requeues the item; `--force` does not lift it | anywhere | 3 |

Aliases: `work` (build), `fix` and `update` (revise), `resume` and `unhalt` (start), `go` (run).

- **Anything else is a request**: a build on an issue, a revision on a PR, your words the notes.
- **A misspelt verb runs nothing**: `stauts` gets "did you mean `status`?".
- **After `@jgoetzmann-bot`**, a control verb followed by words that do not fit it is a request
  (`stop using the old sprite`); write the verb alone or add a colon (`halt: away this week`).
  `start` and `suspend` take one word, a subscription. After `/harness` the verb always wins.

### What the reactions mean

| Reaction | Meaning |
|---|---|
| 👀 | seen; the bot is answering |
| 👍 | a model will read it: queued, or noted for a running run's next pass |
| 🚀 | answered: the bot replied (the sweep reads this as "handled") |
| ❤️ | a run has it: a model is reading it now |
| 🎉 | done: the run finished with an answer |
| 😕 | ended without an answer: blocked, stopped or given up |

Commands needing no model get 👀 and 🚀 only. An interrupted run's requests get ❤️ again from the
next run. A review's body takes no reactions, only the reply.

**Who may do what** comes from [`.harness/trust.txt`](../.harness/trust.txt): 3 operator,
2 maintainer, 1 asker; anyone else is ignored. A line with `id:<number>` matches that account
only; one without needs GitHub to list the person as owner, member or collaborator. `--force`
needs level 3.

## Labels

`go/internal/config/`'s `Labels` lists every label with colour and description: the bot's below,
the type labels ([docs/issues-and-patches.md](../docs/issues-and-patches.md#labels)) and
`production merge`. The sweep and `harness setup` create missing ones; setup also restores edited
colours and descriptions. Squishy uses `squishy:*` for `bot:*`.

| Label | Meaning |
|---|---|
| `bot:build` | an issue waiting for a free subscription |
| `bot:needs-plan` | beside `bot:build`: waits for a plan it may build from (medium or strong for a medium or unrated item, strong for hard), written into its description; the planner rates an unrated item |
| `bot:planned` | its description holds a plan; stays after it leaves the queue |
| `bot:plan-first` | a person reads its plan before it is built ([The plan](#the-plan)): it is planned in a run that stops at the plan, and not built until the label comes off |
| `bot:revise` | a pull request waiting for a revision |
| `bot:cross-review` | a final audit before auto-merge, when the own review run did not approve or start in time, or a person asked: one medium or strong model (strong for hard), on another subscription when free. Changes it asks for go to `bot:revise` on the auditor's subscription |
| `bot:planning`, `bot:splitting`, `bot:building`, `bot:revising`, `bot:fixing-ci`, `bot:resolving`, `bot:reviewing` | the live labels, one while a run holds the thread: plan, split, build, revision, CI or merge-queue fix (`source` `ci`), merge-conflict fix on the owning lane (`source` `conflict`, [below](#ownership-and-the-hold)), review (an [after-merge spot-check](#the-after-merge-spot-check)'s too). The claim sets it (`config.LiveRun`, record `live`); deliver removes it. `bot:reviewing` goes on when a build hands its lane to its [own review run](#the-own-review-run), reserved `own_review_reserve_minutes` (30); if that run cannot start, `bot:waiting` or `bot:cross-review`. The retired `bot:working` still counts as held (`config.HeldLabels`, `config.IsLive`) |
| `bot:waiting` | beside `bot:build`, `bot:revise` or `bot:reviewing`: held for an owner only its 5-hour session stops, who can start within `hold_minutes` (20). Its comment says for whom, until when, why, and `/harness handoff …`; off when the owner can start, the hold ends, or the item leaves the queue ([Ownership and the hold](#ownership-and-the-hold)) |
| `bot:waiting-turn` | an approved draft whose final check conflicts with an overlapping pull request approved earlier ([The own review run](#the-own-review-run)); auto-merge off, no lane held. When that merges, or after `overlap_minutes` (120), the same subscription and model revise it (`bot:resolving`). Any other state removes it |
| `bot:merging` | auto-merge on, in CI or the merge queue; off when auto-merge goes off, on merge or close, or by the sweep |
| `bot:blocked` | needs a person: findings the reviewer kept, or repeated failures. Never a question: a run decides for itself ([No questions](#no-questions)) |
| `bot:stuck` | beside `bot:blocked`: a hard build or revision used every round (`max_review_cycles`, 10) unapproved; its comment explains round by round (`go/internal/failures/`). Read it before a retry; an approval removes it |
| `bot:pr-open` | the issue has an open bot pull request |
| `bot:pr` | a pull request the bot opened |
| `bot:suggestion` | a proposed improvement, opened with no priority ([One night](#one-night-step-by-step), step 1). The judge decides it on opening: approved goes ahead at `priority:low` (`wait_hours` 0) without this label; rejected closes as not planned. With `suggestions.auto_approve.votes` on, people vote ([Suggestions that approve themselves](#suggestions-that-approve-themselves)) |
| `origin: suggestion` | a suggestion the judge approved (#8575): it goes on as the judge approves it (as it opens, or when a later survey judges it again) and stays once `bot:suggestion` comes off, and the pull request built from it carries it from the issue (`deliver.Carried`). A rejected one never gets it |
| `tracking` | a tracker or status issue: the bot comments, never queues, plans, builds or splits it ([above](#priority-and-human)) |
| `difficulty:medium`, `difficulty:hard` | the weakest tier that may plan, build and approve it. Set by a person or the planner ([how hard it is](#how-hard-it-is)); three own failures escalate the item and leave it as it is ([below](#rating-strikes-and-escalation)). None, or a stale `easy`, is medium; the hardest of several counts |
| `priority:high`, `priority:medium`, `priority:low` | the pickup order: high, medium, none, low ([above](#priority-and-human)) |
| `human` | people do it; the bot never queues, plans, builds or labels it. Putting it on hands the issue to both people ([Triage](#triage)) |
| `human required` | the bot's hand-over when only a person can act (`bot/`, `.github/`, a secret, a dashboard, an account): its labels off, itself unassigned, both people assigned, work archived (pull request a draft, auto-merge off, records but `archived` forgotten), one summary saying why, where and what to do. Then like `human` ([above](#priority-and-human)) |

## Triage

`triage.yml` labels new issues and pull requests by fixed rules, no model (`go/internal/triage/`).
Rerun: `gh workflow run triage.yml -f number=<n>`.

- **A new issue** from a trusted person (owner, member, collaborator, or `.harness/trust.txt`) gets:
  - **its form's answers** (`.github/ISSUE_TEMPLATE/`, `triage.FormLabels`) as `difficulty:*`,
    `priority:*`, and `bot:build` or `human`; "Decide later" sets none;
  - **a type label** from its title when it has none (`triage.TypeLabel`): `Patch v…` `patch`,
    `vX.Y.0` `major version`, `Night bot:` `night bot`, `Architecture:` and `CI:` `architecture`;
    a `Patch:` title takes its form's label, and CI's `rust (classify)` sets `kind:*` and `tier:*`;
  - **an issue type**, Task, Bug or Feature, when it has none (`triage.FallbackType`), read back
    since GitHub silently drops one it rejects.
- **`human`**, put on by a person, assigns MaxGoetzmann and jgoetzmann, unassigns the bot and
  removes `bot:build` and `bot:needs-plan`; live labels and `bot:pr-open` stay.
- **A new pull request** gets its type label from its title, the squash subject, which the `pr
  title` check (`pr-title.yml`) holds to `Convention` (`AutomatedPull`, `PullTitleOK`). A bot pull
  request takes its builder's title, else its issue's, else `Patch: <what it does>` (`PullTitle`).
- **It only adds**, besides what `human` moves, and links and retitles nothing: the queue reads
  "Blocked by #n" lines, GitHub's blocked-by links and earlier `(part n of m)` sibling parts
  (`queue.PatchOf`, [Dependencies](#priority-and-human)).
- **The sweep** types open issues triage never saw, the bot's own among them.
- **A failure** skips quietly, with no comment.

**Locked conversations.** `lock-conversations.yml` locks issues and pull requests as they open (a
fork's pull request, which its read-only token cannot lock, waits for the sweep), and hourly the
rest, so only collaborators (the people and both bots) comment. Threads
`github-actions[bot]` opened stay unlocked; `patches ship` unlocks, comments "Shipped as" and
relocks (`titles.RetitleShipped`).

## Subscriptions

The bot spends whichever of your subscriptions is free. They are listed in
[`.harness/providers.json`](../.harness/providers.json), the file to edit:

| Provider | CLI and model | Login | Hours | Limits |
|---|---|---|---|---|
| `claude-1` | Claude Code, `opus` for plans (`high`), hard builds (`medium`), every review (`medium`) and surveys and the judge (`high`), `sonnet` for medium builds (`medium` on claude-1, claude-3 and claude-7, `high` on the rest) ([models and efforts](#claude-models-and-efforts), #8718) | the secret `CLAUDE_CODE_OAUTH_TOKEN` | 21:00–07:00, and outside it while under 40% of 5 hours (`off_hours`) | all of 5 hours (100%) in its hours, no weekly cap |
| `claude-2` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_2` | any time | 90% of 5 hours, 90% of the week; switched off from 2026-11-17 (`off_from`) |
| `claude-3` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_3` | any time | none: until it refuses |
| `claude-4` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_4` | any time: 03:00–15:00 up to its cap, and outside it while under 50% of 5 hours (`off_hours`) | 70% of 5 hours, no weekly cap |
| `claude-5` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_5` | any time | 40% of 5 hours, 60% of the week; from Sunday 17:00 until its week resets on Monday at 09:00 UTC, 80% of 5 hours, 90% of the week and its sessions' last hours up to 90% (`late_week`); never past 90% of either (`hard_cap`); switched off from 2026-11-17 (`off_from`) |
| `claude-6` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_6` | any time: 03:00–15:00 up to its cap, and outside it while under 50% of 5 hours (`off_hours`) | 70% of 5 hours, no weekly cap |
| `claude-7` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_7` | any time: 01:00–10:00 up to its cap, and outside it (10:00–01:00) while under 50% of 5 hours (`off_hours`) | 70% of 5 hours, no weekly cap |
| `claude-8` | the same as claude-1 | the secret `CLAUDE_CODE_OAUTH_TOKEN_8` | any time | 85% of 5 hours, no weekly cap |
| `gpt` | Codex (`codex exec`), `gpt-5.6-sol` at `xhigh`, medium | on the machine, as `agent-gpt` | any time | all of 5 hours, all of the week (Codex reports both); off (`enabled: false`, #5734): it needs a machine again, or a secret login (`CODEX_AUTH_JSON` on `ubuntu-latest`), before `enabled` goes back to true |
| `agy` | Antigravity (`agy`), `gemini-3.8-flash-high` at `high`, medium in every role; a newer model is set only once `agy models` lists it and a headless `agy -p` call answers on it | on the machine, as `agent-agy` | any time | all of 5 hours, all of the week (`agy -p /usage`, the Gemini pool's row); off (`enabled: false`, #5777): it needs a machine again before `enabled` goes back to true |
| `muse-1` to `muse-4` | Muse Code (`muse exec`), `muse-spark-1.3-contributor` at `xhigh`, one lane each, `self_approval: false` (#8157): four subscriptions of one Meta account, each with its own login so two runs never refresh one login at once ([`archive/aws-machine/README.md`](archive/aws-machine/README.md#the-muse-box)) | the secrets `MUSE_1` to `MUSE_4`, on GitHub's runners | any time | all of 5 hours, all of the week (its TUI's `/usage` panel), the four together (one account) |

The Claude accounts' model jobs run on GitHub's runners (`ubuntu-latest`), which install their CLI
each time; every other subscription's runs on its own runner on the machine, `night-vm-<id>`. A
Claude account works only once its secret is set (Settings → Secrets and variables → Actions). A
login on the machine has no secret to check, so it counts as set up; turn one off with `enabled:
false`, or for a while with `/harness suspend <id>` (until `/harness resume <id>`). `harness
providers` in `bot/` prints each one and whether it could start now; `/harness status` does the same
on GitHub.

**The wake.** `claude-wake.yml` starts each Claude account's 5-hour session (Squishy's included) at
06:00 America/Chicago and every four hours around it (`go/internal/wake/`'s `WakeAt` and `Every`).
An account running, refused, with a window full, suspended or halted is left alone; each other gets
one no-tools turn of `claude-haiku-5-5` at low effort, in a job holding only its secret. Run it by
hand with `now` to wake them at any hour. A new Claude account is woken once its secret is in
`providers.SecretNames` and the workflow's `HARNESS_SECRETS_SET`, which `go/tests/workflows_test.go`
holds to it.

**What each entry says.**
- `cli`, `model` and `effort` (where the CLI takes one). agy's model names carry their effort, and
  `effort` matches it; its usage is the `agy -p /usage` row of its model's pool
  (`runner.ParseAgyUsage`).
- `tier`: `medium` or `strong` ([below](#difficulty-and-tiers)); `weak` fails setup as retired.
- `extra_models`: other models the subscription runs, each with its `model`, `effort` and `tier`, and
  optionally its own `roles` (of `plan`, `build`, `review`, `fix`, `revise`; empty is all of them),
  `build_effort` and `fix_effort`, which come before the subscription's. Every Claude account runs
  Sonnet (medium) beside Opus, for building alone ([models and
  efforts](#claude-models-and-efforts)), and switches between them
  ([below](#switching-between-opus-and-sonnet)).
- `plan_effort`, `build_effort` (build, revise), `fix_effort`, `review_effort`: the effort of that
  kind of call on every seat. Empty uses the seat's `effort`, but for a review, `high`. Surveys and
  the judge keep the seat's `effort`.
- `self_approval` (default `true`): whether a medium model of the subscription's own family may ship
  a build the subscription made. `false` on `muse-1` to `muse-4` (#8157): their own review run is a
  finding round, and the change goes on to a final audit by another family
  ([the review rule](#rating-strikes-and-escalation)).
- `login`: `secret`, a GitHub secret named by `secret` and handed to that run's model job alone, or
  `machine`, a login made once in that subscription's own home on the machine. agy logs in only on
  the machine.
- `runs_on`: `night-vm-<id>` on the machine, or for a secret login also `ubuntu-latest`. Two
  subscriptions never share a runner on the machine.
- `schedule`: `{"mode": "always"}`, or `{"mode": "window", "start": "21:00", "end": "07:00"}` in
  `America/Chicago`.
- `limits`: `{"mode": "none"}` uses whatever there is, and a refusal parks the subscription until
  its reset. `{"mode": "caps", ...}` takes any of these:
  - `five_hour` and `seven_day`: a fraction of the allowance, for the CLIs whose usage the bot can
    read: Claude (its stream), Codex (its session log), agy (`agy -p /usage`, no model call) and
    Muse (its TUI's `/usage` panel, read in a pseudo-terminal);
  - `five_hour_minutes` and `seven_day_minutes`: minutes of model time the bot counts itself, for a
    CLI that reports none.

  How the caps hold:
  - **A fresh reading before the run.** A capped Claude account is pinged (one Haiku turn) before
    any model work; agy and Muse read their own `/usage`. The planner decides on the stored reading,
    the run again on its fresh one.
  - **Watched during each call.** Claude streams its usage; a call stops once the reading crosses a
    cap. agy's and Muse's `/usage` is read every ten minutes during a call (`PollSeconds`) and once
    after it.
  - **Headroom to start.** A build, a revision or a plan starts only `start_headroom` under each cap
    (top level: 5 points of each window); a review goes up to the cap. A subscription's own
    `start_headroom` replaces the top level's for the windows it names (Muse's and Squishy's week
    have none; claude-1, claude-4 and claude-8 keep 10 points of their 5-hour window, #8719). A run the cap cuts off keeps its work. A subscription within its headroom takes
    reviews only, and the status issue says so with when it can start again
    (`providers.StartReason`, `providers.FreesAt`).
  - **Room for the run** (#5337). A run starts only where its 5-hour window has what its kind spends
    before the reset (`run_costs`: a hard plan 12% of a window over 21 minutes, a hard build 9%
    over 83, a review 4 to 6%, a survey 8.3% over 8 plus 3.7% for each suggestion it asks for, the
    hard plan, hard build and survey from the usage issue's figures of 2026-12-14); one that would outlast the window needs only
    what it spends before the reset, at an even rate (`providers.Unfit`, `plan.Fits`). An item whose
    owner cannot fit it yet waits for it (`providers.FitsAt`, within `hold_minutes`); `--force`
    starts regardless. [The usage issue](#the-usage-issue) suggests new costs.
  - **Lanes by the 5-hour cap in force** (`lanes_by_cap`): a Claude account's lanes are decided when
    a run starts, from the 5-hour cap in force then (its hours' or `off_hours` cap, raised in its
    late week, lifted in its last hour): above 45% up to 2 runs, at 45% or under 1, with no cap 2.
    The accounts `top` names (claude-4, claude-6, claude-7 and claude-8, #9822) go up to 3 above 65%,
    a lifted last hour included: their sessions ended with the most room and work waiting. claude-1
    and claude-3 come near their limits on two.
    Every other subscription has its own `lanes`; Squishy's account keeps two. Planning runs count
    among a capped subscription's lanes. Losing a lane never stops a running run; the account starts
    nothing more until its runs fit. The status issue's boxes, `/harness status` and the queue
    show the lanes in force (`plan.LanesInForce`, `Pool.LanesAt`).
  - **A hard cap** (`hard_cap`) is the one cap nothing lifts or raises.
  - **A refusal** parks the subscription until the reset its message names; one that names none
    waits for the window the last reading had at 85% or more, else an hour. A failed agy or Muse
    call whose next reading has a window full is that window's refusal.
- `last_hour: true` (claude-1, claude-4, claude-6, claude-7, claude-8; claude-5 only in its late
  week): in the hour before a 5-hour session resets (`providers.LastHour`), its cap is lifted while
  the reading is at the cap or under it (or a point over, `LastHourSlack`); further over, somebody
  else is spending it and the cap holds. A run started then goes on past the cap until the reset
  (`work.Worker.LastHour`). The weekly cap still holds.
- `late_week` (`{"from": "Sun 17:00", "seven_day": 0.9, "five_hour": 0.8, "last_hour": true}`,
  claude-5's): from that time until the week resets, the caps are `seven_day` and `five_hour`, and
  `last_hour` lifts the latter in a session's last hour. It holds only while the reset is at most a
  day after its start (`LateWeekSpan`).
- `hard_cap` (`0.9`, claude-5's): a share no cap on either window goes past, a window without a cap
  included; a run stops a point under it (`providers.HardCapMargin`). It needs a `five_hour` or
  `seven_day` cap in `limits`.
- `quiet_check`: no subscription sets it
  ([below](#it-no-longer-waits-for-the-subscription-to-be-quiet)).
- `roles`: what it may do (`plan`, `build`, `fix`, `revise`, `review`, `suggest`).
- `env`: non-secret environment for its CLI.
- `off_hours` (`{"five_hour": 0.4}`, say): with a `window` schedule, it may also work outside the
  window under these tighter caps.
- `enabled: false`: turns it off, keeping its login, runner, tier and place in `priority`.
- `off_from` (a date) and `off_reason`: from that day it takes no new work, and the planner opens
  one issue with the reason, asking a person what to do. The wake still pings it ([The
  wake](#subscriptions)); only `enabled: false` and a suspension stop that.
- `usage_since` (a UTC time): when its plan last changed; a reading before it holds no cap.

At the top level, `max_parallel` is how many run at once on GitHub's runners, planning runs included
(20, #9822; 16 from #3740 until then). It is one pool the two bots share, first come first served:
Squishy's `providers.json` names the same number and each bot counts the other's live runs against it
(`plan.OthersOnGithub`). The bot's token has 5,000 REST calls an hour for all of them: the status loop's
log says what is left (`rate:`; at 16, 1,911 at the lowest over 16 hours of 2026-12-27).
`machine_parallel` is how many run at once on the machine (6). `plan_lanes` is how many planning
runs may go beside the subscriptions' own lanes (6), each on a runner of its own. `priority` is the
usage order within a tier, `balance` the load balancer before it (on), and `tiers` each tier's
models. A subscription's `lanes` (default 1) is how many items it works on at once: Muse's is 4; a
Claude account names none, since `lanes_by_cap` (`{"cli": "claude", "line": 0.45, "low": 1, "high":
2, "top": {…}}`) decides them ([How the caps hold](#subscriptions)) and refuses one that names its own. The
status issue's boxes show them (`dashboard.LanesBoxes`). A `secret` must be one of the names
the workflows hand over (the eight Claude ones, `CODEX_AUTH_JSON` and `MUSE_AUTH`;
`providers.SecretNames`).

**Who takes what.** Each run takes one item on one subscription. Items go in this order: forced, the
priority tier, reviews, revisions, then builds, the harder difficulty first and then the oldest.
Which subscription and model take each role is [Difficulty and tiers](#difficulty-and-tiers); a
subscription must also be free, set up, inside its hours (unless the item is forced) and under its
limits. A run that could not work at all (login refused, CLI would not install or start) leaves its
subscription alone for 50 minutes, then 2 hours, then 8 hours for each further failure in a row; on
the first (`providers.InfraAskAfter`) the bot opens an issue labelled `night bot` and `human` asking
a person to renew the login or switch it off, and closes it once a model call there gets through. A
`bot-night` run that ends red opens "Night bot: a bot-night run broke"
([`bot-broke.yml`](../.github/workflows/bot-broke.yml)), and each further red run comments on it.
Hourly the same workflow opens one issue, "Workflows GitHub could not start" (`human`,
`priority:high`), for runs of any workflow that ended as a startup failure (#6029). A failure not the subscription's own (an install red on untouched `main`, a refused push, a full disk)
waits 50 minutes without lengthening the streak. On the machine a job does no work under 3 GB free;
while the disk is 80% full or under 3 GB free, the bot keeps an issue open labelled `night bot` and
`human`, closed at 70% ([`go/internal/disk/`](go/internal/disk/), [`archive/aws-machine/`](archive/aws-machine/README.md),
Disk). The status issue says whether the last 24 hours ran the machine short of memory
([`go/internal/memory/`](go/internal/memory/), [`archive/aws-machine/`](archive/aws-machine/README.md), Memory).

### Difficulty and tiers

Every model is a tier, set by `tier` in providers.json and nothing else:

| Tier | Models |
|---|---|
| strong | Claude Opus, on every Claude account: it plans, builds hard items and reviews |
| medium | Muse, Gemini 3.8 Flash through agy, Codex (`gpt`, GPT-5.6 Sol), Claude Sonnet (on every Claude account, for building alone) |

Every item has a difficulty from its labels: `difficulty:medium` (the default) or `difficulty:hard`;
a stale `difficulty:easy` reads as medium. A person may set one; otherwise the planner rates the
item ([below](#rating-strikes-and-escalation)). With several, the hardest counts. A bot pull
request keeps its issue's. The difficulty sets the weakest tier that may build it and whose plan it
builds from (`config.PlanFloor`):

| Difficulty | Plan written by | Builds it | Approvals it needs |
|---|---|---|---|
| medium | a medium model first, a strong one only when no medium one can take it now | medium or stronger: its planner first, on the model that planned it (Sonnet, where a Claude account's Opus planned it) | one medium or strong, from any subscription: its own review run's reviewer, or else its final audit |
| hard | strong only | strong only, planner and builder the same (Opus, on the same account) | one strong, from any account: its own review run's Opus reviewer on the same account, or else its final audit |
| (unrated) | as medium, who rates it | as medium | as medium |

**The usage order** (`priority`) is the tie-break inside a tier: the weakest tier that may build an
item takes it first. One lane, one owner: an item stays with the subscription that planned it or
took it up last, when that one can build it ([Ownership and the hold](#ownership-and-the-hold)).
Inside a tier, after the load balancer: claude-3, claude-7, claude-8 and claude-1 first, up to their
caps; then claude-4, claude-6, then claude-5; then the medium models, Muse first, then agy and
Codex; then claude-2, kept mostly for planning and reviewing. claude-2 is `build_last`: it builds
only when no other subscription that may is free.

**The load balancer** (`balance: true`, `plan.Balance_`) spreads a tier's work over its
subscriptions. Where the router would otherwise go by the usage order alone (between seats of the
same model; between a tier's reviewers and planners), it puts first the one with the most **room**:
the share of its allowance its last reading leaves free under the caps in force, its tightest window
counting, a window reset since all free, an unexpired refusal none (`providers.Room`). Room goes in
steps of 10% (`providers.BalanceStep`); level ones go by the fewest runs held now, then the usage
order. The tier order, `build_last` and one lane, one owner come first. `"balance": false` puts the
usage order back on its own.

- **Planning: the Needs plan stage.** Every build starts from a plan its difficulty may build from.
  A queued item without one carries `bot:needs-plan`: no plan, or a plan from a model under its plan
  floor. **One lane, one model**: a plan of an item that will be built takes a lane of its planner's
  own subscription when that one has room and a free lane (`plan.InLanePlanners`): the weakest seat
  meeting both its plan floor and the building tier, by the tier order and the load balancer, its
  owner's first; its record says `in_lane`, and it holds that lane (`plan.ReadLanes`). When the plan
  delivers, the lane stays **reserved for its build** (`build_next` on the issue's record, for
  `own_review_reserve_minutes`; `Lanes.Reserved`), and the build starts at once (`Chain_`, or the
  status loop's tick) on the model that planned it (`planned_model`) in a fresh session; it then
  hands the lane to its own review run. A plan whose rating puts it beyond its planner's model
  reserves nothing, and a strong model plans it next. When the planner's subscription cannot start
  the build, the [hold and the handoff](#ownership-and-the-hold) apply; a hold keeps no lane and a
  handoff drops the reservation. A split, items planned in their description,
  Squishy (`own_review_run` off), a `build_last` subscription and one with no lane free plan on the
  **planning lane**; the build goes to the planner first when it has a lane free. The `plan_lanes`
  runs take none of a subscription's own lanes (with `plan_lanes` 0 a builder plans in its own run).
  A medium planner that rates
  the item hard sends it back to the Needs plan stage. A capped subscription counts its planning
  runs against its own lanes. The planner reads the task and the code, rates the item, and writes
  nothing but its draft, which is the plan ([The plan](#the-plan)). The plan goes into the issue's
  description, in a **Plan** section (`go/internal/issueplan/`), which a person may correct before
  the build. A person can also write the plan between `<!-- jackioh-bot:plan -->` and `<!--
  /jackioh-bot:plan -->`; with no planning run on record it counts as a strong plan
  (`queue.PlanOf`). When no planner is free and a builder whose strongest seat meets the floor takes
  an unplanned item, it plans it first in its own run; if the rating puts the item beyond that run,
  it stops after planning and the item goes back to the queue, rated. A revision is not planned
  again. The ten-minute sweep keeps `bot:needs-plan` in step.
- **Building, fixing, revising.** The lane's owner builds it end to end: a medium item stays with
  its owner when that one can build it (and waits while [held](#ownership-and-the-hold)), else takes
  the first free medium seat; a hard item takes a strong seat only. Its planner builds it on the
  model that planned it (`planned_model`), or on its seat that builds and does not plan (a Claude
  account's Sonnet) where that seat meets the item's tier; handed off, it builds on the new owner's seat. Revisions
  and continuations go to its owner first. A Claude account builds a medium item with Sonnet, on the
  plan its Opus wrote, and a hard one with Opus ([below](#switching-between-opus-and-sonnet)). A
  revision that resolves a conflict with `main` goes only to a builder with a real reviewer in the
  run. A fix pass runs at `fix_effort`.
- **Conflicts the harness resolves itself.** Before any builder sees a merge of `main`, the work job
  settles what it can mechanically ([`go/internal/resolve/`](go/internal/resolve/)). First
  **Mergiraf**, a syntax-aware merge driver, merges the Rust, Markdown, TypeScript, TSX, JavaScript,
  JSON and YAML files the root `.gitattributes` gives it (`merge=mergiraf`; lockfiles and generated
  files keep git's merge), and a Rust file it merged then goes through `rustfmt` (`resolve.Format`,
  #6050), since Mergiraf does not keep the layout of what it merged: when a test-merge shows such a file would conflict, the work job registers the
  pinned release in that worktree's config (from PATH at that version, else the user's cache, else
  built from crates.io with its checksum checked; `resolve.MergirafVersion`, `MergirafSHA256`); a
  failure is logged and the merge is git's own. GitHub's runners restore it from `bot-cache.yml`'s
  entry (`harness mergiraf --install`). Then the conflicted files `resolvers` in the config names:
  `spec/INDEX.md` takes `main`'s version, and the golden traces are blessed again (`cargo jackioh
  golden bless`) once nothing else is conflicted. A `take: union` resolver keeps both sides' lines,
  for a truly append-only file; none is configured. No `git rerere`. A command that fails or leaves
  a marker puts the file back for the builder. A conflict revision with nothing left and nothing
  else asked spends no builder session: the harness commits the merge for the run's checks and
  reviewer. A revision that answers a final audit is the auditor's own fix: the audit made the
  auditor's subscription the owner, which fixes it on its seat of the audit's tier, ahead of its new
  work; handed off, it goes to the item's own tier or above.
- **The own review run** ([below](#the-own-review-run)). Every change is reviewed in a fresh
  adversarial session of its lane's reviewer: the subscription's strongest seat at or above the
  item's tier (Opus on a Claude account) reads the change cold; the model that built it fixes what
  the review finds. On the night bot that review is the second of the two runs every code change
  takes, on the same subscription and lane; on Squishy it is in the build's own run
  (`own_review_run`). Its approval at the item's tier ships the change (#2748): a medium or strong
  one a medium item, a strong one a hard item. A medium item gets up to 3 verdict rounds
  (`max_review_cycles`), then its kept work goes to its final audit; a hard item stays with Opus for
  up to 10, then the [strikes](#rating-strikes-and-escalation). Only rounds ending in a readable
  verdict count. No run merges a `main` that merges cleanly before its review; an own review run's
  final check merges one that conflicts ([The own review run](#the-own-review-run)), and a one-run
  flow leaves it for the conflict path.
- **Review runs.** They are the lane's final audit, for a head its own review run did not approve or
  could not start for in time (or one a person asked to have reviewed), and they go before every
  build and revision but a subscription's own work ([Ownership and the
  hold](#ownership-and-the-hold)). Within a tier, every other subscription goes before the one whose
  run built the head, which may still take it when none other is free, unless it is a risky change's
  audit ([Safety](#safety)), which waits for another. A medium item takes the
  weakest seat that ships it (Muse, agy, Codex, then Opus, since a Claude account's Sonnet reviews
  nothing); a hard item waits for Opus, another account's first. `/harness review strong` (or `medium`)
  asks for a review run of a bot pull request's head at that tier or stronger, and no revision.
  **The auditor fixes its own findings**: a review run installs and runs nothing
  ([Safety](#safety)), so when it asks for changes, deliver makes the auditor's subscription the
  owner of the fix (`plan.Own`, with `owner_why`) and queues the revision. **The last approver owns
  the merge**: the subscription whose approval shipped the head is recorded (`merge_owner`, and
  `cleared`'s `approver`); while the pull request waits for CI and the merge queue (`bot:merging`)
  no lane is held. A red check or a merge-queue failure on that head queues the CI fix with the
  merge owner as owner (`events.fixCI`). An [after-merge spot-check](#the-after-merge-spot-check)
  goes after every other review run.

### The plan

A plan is a delta to its issue (#6046, `bot/prompts/plan.md`): the issue is the specification, and
the plan holds what a careful builder still needs beside it. Four sections, each left out when it
has nothing: **Goal** (only where the plan corrects or narrows the issue), **Decisions** (what a
builder could get wrong, each with its reason), **Files to touch** (the table the harness reads,
`issueplan.FilesToTouch`) and **Acceptance** (each test by name, file and command), with a first line `**Human required:**` when only a person can do it. No steps, no
checklist for done and no code beyond a signature: the builder compiles and runs the tests, and the
planner cannot. It aims at about 600 words for a medium item and 1,200 for a hard one
(`issueplan.PlanWords`, a target the prompt states; the harness cuts only at 30,000 characters,
`PlanChars`). A plan written under the older template (Steps, Tests, Done when, Risks) reads as
before.

- **One write.** The planner's draft, the ignored `.bot-plan.md`, is the plan: the harness reads
  it when the call stops (`work.Worker.planning`), and the planner's final message is one line,
  its rating. A final message that is itself a plan (its sections, or any text with no draft
  beside it) still counts as one.
- **The rating first** (#6087). The prompt asks for the rating before the plan. A planner whose
  seat may not plan a hard item (`config.PlanFloor`) is told to stop at the rating when it rates
  the item hard: its run ends `planned` with a rating and no plan (`rated_only`), nothing is
  written into the description, and the item waits, `bot:needs-plan`, for a strong model. A
  planner that wrote a plan all the same keeps it, as before, and the planner after it is handed
  that plan as its draft to correct (`work.Worker.earlierPlan`, "An earlier plan"), not to write
  again.
- **What later passes read.** The builder and its fix passes get the plan whole. A review and the
  after-merge spot-check get its Goal, Decisions, Files to touch and Acceptance (an older plan's
  Risks and Tests with them), and a conflict revision gets the issue without its plan. The cut is
  made in one place, `threads.For`, on the thread a run assembled once.
- **One run plans and builds** (`plan_and_build` in `config.json`: on for the night bot since
  2026-12-18, for #6046's two-week comparison; off for Squishy and wherever a config leaves it out,
  `TestPlanCard_PlanAndBuildIsOnForTheNightBotAndOffForSquishy`). With it on, an item that
  would be planned in a lane of its planner's own subscription, its build next there on the same
  model, is claimed as one build that plans first (`plan.planAndBuild`): the planner writes the
  card and stops, the harness reads it as after any planning call and keeps it for the
  description, and the planner's own session goes on to build (`work.Worker.chainFrom`, `claude
  --resume`), told to build and not handed the task or the checks again. A CLI that cannot go on
  in that session builds in a fresh one from the whole prompt, in the same run; only Claude's
  resumes. Its effort is each call's own: the plan at the subscription's `plan_effort`, the build
  after it at its seat's or its `build_effort`. On a Claude account the plan is Opus's and a medium
  item's build Sonnet's, a new session on another model; a hard item's build goes on in Opus's. The run still stops at its plan when the planner rates the item
  above its seat, when the plan lists only forbidden paths or opens with `**Human required:**`,
  and for an item that carries `bot:plan-first`. The plan reaches the description when the run delivers; a run cut off
  before that keeps it in its result and its notes.
- **`bot:plan-first`**: a person reads the plan before it is built. Such an item is planned in a
  run that stops at the plan, never in one that goes on to build, no lane is kept for its build,
  and nothing builds it while the label is on (`queue.ReadsFirst`). Take the label off to have it
  built.
- **A plan call's own limit** (#6086). `call_timeout_minutes` is one number, the limit of every
  model call, or a number per call beside a `default` (`config.CallLimitKeys`: the roles, `judge`
  and `split`). Both bots stop a plan call at 45 minutes; every other call stops at 150 on the
  night bot and at 300 on Squishy. Each plan limit is above its bot's longest completed plan (the
  night bot's figures are on #5993; Squishy's 13 journaled plans ran 3.8 to 31.4 minutes). A plan
  call stopped by its limit fails its run with a reason that names the call limit, not a usage
  cap, and its draft is kept for the next planner.
- **Every call is told its budget** (#8032, `work.BudgetAsk`). The harness ends each prompt, a
  resumed or chained one included, with "Your budget": the call's minutes (its own limit, or what
  is left of the run's time budget when that ends first) and, on a CLI that counts them (Claude's
  `--max-turns`, Muse's `--max-model-steps`, `work.TurnCappedCLIs`), its `max_turns`. A model that
  cannot see its budget holds back or rushes for a stop it cannot see; the notes and draft asks
  still say that a usage cap or a cancel can end a call sooner.

### The own review run

After a model builds a change, it frees its lane and passes it to itself to review the change
adversarially, revise it and track its CI to the merge (#2748). The plan takes that lane too when
free: plan, run 1 and run 2 are one lane and one model, each a fresh session
([Planning](#difficulty-and-tiers)). `own_review_run` in `.harness/config.json` switches it on
(Squishy's is off: its build reviews itself in the same run).

**Before a build starts, the planner looks at the files** (#6085,
[`go/internal/plan/behind.go`](go/internal/plan/behind.go)). Sibling issues that edit the same
files were built side by side and then met in the final check below: one waited its turn and paid
for a conflict revision. So when a planned item is about to be given to a builder, the paths of
its plan's **Files to touch** table (`issueplan.FilesToTouch`) are compared with the files each
open bot pull request into `main` changes (`pulls/<n>/files`; not one
handed to a person) and with the tables of the items being built now. Sharing a path with one of
them (the same file, or a file under a directory the other names), it is **not built yet**
(`plan.WaitBehind`): its record's `file_wait` holds what it waits behind, the shared paths and
the bound, one comment says so, it keeps no label and no lane, and the lane goes to the next item.
Every plan looks again (`plan.SyncBehind`): it starts once nothing ahead of it shares a path with
it any more (the pull request merged or closed, or did not change the file after all), or
`overlap_minutes` (120) after it first waited, which bounds the item's whole wait. A path a resolver
takes (`resolvers`) is no overlap. Never held: one forced (`/harness run`, `--force`), a mode's
build, work already begun, a build that plans first in its own run (it has no table
yet), and anything under `overlap_minutes: 0` (Squishy, whose `hold_minutes` of 0 sets it). The table
is a plan, not the diff, so the final check stays the backstop, and what it finds waits its turn as before. The status issue
lists them ("N items wait behind a pull request that edits the same files"), `/harness stop`
drops the wait, and the queue's waiting column says what each waits behind.

1. **Run 1, the build** (`bot:building`, or `bot:revising` or `bot:fixing-ci`). It plans when it
   must, builds, runs the checks with up to two fix passes for those it turned red
   (`work.CheckFixRounds`), and reviews nothing (`plan.Chains` marks its plan `own_review_next`;
   its result says `review_next`). Deliver pushes and opens the pull request as a **draft** (CI
   runs on drafts); a revision's push goes on with auto-merge off. Deliver then **reserves the
   lane**: the record's `own_review` holds the subscription, the model that built the head, since
   and until when (`own_review_reserve_minutes`, 30), the head, the checks run on it, and where its
   verdict rounds are counted; `bot:reviewing` goes on and the next run starts at once (`Chain_`
   from deliver, or the status loop's same tick). The lane counts as held (`plan.ReadLanes`,
   `Lanes.Reserved`) and the own review run takes it first (`Lanes.Without`, `plan.Pairs`). The
   handoff and Claude session are kept on the pull request; run 2 resumes neither.
2. **Run 2, its own review** (`bot:reviewing`, `plan.ownReviewer`): the model that built the head
   (the reservation's `model`) fixes, and the subscription's strongest seat at or above the item's
   tier reviews (`plan.RunReviewer`), Opus on a Claude account; with no `model` recorded, its
   weakest seat at the item's tier fixes. A one-seat subscription (Muse, agy, Codex) does both.
   Every review and fix is a new instance (`work.Worker`'s `resumes`). A strong reviewer chooses
   whether to split its review across subagents; a medium one (Muse, agy, Codex reviewing their own
   builds) is told to read through the lenses in parallel, as every reviewer was before #8032
   (`work.ReviewSubagents`): its approvals are the ones the after-merge spot-check finds weakest. The first round builds
   nothing (`work.Worker.OwnReview`): a fresh session reviews run 1's head with its checks and the
   pull request's CI, read with the job's read-only token (`actions: read`, `work/ci.go`); a
   required check red there is a blocking finding, with the job's log tail. On blocking findings
   the same model fixes, the checks run again (installing first), and a fresh session reviews,
   up to `max_review_cycles` (3 medium, 10 hard), counted where the build counted them (a build's
   on its issue, a revision's on its pull request). Approved and past its final check (3): deliver
   pushes, records the votes ([the review rule](#rating-strikes-and-escalation)), marks it ready
   and turns auto-merge on (`bot:merging`); its subscription owns the merge. Rounds out: a medium
   item goes ready to a final audit (`bot:cross-review`, another subscription first); a hard
   item's is a strike. A cut-off run keeps its fixes and its review goes back to its lane (three in
   a row before any verdict send it to final audit); a dead run is requeued by housekeeping;
   `/harness stop` drops the reservation; a revision asked for meanwhile goes first.
3. **Its final check, before it goes ready** (#2948;
   [`go/internal/work/settle.go`](go/internal/work/settle.go),
   [`go/internal/deliver/settle.go`](go/internal/deliver/settle.go)), once each:
   - **Its CI again**, when round one's reading was not final. A required job red now is fixed in
     the run, with checks and a fresh review, counting toward `max_failures` (`ci_fixes`). Still
     running, it goes ready anyway.
   - **`main`**, test-merged with `git merge-tree --write-tree`. Clean, it is not merged.
     Conflicted, `main` is merged in once: Mergiraf and the resolvers, then a fix pass of the same
     model, the checks again, and a review of the merge only (`git show --remerge-diff`).
   - **Open pull requests whose changed files overlap it**, fetched (`refs/pull/<n>/head`) and
     test-merged ahead of it. **Ahead** are those approved before it at their current head
     (`cleared`'s `at`), conflict-free with `main`, open, not blocked, and not waiting for a person
     with CI green; the longest approved first. If the job could not read them, deliver test-merges
     them. Conflicting with one ahead, it **waits its turn** (`bot:waiting-turn`): approved, still a
     draft, auto-merge off, its record's `waiting_turn` holding the approving subscription and
     model, the pull requests ahead and the deadline (`overlap_minutes`, 120); no lane is held. When
     those close (`events.OnPullClosed`, the sweep, housekeeping) or the wait runs out, it is taken
     up (`plan.TakeTurn`) as a conflict revision by the same subscription and model, its lane kept
     (`turn`, `own_review_reserve_minutes`): it merges `main` (`bot:resolving`), resolves it (the
     harness first), its reviewer reviews the resolution, the clearance carries over, and it goes
     ready with no further review run.

   What it found is the result's `settle`, and the approval's comment says it.
4. **Tracking CI** is the harness's ([Stopping red CI early](#stopping-red-ci-early)). A red check
   or merge queue failure on the approved head returns to the merge owner's lane first
   (`events.fixCI`), resuming the session the own review run kept if `resume_sessions` is on ([handing work
   over](#handing-work-over)); the CI fix chains its own review run. A conflict with `main` there
   returns the same way (`bot:resolving`, [Ownership and the hold](#ownership-and-the-hold)).
5. **When run 2 cannot start**, the [hold](#ownership-and-the-hold) applies (`bot:waiting`, no lane
   kept); when it runs out, nothing may hold it (a weekly cap, Muse), or a person says
   `/harness handoff`, the review becomes a final audit (`plan.HandOffOwnReview`:
   `bot:cross-review`, marked ready) on another subscription of the item's tier first.
6. **What chains** (`plan.Chains`): every run that changes code (a build, a revision, an auditor's
   fix, a CI fix). Not a split, a conflict on a cleared change, a
   person's pull request (its reviewer must be in its run) or a build on a subscription with no
   reviewer of its own.

### Stopping red CI early

CI's `workflow_run: completed` comes once the whole run is over, so on a bot pull request the
harness does not wait for it (#2948; [`go/internal/events/early.go`](go/internal/events/early.go)):

- **Spotting it.** Each status loop tick (its runners every minute, `dashboard.StopRed`; its sweep
  every five, `events.StopRedRuns`) reads the CI runs going on the current heads of `bot/…`
  branches' pull requests. A job counts when it is a required check, a piece named after one
  (`rust (test engine)`), or a job one needs with no check's name (`config.CINeeded`:
  `what the change touches`, `e2e component`; a test holds that to `ci.yml`'s `needs`). On a
  failure it notes `ci_red_seen` and lets the run's other early jobs report for up to three minutes
  (`events.CIEarlyMinutes`).
- **Stopping it.** It records the attempt, head and time in `ci_stopped` (the last 100, seven
  days), turns auto-merge off (cancelled summary jobs count as passing), and cancels the rest. It
  queues the CI fix (`bot:revise`, `bot:fixing-ci` while it runs) with the failed jobs' log tails on
  the owning lane (`events.fixCI`, `plan.MergeOwner`). When a run holds the pull request already or
  a revision is queued, it only cancels; that run reads the head's CI as it ends.
- **Its own cancellations** are never a red run: `events.OnCI` ignores attempts in `ci_stopped`. A
  blocked, stopped or people's pull request is left alone, except a head an approval shipped with
  nothing fixed (`bot:merging`, `events.shippedOver`): the sweep's replay (`failed_ci`) queues its
  fix, marked early, for the merge owner (#5484).
- **No flake re-run first**: the fix run's builder runs the failed jobs' steps locally first
  (`plan.CILocalNote`). When they pass and nothing needs changing (`"ci_local": "passed"`), it makes
  no commit and runs no checks or review, delivery re-runs the whole CI run at no cost to
  `max_failures`, and auto-merge goes back on for a cleared head (`deliver.localPass`). A head
  re-runs so at most `ci_reruns` times (1); after that a CI fix counts toward `max_failures`, so it
  is fixed or goes `bot:blocked`. A fix that changes code runs the full local checks first.
- **No fix for what `main` has too** (#6048). Before a CI fix is queued (`events.fixCI`), the
  harness takes each job's verdict from the newer of `main`'s newest finished CI run and the merge
  queue's newest finished build (`events.MainJobs`). When every job that failed on the pull
  request failed there too, at the same step, it gets `bot:main-red` (a label of its own:
  `bot:waiting` is an item held for a subscription), its record's `main_red` and one comment naming
  the red run, and no CI fix, strike or model run (`events.holdForMain`). The sweep
  (`events.LiftMainHolds`) lifts the hold once those jobs are no longer red on `main`, and runs the
  pull request again with no commit before any fix, once a head (`main_red_rerun`): the failed jobs
  of its own head's CI, or, for a merge queue build, which cannot run again, its place in the merge
  queue, which builds it on `main` as it is now. Only a red run after that queues the fix. This run
  is not one of `ci_reruns` and the two share no count: `ci_reruns` is the re-run a CI fix's model
  run asks for when its failing check passes locally, and this one the harness decides with no
  model, so a head may run again with no commit once for each reason. A new head or a close drops
  the hold.
  The status issue lists the held pull requests under "`main` is red: N pull requests wait". The fix
  for `main` itself, a pull request that closes a workflow's red-run alert (`CI: …`), still gets its
  CI fix (`events.IsMainFix`).
- **No jobs are skipped on the fix commit**: no path filter or `[skip ci]`.
- **The merge queue's own CI**: [Evacuating the merge queue](#evacuating-the-merge-queue). Past it,
  ci.yml's `queue-cancel-*` jobs stop a failed build once its required check reports, and
  `events.OnQueueCI` queues its fix. ci.yml's `queue-supersede` cancels a rebuilt build; a build
  cancelled with no job failed is left alone (`events.QueueBuildFailed`).

Squishy runs the same code under its own labels (`squishy:revise`, `squishy:fixing-ci`) and branches
(`squishy/…`), with no status loop: the night bot's loop runs its sweep (`--companions`, every five
minutes), and `squishy-commands.yml` delivers its CI events to `OnCI`.

### Evacuating the merge queue

`main`'s merge queue ([`infra/github.json`](../infra/github.json)) takes a pull request out only once a
required check reports red, and each summary check (`rust`, `web`, `e2e smoke`, `db`) reports only
when all its jobs end. The harness takes a failed build out sooner
([`go/internal/events/evac.go`](go/internal/events/evac.go)):

- **Looking.** At every [runner gate](#the-runner-gate) tick, the night bot's process (not
  Squishy's) reads CI's newest runs (`EvacRuns`, 100) and the queue builds' jobs by conditional
  requests, and the queue's `gh-readonly-queue/main/*` refs the same way. Only when a required job has
  failed in one, a build ended without passing between a minute and the check timeout ago, or a
  queue ref has no run among those does it read the queue's order (one GraphQL query), so an idle
  queue costs nothing; it walks the queue only then, or when an entry's ref is old enough to be a
  build that never started.
- **The current build.** Each build is on `gh-readonly-queue/main/pr-<n>-<sha>`, `<sha>` being the
  head of the build ahead, or `main`'s for the first. A pull request's current build is its newest
  on that whose commit is still the head of a queue ref, since a pull request built again on the same
  commit gets the same ref name; others are never read, and one not yet started ends the look (unless
  GitHub never started it, below).
- **Whose failure it is.** Its own only when every build ahead has passed that job (or skipped it,
  or passed whole). The look stops at the first build with a required job red: it goes out when
  the failure is its own, and otherwise waits for the builds ahead.
- **A build that ended.** Left to the queue for a minute (`EvacEndedAfter`); still queued after
  that, it waits on a check that never reported, for up to `check_response_timeout_minutes` (90,
  `EvacEndedWithin`), so the look takes it out (`events.unstick`). With a required job red, it goes
  out as a red build; with none, it is requeued at the back, once per `main` commit (`requeued`,
  kept by `queue.RequeueCleared`). Stuck again, it stays out: the night bot's returns from
  housekeeping once `main` moves; a person's or Squishy's gets a comment.
- **A build that never started.** GitHub can drop a build's `merge_group` event, leaving a
  `gh-readonly-queue` ref with no CI run, which the queue would hold for its whole check timeout.
  The look reads when the queue made the head commit of each entry's ref; an entry with no current
  build whose ref has stood five minutes (`EvacUnbuiltAfter`) with no run for that commit
  (`RunsForSHA`) goes out and back in at the back of the queue (`events.unbuilt`), once per `main`
  commit, as a build that ended with no required job red does; stuck again, it stays out. A younger
  ref, or one with a run, ends the look.
- **Taking it out.** It dequeues with the bot's token and goes on only once GitHub says it is out,
  then records the build in `ci_stopped` and cancels the rest. If the queue keeps it, nothing is
  cancelled.
- **The record** (#6042). A red build is cancelled and left nothing behind, so each leaves one
  comment on its pull request, starting `<!-- queue-build <run> -->`: the jobs that failed and each
  one's failing tests (its `failures.json`, #6010). The look writes it for a build it stops
  (`events.recordQueueBuild`), and ci.yml's `queue-cancel-*` jobs for one they end
  ([`.github/ci/queue_record.py`](../.github/ci/queue_record.py)). A test that fails in the queue
  on two unrelated pull requests in a week is found by searching for its name.
- **The fix.** A bot pull request gets its CI fix in the same tick (`events.queueFix`; held,
  people's and uncleared ones are left alone), marked early, so housekeeping does not requeue it. A
  person's gets a comment naming the failed job. Squishy's own `OnQueueCI` handles its pull
  requests.

### The runner gate

GitHub runs a fixed number of hosted jobs at once for the organization (`Runners`, 60 on the Team
plan), first come first served. The gate fills them to `Target` (57, 95%) and no further, **counting
what is on them, every workflow's jobs, not CI's alone**; a run waits before its heavy jobs start,
holding no runner, until the target has room for it ([`go/internal/cigate/`](go/internal/cigate/)).
It replaced a budget of 45 jobs for CI and CD, each run counted by every job it had not finished: on
2026-12-11 pull requests waited with 21 of the 60 runners busy, since the merge queue's three builds
alone counted 51.

- **A run's size.** ci.yml's `changes` job counts the jobs the run will do past it
  (`.github/ci/matrix.py jobs`; `bot/tests/test_ci_matrix.py` holds the count to ci.yml), and the
  `gate` job after it carries it in its name, `runner gate (N jobs)` (`cigate.GateJob`,
  `cigate.Sizes`). The count takes the sharded jobs' matrices from the same files the `matrix` step
  reads, whatever lines it is handed. A run whose `gate` job was skipped has only bot selftest to do
  (`SelftestJobs`, 1). A run with no such job yet counts by its kind: CI's `FullJobs` (43, a pull
  request's full run, which `bot/tests/test_ci_matrix.py` holds to the count), a merge-queue
  build's `QueueJobs` (17), a super run's `SuperJobs` (20), a deploy's `DeployJobs` (2).
- **What a CI or CD run going holds** (`cigate.Holds`): its jobs on a hosted runner or queued for
  one (`cigate.OnRunner`), read every tick, and `AheadPercent` (10%) of the jobs past its `gate` job
  GitHub has not made yet; `QueuePercent` (25%) for a merge-queue build's and a deploy's, which never
  wait and come first. A pull request's run whose `gate` job does not exist yet (`changes` still
  runs) holds only what is on a runner: it waits for the gate's word before the rest. A run the gate
  starts is counted at first as `StartPercent` (25%) of its size (`cigate.Ask`); the tick after
  reads what it really holds. The shares are measured (2026-12-11, #6502): a green pull request's
  run started 25% to 30% of its jobs in its first 90 seconds past the gate and held 52% to 57% at
  its peak. At 50% of the jobs not made yet (all of a queue build's) and 50% of a starting run, the
  gate read 45 runners with 34 busy and started one pull request's run at a time; every runner kept
  for a job not made yet is one GitHub leaves idle, so the look-ahead stays small, and a run that
  fans out past it shows a tick later, its queued jobs holding the gate back until they have runners.
  Version one of this change kept 100% of a queue build's and 50% of the rest: it read 70 runners
  with 36 busy.
- **What the other workflows hold** (`cigate.Others`): the status loop, gather, the bots' runs,
  triage and the rest never wait, but share the runners; so do the scans once they start. Of the repository's `OtherRuns` (100)
  newest runs of each status, a run going holds its jobs on GitHub's runners (not those on the bot's
  own machines); a queued one asks for one, and one unchanged for `DeadAfter` holds only the jobs it
  has queued. Other repositories of the organization share the 60 too, and are not seen.
- **When a run fits.** While half of what it asks for at first still fits under the target: a run
  starts whole, so the target fills to within half a run of 57, not a whole run short of it.
- **The order**, filling the one target:
  - **the merge queue** first, never waiting (`max_entries_to_build`, 3,
    [`infra/github.json`](../infra/github.json));
  - **deploys and promotions** (`Deploys`: `promote-staging.yml`, `deploy-staging.yml`,
    `promote-production.yml`, and `comments.yml`, which a `/promote` comment runs it through,
    #6031), never waiting;
  - **staging's and production's checks**: super.yml's and CI on a promotion's pull request into
    `_production`, within `ReleaseJobs` (two super runs', 40) at once;
  - **`main`'s CI**;
  - **pull requests'**: ready before draft, oldest first;
  - **the scans** (`Scans`, #9282: `codeql.yml`, `mutants.yml`, `dependency-audit.yml`, `sweep.yml`,
    `battlegrounds.yml`), tests of `main` no pull request waits for. One starts, whatever its size, only when no run above it
    is left waiting and all of its jobs fit, or once it has waited `MaxWaitScan` (2 hours). A person's
    dispatch of one never waits.
  Past the target, each rung but the scans' still starts one run when none of its own holds more than `SmallJobs`,
  so `main`'s and the pull requests' CI never stop. A run of `SmallJobs` (6) jobs or fewer never
  waits, one that fits goes past a larger one that does not, and a run with only bot selftest to do
  skips the `gate` job (in any other run bot selftest waits with the rest, #9282). A person's dispatch of ci.yml never waits. A run waiting `MaxWaitRelease` (15
  minutes) or `MaxWaitPull` (30) goes first of its rung, and one that still does not fit then holds
  its rung's later runs (but small ones) back until it does.
- **Why 95% and not 100%.** GitHub serves queued jobs first come first served, so a merge-queue
  build that starts while every runner is busy queues behind the jobs already waiting. The three
  runners left over take the bots' short jobs and a build's first ones; past them a build waits
  minutes, not hours, as every CI job aims to end within eight.
- **How it waits.** ci.yml's `gate` job, which every job doing the run's heavy work needs, runs in
  the environment the repository variable `CI_GATE_ENVIRONMENT` names, `ci-runners`
  ([`infra/github.json`](../infra/github.json)), whose one required reviewer is the night bot's account,
  for pull requests and pushes to `main` (`changes` runs first, ungated, so the gate knows the run's
  size, #6038); so do super.yml's first jobs, except its schedule's
  `daily`, and each scan's `gate` job. With the variable unset nothing waits.
- **Who starts it.** The status loop, as that reviewer, every 30 seconds (`--gate-every`), and every
  sweep (bot-commands' scheduled one among them): it approves waiting runs in order while the target
  has room, each with a comment why. GitHub lists some runs whose job waits in `ci-runners` as `pending`,
  as it lists a run held behind its concurrency group, so a tick also reads each gated `pending` run
  for what it waits on and counts one waiting here as waiting (`cigate.Stalled`). Squishy's
  sweep skips it.
- **It counts what it can see** (#6037). The runs going are listed workflow by workflow
  (`cigate.Counted`: ci.yml, super.yml and the `Deploys`), `queued` and `in_progress`, each list read
  to its end (`gh.ListRunsWhole`, at most `Listed`, 1,000, GitHub's own most for a status), and the
  waiting and `pending` runs the same way. The repository's one list holds every workflow's runs,
  newest first: on 2026-12-08 its 100 newest queued runs held 97 of triage and lock conversations and
  no CI run, the 29 CI runs live sat behind them, and the gate read an empty pool and started 22 runs in 102
  seconds. The other workflows' runs come from the repository's list (`cigate.Others`), which the
  gate must read too. **When a list fails or cannot be read to its end, the gate starts nothing that tick** and
  says so (`cigate.Blind`), in its log and on the status issue; the tick after reads again. A
  workflow GitHub does not know (its list answers 404: the file is not on the default branch) has
  no runs and blinds nothing; each of `Counted` is a workflow file all the same
  (`TestWorkflows_CIAndTheSuperRunWaitForTheRunnerGate`). A list's end is a page that is not full,
  short of GitHub's 1,000 (`gh.RunsListed`), whatever GitHub's `total_count` says: on 2026-12-14 it
  counted two of CI's runs `queued` and listed one, and a gate that believed the count was blind on
  every tick (`TestCigate_ARunGitHubCountsButNeverListsDoesNotBlindTheGate`).
- **Dead runs hold no room** (#6037). A run GitHub lists as `queued` with no job, unchanged for
  `DeadAfter` (30 minutes), is dead: the gate does not count it, cancels it and logs it, forcing
  the cancel (`gh.ForceCancelRun`) when GitHub refuses it, as it refuses every plain cancel of such a
  run (409, "has not been queued yet"); a run
  waiting in `ci-runners` has its `gate` job and still counts, as does one whose jobs cannot be read.
  The status issue's runners section shows how many of the target's runners the runs going hold or
  will soon ask for, how many of them the other workflows hold, what each CI and CD run holds, and
  any dead run, as the gate itself reads them (`dashboard.GateLine`, `cigate.Read`), or
  that the gate is blind.
- **Why not GitHub's own queueing.** A `concurrency` group runs one at a time, clashes with
  `cancel-in-progress` and orders no group before another; `schedule:` fires hours late here.
- **The way out.** An admin may approve a waiting run by hand. Deleting `CI_GATE_ENVIRONMENT`
  (Settings -> Secrets and variables -> Actions -> Variables, or its entry in `infra/github.json`)
  turns the gate off for every run after.

### Ownership and the hold

Work stays with its owner unless a person hands it off (#2748;
[`go/internal/plan/hold.go`](go/internal/plan/hold.go)).

- **The owner** is the subscription that planned the item or took it up last: each planning run,
  build or revision records it (`owner`, `owner_since`, `owner_why`; a bot pull request's revisions
  answer to its issue's, `queue.OwnerItem`), else its planner (`planned_by_id`). A review run never
  changes it. `plan.Own` changes it: a final audit asking for changes gives the fix to the
  auditor's subscription; a red check, merge queue failure or `main` conflict on a cleared head
  gives it to the merge owner. Its
  builds, continuations and revisions go to it first (`plan.BuilderSeat`), as does a plan it was
  cut off in. A `build_last` owner (claude-2) keeps nothing.
- **The hold.** When the owner is blocked only by its 5-hour session (within `start_headroom` of the
  cap, or a refusal on that window, `providers.FiveHourWait`) and can start within `hold_minutes`
  (20, `.harness/config.json`; 120 until #9822, when held items had waited a median 60 minutes and
  handed-off ones 19), the item is held: `bot:waiting`, and one comment naming the owner,
  when it can start (`providers.FreesAt`, honouring `last_hour`), why, and the commands that
  release it.
- **Handed off at once** otherwise, the taker owning it (`owner_why`): a weekly cap or refusal, its
  hours, a suspension, switched off, its lanes busy, a start beyond `hold_minutes`, an owner in
  `hold_exempt` (Muse), or `--force`. Squishy holds nothing (`hold_minutes: 0`).
- **The hold ends** by `plan.SyncHolds` (each plan and sweep): once the owner can start,
  `bot:waiting` comes off and the owner takes it next; when it runs out or the owner's state is not
  waited for, it is released to anyone. A held item shows in the status issue, `status` and the
  plan's reason as "held for `<owner>` until <time> (<why>)".
- **A change's own review run is its builder's** ([The own review run](#the-own-review-run)): held
  or handed off as a final audit on another subscription (`plan.HandOffOwnReview`), as
  `/harness handoff` does at once.
- **The lane owns its pull request until it merges** (#2948): a `main` conflict on a cleared bot
  pull request goes to its `merge_owner` first (`events.fixCI`, `plan.Own`), held or handed off by
  the same rules, carrying `bot:resolving`; so does one waiting its turn, on the approving model.
- **No person merges a bot pull request** (#8695), so none gives its lane up to wait for one. A record
  from before then may still hold `merge_owner_gave_up`, which `queue.MergeOwner` reads.
- **A plan's build is its planner's**: the plan keeps its lane for the build (`build_next`); a
  5-hour cap within `hold_minutes` holds it (`queue.BuildReserved`, no lane kept); anything else
  hands it off and drops the reservation (`plan.Release`, or the taker's claim).
- **A freed lane takes its own work first** (continuations, its pull requests' revisions, its own
  review run, its planned build, held items) before review runs, new plans and builds, after forced
  plans only (`plan.Pairs`), while its session can still be resumed
  ([below](#handing-work-over)). A run stopped by `job_budget_minutes` continues at once there.
- **`/harness handoff`** (level 2, on an issue or a bot pull request) releases the item from its
  owner and any hold to the next subscription that may build it. `/harness handoff medium` and
  `/harness handoff hard` also set that difficulty label (others off, the bot's rating dropped),
  which the bot never changes. `/harness handoff human` acts as a `human` label: `human` on, the
  bot's labels off (`bot:waiting` among them), the bot unassigned and both people assigned. Each
  answers in a short reply. A run holding the item keeps it until it delivers
  (`handoff_requested`). Any handoff drops a kept Claude session once the new owner's run delivers.

### Switching between Opus and Sonnet

Every Claude account runs Opus (strong) and Sonnet (medium). A run starts on the weaker one that meets the
item's difficulty and moves its builder as the work needs (`work.Worker.Switch`), never below it: a
hard item, or an [escalated](#rating-strikes-and-escalation) one, stays on Opus.

- **The builder chooses**: its report's header may carry `"next_model": "opus"` or
  `"next_model": "sonnet"`, taken for the next pass once the round is reviewed.
- **Sent back twice on Sonnet** moves it to Opus (`work.SwitchUpAfter`).
- **The planner's rating**, given or raised in the run, moves it to the weaker model that meets it.

Review runs take the lane's final auditor. Each round's record names its model, the result lists
`switches`, and the run's comment says why. A one-model lane (Muse, agy, Codex) never switches.

### Every model change is a new agent

The prompt cache is per model, so every model change is a new `claude` call in the same job and
lane, from its prompt and the item's handoff:

- **A builder's switch** is a fresh call. `work.Worker.resumeFrom` resumes a kept session only when
  `sessions.Family` of its model matches the call's.
- **The own review run** reviews on Opus and fixes on the building model, each a new instance.

Claude Code's advisor tool (`--advisor`) is not used: every Claude call runs with
`CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` set (`runner.QuietEnv`).

### Claude models and efforts

The configuration names the aliases `opus` and `sonnet`, never a version, so every run uses the newest
release of each (`TestEfforts_NoClaudeModelIsPinned`). On every Claude account (#8718):

| Work | Model | Effort | Set by |
|---|---|---|---|
| planning | Opus | `high` | `plan_effort` |
| building a hard item, its revisions and fixes | Opus | `medium` | `build_effort`, `fix_effort` |
| building a medium item, its revisions and fixes | Sonnet | `high`; `medium` on claude-1, claude-3 and claude-7 (a test, below) | the Sonnet entry's `build_effort`, `fix_effort` |
| reviewing, medium or hard | Opus | `medium` | `review_effort` |
| the consult on an item that failed three times | Opus | `xhigh` | `config.ConsultEffort` |
| building what the consult planned | Opus | `high` | `config.EscalatedEffort` |
| an after-merge spot-check | Opus | `high` | `config.SpotCheckEffort` |
| surveys and the judge | Opus | `high` | `effort` |

Why: Anthropic's guide has both models start at `medium`, and says that where a result can be checked, the
cheapest way to a high success rate is to run everything at a low setting and only the failures again at a
higher one ([effort](https://platform.claude.com/docs/en/build-with-claude/effort)). CI and the review are the
check here, and the escalation is the second run. A fix runs at its build's effort, since a change of effort in a session throws its prompt
cache away. Nothing Anthropic publishes measures a review at `medium`: the [after-merge
spot-check](#the-after-merge-spot-check) does, so raise `review_effort` if what it finds in Claude's approvals
goes up. The spot-check keeps an effort of its own, so a change of `review_effort` does not change what measures
it (#9822). Surveys and the judge came down from `xhigh`: they were 21% of the Claude spend, and the judge
approved 259 of 263 suggestions. Effort levels are recalibrated with each release, so check this table when a new one arrives.

**Sonnet's test** (#9822, from 2026-12-28). A Sonnet build at `high` takes 35 minutes and $0.94 at the median,
against 10 to 17 minutes and $0.27 to $0.38 before the newest Sonnet, and the case for `high` rests on the Sonnet
before it. claude-1, claude-3 and claude-7 build at `medium` and the other accounts at `high`, about 130 builds a
side a week. Compare first-review send-backs, spot-check findings, minutes and cost per build after a week, then
set every account the same. That many builds show only a large difference in quality.

Squishy has no Sonnet seat and keeps its own efforts (`.squishy/providers.json`). An earlier test of Sonnet at
`high` against `xhigh` ended on 2026-12-07 at `high` (#5846;
[`2026-11-09-model-setup.md`](2026-11-09-model-setup.md)).

### How hard it is

The difficulties are medium and hard. The planner rates by this rule, which its prompt holds word
for word (`work.DifficultyRule`, its number `work.HardFiles`):

An item is **hard** if any of these holds, and **medium** otherwise:

1. **Engine rules:** the rules or the resolution loop (`crates/engine/src/`).
2. **The AI:** its decisions or its search (`crates/ai/src/`).
3. **Design across crates:** a change several crates or apps must agree on.
4. **A migration:** a database migration, or moving data or state between shapes.
5. **Big:** about 40 files or more changed in all, the tests included.

Torn between the two, take the harder. A medium item is planned and built by a medium model (Muse,
Gemini or GPT) or planned by Opus and built by Sonnet, and approved by a medium or strong one (Opus on a Claude account, possibly
its own lane's); a hard one by Opus alone. A plan whose **Files to touch** table
(`issueplan.FilesToTouch`) lists only paths the bot may not change goes to the people
([`human required`](#priority-and-human)).
### Rating, strikes and escalation

- **Rating** (#317 part 8). The planner of an item no person rated starts its answer with
  `<!-- bot: {"difficulty": "medium|hard", "why": "…"} -->`, judged by [how hard it
  is](#how-hard-it-is). Deliver labels the item, records `difficulty_by` and comments why. A
  rating is never lowered, and a person's label is never replaced (the planner is told not to
  rate it). An `easy` rating, or a plan with no rating line, is medium, the bot's own rating, so a
  later planner may raise it (#735). The sweep labels what is left bare
  (`sweep.difficultyLabels`): a planned issue gets medium, a bot pull request its issue's label,
  or medium; an issue waiting for its plan is left to the planner.
- **Strikes** (`go/internal/stepup/`). A run that failed for the item's own sake is a strike: a
  failed run, a build or revision its reviewer would not approve, a review run that rejected its
  head, a CI fix whose head CI still fails, a run that died. Infra, a usage pause, a halt or a
  stop is none. Strikes count on the issue (a bot pull request's on the issue it closes); only a
  head that meets the review rule and is green in CI (or merges), an escalation or a block resets them.
- **The escalation** (#8718). At three strikes (`config.StepUpAfter`) the item is escalated, whatever its
  difficulty and whoever set it, and that label stays as it is. Its plan no longer counts, and an open pull
  request is rebuilt: it closes, its branch is kept as `bot/old/issue-<n>-<date>`, and the issue builds again
  from `main`, the old pull request and what went wrong named in the prompt.
  1. **The consult**: a strong model, at `xhigh` at least, is told how it failed, finds out why and plans it
     anew (`work.Worker.consultText`).
  2. **The build**: a strong model builds that plan, and revises and fixes it, at `high` at least.
  3. **Blocked**: the next strike (`config.EscalatedStrikes`) labels it `bot:blocked` for a person. A
     person's requeue starts over, with no strikes and no escalation.

  A consult that ends with no plan is no strike: it is tried again, up to `max_failures` in a row. A pull
  request that closes no issue, or a split, has nothing to plan and goes straight to its try at `high`. An
  approved, green head or a merge ends the escalation. `/harness rebuild` on a bot pull request or its issue
  rebuilds at once and escalates nothing. A run whose builder never worked opens no pull request.

**The review rule** (`go/internal/reviewrule/`). A commit ships when no model's rejection of it
stands and an approval at its item's tier approved it (#725, #2748): a medium or strong model's
for a medium item, a strong model's (Opus) for a hard item, from any subscription, the builder's
own included (its adversarial reviewer, a fresh session on its lane), so an item normally ships at
the end of its [own review run](#the-own-review-run) (on Squishy, of its build or revision run).
The [after-merge spot-check](#the-after-merge-spot-check)
measures this self-review. Where it measured it weak, a subscription turns it off (`self_approval:
false`, #8157, on the four Muse ones): a medium model's approval of its own family's build counts
toward no tier (`reviewrule.SelfApproval`), so the change goes from its own review run to a final
audit, which never goes to a medium seat of that family (`plan.ReviewSeat`). From 2026-11-30 to
2026-12-17 the spot-check found blocking problems in 18 of 54 Muse builds that Muse had approved,
against 4 of 27 medium Claude builds that Opus had.
- Votes are kept per commit, one per review, with the voter's tier and subscription
  (`provider`) and the subscription whose run built the commit (`built_by`, "" when no bot run
  did), from the plan job's record, never the model job's. A cleared commit's record keeps
  `built_by` beside its `approver` (provider, family, model, tier). Votes with no `built_by` count
  under one strong approval from any subscription (`reviewrule.Counted`, `reviewrule.Tiers`).
- A change still short of the rule (its own review run did not approve it in its rounds or could
  not start, or no model on its subscription could review it) is labelled `bot:cross-review`, and
  a review run reads it from scratch, on another subscription of the item's tier when one is
  free, else on its own (never, for a [risky change](#safety) another could audit). That final audit
  installs and runs nothing, since it holds another subscription's login; CI runs every check.
- When the rule holds, auto-merge turns on, pinned to that commit.
- **The merge queue.** Auto-merge puts the pull request in `main`'s merge queue
  ([`infra/github.json`](../infra/github.json)) once its checks pass; the queue lands it after CI
  passes on `main` with it on top. One failed check there cancels the rest of that run (ci.yml's
  `queue-cancel-*`), and a cleared head the queue took out (`events.OnQueueCI`, on
  `gh-readonly-queue/main/pr-<n>-<sha>`) gets a CI fix with that run's logs at once. The last
  approver owns the merge (#2748): this fix, like one for a red check on the pull request, goes
  first to the subscription whose approval shipped the head (`merge_owner`), ahead of its new work
  and with the hold's rules. The fix merges `main`, is reviewed like any revision, is capped like
  any CI fix (three, `max_failures`, then `bot:blocked`), skips no test, and requeues at the back.
  One the queue took out with no failed build goes back in from the housekeeping pass, once per
  commit of `main` (`queue.RequeueCleared`), unless a person took it out. Every hold
  (`queue.HoldMerge`: a revision asked for, `/harness stop`) and every conflict with `main` takes
  it out of the queue.
- **A conflict does not undo the reviews.** A commit that meets the rule is recorded as cleared
  (`cleared` on its pull request's record). When `main` then conflicts with it, the revision that
  resolves it needs no review run: its own run's reviewer (medium or strong) reviews the
  resolution adversarially, and its approval clears the new commit, whichever subscription built
  it, even for a hard item. That holds only when the revision started from the cleared commit and
  changed only the files the merge left conflicted; deliver redoes the merge with git and
  compares. A builder with its own reviewer in the run takes such a revision first. Anything more,
  a branch someone pushed to after the reviews, or a change short of the rule goes back under the
  rule, and the pull request's comment says why.
- Blocking findings make the auditor's subscription the owner of the fix (#2748): it fixes it in a
  revision run of its own, on its seat of the audit's tier, ahead of its new work; its own review
  run's approval at the item's tier ships it, else another final audit. A rejection stands until
  the same model approves the commit or the commit changes; each is a strike.
- Whenever the rule is not met, auto-merge is off. A review of a commit that moved since does not
  count.
- If no subscription that could give the missing review is set up, the change waits in
  `bot:cross-review` until one is, or until you merge it yourself.

### The after-merge spot-check

An item ships on one approval at its tier, most often its own lane's. A strong model of another
subscription measures what that self-review misses
([`go/internal/spotcheck/`](go/internal/spotcheck/)).

- **The sample.** Every 5th medium or hard bot pull request merged into `main` (`spot_check_every`
  in `.harness/config.json`; 0 checks none, as on Squishy), counted in the state file
  (`spot_checks`' `count`, `events.SpotCheckMerge`), never drawn. Follow-up issues' own pull
  requests (`spot_check_of`) are not counted.
- **The review.** Opus at `high` (`config.SpotCheckEffort`), on a subscription other than the builder's, and other than the approver's
  while another is free (`plan.ReviewSeat`), reads the merge commit against its first parent
  (`work.Worker.SecondReview`'s `prepareMerged`) with `bot/prompts/spotcheck.md`, and runs
  nothing. It goes after every other review run. The pull request carries `bot:reviewing` while
  it runs; a run that dies requeues it, and the third failed try records `failed`.
- **The verdict blocks nothing and reverts nothing.** An approval records `clean`. Blocking
  findings open one issue, `Patch: follow-up to #<pr> from the after-merge spot-check`, labelled
  `bot:build` and the change's difficulty, linked from the pull request; the check records
  `findings`.
- **The record.** `spot_checks`' `checks` keeps the newest 100: pull request, issue, difficulty,
  commit, builder, approver, reviewer, verdict, findings and follow-up, for the usage history
  (#2749).

### Handing work over

Every change is reviewed in a fresh session of its lane's reviewer: in its [own review
run](#the-own-review-run) on the night bot (its pull request a draft until that run approves), in
the build's own run on Squishy. A change with no reviewer in its run that still holds a conflict
marker gets one more fix pass; if a marker is left it ends not approved and nothing is pushed.
Deliver also greps the bundle's changed files for markers and refuses a push that holds one.

A run cut off half-way (quota, clock, login, halt) pushes a build's work to its branch and a
revision's to `bot/wip/<pr>`, which the next revision starts from when the pull request has not
moved; it goes once a revision delivers or the pull request closes. Every builder keeps an ignored
`.bot-notes.md`: a `## State` rewritten in place (plan, done, next, decisions, dead ends) and a
`## Log` line before and after each long step. Both and the session's end are saved on the item
(`journal.Compact`), and the next run starts with a "Picking up from another agent" section. It is
the owner's if it can take it, else the item waits up to `hold_minutes` ([Ownership and the
hold](#ownership-and-the-hold)).

**A person's Claude session hands over too** (CLAUDE.md rule 14,
[`.claude/skills/handoff/`](../.claude/skills/handoff/SKILL.md)): one comment on the issue or pull
request, edited in place, marked `<!-- jackioh-session:handoff -->` (`config.SessionHandoffMarker`).
A claim puts the newest `journal.SessionHandoffKeep` (3) handoffs of trusted people (level 1 or
more in `trust.txt`) under the agent's journal, each cut to `journal.SessionHandoffChars` (6,000).
No command, vote or mention is read from one (`commands.CommandLines`).

**A Claude run can resume its own session** (`resume_sessions`, off since #9822; #2748,
[`go/internal/sessions/`](go/internal/sessions/)).
The next run of an item on the **same subscription** goes on in the session the last one left
(`claude -p --resume <id>`): a builder's (first pass, fix, revision, an own review run's fix
passes) or a cut-off planner's; reviews are never kept. A plan, run 1 and run 2 each start fresh
(#2903), but with `plan_and_build` a plan and its build are one run and one session ([The
plan](#the-plan)); a kept session resumes in a run continuing a cut-off build, revision or plan,
or the item's next CI fix or revision on its pull request. The work job packs the session's file
(`$CLAUDE_CONFIG_DIR/projects/<worktree path, non-alphanumerics as ->/<id>.jsonl`, without
subagent transcripts), redacted, gzipped and encrypted with the subscription's vault key, into
`session.enc` beside `result.json`; one over `sessions.MaxBytes` (4,000,000) is not kept. **The
run's `work` artifact is the store** (14 days, `bot-night.yml`); deliver records a pointer
(`session`) on the item while its next run could use it, and drops it when another subscription's
run delivers after a model call, when the item closes (the daily prune also deletes any
`sessions/*.bin` on `_bot-state`), or when a newer session could not be kept.

The work job fetches the artifact (`GET /actions/artifacts/<id>/zip`, token with `actions: read`)
and extracts only `session.enc`, refusing paths outside the zip or an over-cap file. Squishy's
`squishy-run.yml` lacks `actions: read`, needed before its `resume_sessions` could go on. It resumes
only when the record is this subscription's, same kind and model family (`opus`, `sonnet`), and
the worktree holds the commit it stopped at; the call gets a "Resuming your own session" section.
Any failure falls back to a fresh session with the full prompt and handoff. `result.json`'s
`session` records `resumed`, `fallback`, `tried` and `call`, and the journal a `Session:` line.
`resume_sessions` in `config.json`: off for both bots. It was on for the night bot until #9822: a resumed
revision cost 2 to 4 times a fresh one, with no clear gain in time or approvals. Only Claude resumes;
`work.NewSessions` and each backend's `Argv` are where others would go.

A plan is handed over the same way: the planner writes its plan into the ignored `.bot-plan.md`
(`work.PlanDraftFile`, the one file it may write; [The plan](#the-plan)). A cut-off planning
session leaves it as a `draft` handoff, and the next planner gets an "An unfinished plan from an
earlier run" section. A finished plan or a person's plan in the description replaces it; no
builder gets one.

**The journal** (#342). Every run also appends a section to `<issue>.md` on the orphan
`_bot-journal` branch ([`go/internal/journal/`](go/internal/journal/)), a pull request's runs
under the issue it closes: run, subscription, models, ending, a line per step (model calls,
checks, merges of `main`, the stop) and the builder's notes. The pull request's description and
every "Paused" comment link it. The work job puts it in the worktree as the ignored
`.bot-journal.md`, and the first prompt asks the builder to update its `## State` from it. A file
over 300,000 characters drops its oldest runs' notes first.

**A job that is killed** keeps its work too (#342). After every builder pass, check run and review
the work job rewrites `result.json` as a pause of kind `died` (head, commit bundle, handoff,
steps); upload and deliver run `if: always()`. A cancel stops the run as a pause. Deliver treats
`died` as a pause; a vanished runner's item goes back as a run that died. A cut-off run that made
no progress after a model call counts, except for a halt, the machine's disk or a stop before any
call, and three in a row block the item. A build or revision starts only 5 points under a 5-hour
cap (`start_headroom`).

### When a run outgrows its runner

A hosted runner has 16 GB, and one of the checks, `cargo clippy --workspace --all-targets`, takes up to 14 GiB
by itself. The runner's agent and all its job starts seem to share one systemd service (GitHub does not say so;
the logs of lost runs read as such a service's do in a virtual machine), and systemd stops a service whole when
the kernel kills any process of it for lack of memory. So `bot-night.yml` starts the run through
[`own-cgroup.sh`](own-cgroup.sh): a cgroup of its own, capped 2 GiB under the machine's memory, with 4 GiB of
swap where the image has none. Past the cap the kernel kills the run's biggest process, a `rustc` or a test,
and that command alone fails (`signal: 9, SIGKILL`). A check that runs out of time is killed with every process
it started ([`go/internal/gates/`](go/internal/gates/)), so its build does not go on beside the next one.

`result.json`'s `memory` has the least memory that was free, read every five seconds, and how many processes the
kernel killed; the job's log says both as they change (`work: memory: …`). A run lost all the same shows as
"The hosted runner lost communication with the server", which GitHub reports about 45 minutes after the runner
stopped: read the time from the model step's end, or from the log's "The runner has received a shutdown signal".

### Setting up each subscription

None of these is an API key: each is the login of one account.

- **Claude** (`claude-1` to `claude-8`), a GitHub secret each: log in with `claude`, run
  `claude setup-token` and paste its token (good for a year) into the secret. `claude-1` is
  `CLAUDE_CODE_OAUTH_TOKEN`. A token reaches only its account's model job, in a private directory.
- **ChatGPT and Google** (`gpt`, `agy`, both off, #5779), once, on the machine, as each one's own
  user, from `aws ssm start-session --target <instance>`:
  - `sudo -iu agent-gpt codex login --device-auth`, then Sign in with ChatGPT;
  - `sudo -iu agent-agy agy`, then sign in with the Google account and quit;

  Each CLI refreshes its own login there; don't copy those files.
  [`archive/aws-machine/README.md`](archive/aws-machine/README.md) has the rest.

- **Meta** (`muse-1` to `muse-4`), secrets `MUSE_1` to `MUSE_4`: each the
  `~/.config/muse/auth.json` of its own `muse login` **on Linux** (macOS keeps it in the Keychain;
  on a Mac use an `ubuntu:24.04` container, install with
  `curl -fsSL https://dev.meta.ai/install.sh | bash`, then `gh secret set MUSE_<n> < auth.json`,
  one container per login). Never reuse that login: the vault keeps it refreshed.

Codex and Muse can also log in from a secret on GitHub's runners: `"login": "secret"`,
`"runs_on": "ubuntu-latest"` and a `secret` (`CODEX_AUTH_JSON`: `~/.codex/auth.json`;
`MUSE_AUTH`: Muse's `auth.json` or a per-token Meta API key). Codex's refreshed login is kept
encrypted on `_bot-state` (**the vault**), keyed from that secret; pasting a fresh login wins.

**Provider policies.** Each provider has its own policy on scripted use of a personal
subscription:
- OpenAI recommends API keys for CI and advises against this setup on public repositories.
- Google steers headless use towards API keys.
- Anthropic's limits assume ordinary individual use per account.

## It no longer waits for the subscription to be quiet

`claude-1` is shared with you and with
[bright-bots-harness](https://github.com/jgoetzmann/bright-bots-harness), but no subscription sets
`quiet_check` in `providers.json`, so the `gate` job asks one question:

1. **Is there work a free subscription can take?** (`harness peek`, read-only). If not, the run
   ends; otherwise it goes ahead on the cheapest subscription the work allows.

The quiet machinery (`harness quiet`, the gate's "Wait until the subscription is quiet" step,
`quiet_check`, `.harness/config.json`'s `quiet`) never fires. A run on `claude-1` names its model
step "Build, check and review", which bright-bots-harness reads as this bot spending the shared
subscription; any other run names it "Work on another subscription".

## One night, step by step

**Who plans (#1455).** With `"controller": true` in `.harness/config.json`, the status loop
(`bot-status.yml`, `harness dashboard --controller`) is the planner while it goes. Each tick its
sweep asks the gate's question (`plan.Peek_`) and, when there is work, plans as the plan job does,
under the state file's planning lock. For each run it claims the item with `pending:<ref>`, writes
the plan to the state branch (`plans/<ref>.json`), starts `bot-night` with `plan_ref` and the plan's
runner, CLI, secret name and shared flag, and puts the run's id on the claim once GitHub lists it
(`bot-night <ref> on <runner>`). It plans until nothing more can start. Such a run skips the gate,
the plan job and deliver. Its model job's first step (`harness plan-fetch --check`) holds the
runner, CLI, secret name and shared flag to the plan and to `providers.json`, and stops the job
before any step gets a secret when one does not match.

**Who delivers (#1537).** The loop delivers the runs it started. Each tick, before it plans, the
sweep takes every such run that has ended, reads its plan from the state branch, downloads its
`work` upload and delivers as the deliver job does, on a fresh clone. GitHub lists runs newest
first, so the state file keeps each run the loop started until it is delivered (`loop_runs`), and
one the newest 100 leave out is read by its id. Each try is recorded first (`loop_deliveries`); a
failed one is retried on the next tick, three times at most, and meanwhile the run counts as going
(its item and lane stay held). After the third try, or 30 minutes after the run ended, the item is
housekeeping's, as a dead run's is. A failure is a note in the sweep, never the end of the loop.

While the loop goes (its run in progress and its sweep ticked in the last 15 minutes), nothing else
starts a plain run: a scheduled run stops at its gate and a delivery chains none. A run a person
starts for an item, a mode or by force gates, plans and delivers itself, under the lock. When the
loop is gone everything works as below (rule 13). Plans are pruned after a week
([`go/internal/controller/`](go/internal/controller/)).

1. **plan** (seconds, no model; one at a time). It runs only after the gate says go, and stops at
   once on `.harness/HALT` on `main` or `/harness halt`. It requeues what a dead run left with its
   live label and queues a revision for any bot pull request that conflicts with `main`. It keeps
   owners' holds (`bot:waiting`, [Ownership and the hold](#ownership-and-the-hold)). If a lane is
   free it claims one item and its subscription ([who takes what](#subscriptions)): each
   subscription's own work first (a cut-off or paused item, a revision of its pull request, the own
   review run of its build, in the lane the build reserved, an item held for it), an item's owner
   first, and starts another run while lanes and work are free; each claim starts the next.

   **Surveys.** Once a lane is spare (`suggestions.spare_lanes`, 1; `plan.Spare`: free on
   subscriptions that may start a build or a plan now, not inside `start_headroom` (5%) of a cap,
   with a runner free and nothing queued they can start), it runs suggestion surveys, each on one
   area of `suggestions.areas` (`rules`, `ai`, `server`, `client`, `ui`, `tests`,
   `battlegrounds`: the mode whole, from its rules to its screens, #9960) no running survey holds;
   its `suggest.running` record holds lane −slot until delivery or housekeeping ends it. Nothing caps
   how many suggestions it makes in all (#6293): it goes on while lanes stand spare, and since an
   approved suggestion joins the queue, which the planner hands out before any survey, it can never
   suggest faster than the lanes build. `suggestions.max_open` (20) only pauses surveys while that
   many suggestions await a verdict (open with `bot:suggestion`: an approved one loses the label, a
   rejected one closes), a judge that has stopped answering; 0 never pauses them. A survey goes first to a subscription
   `suggestions.survey_on` names (Muse, `muse-1` to `muse-4`, medium seat, no excess rule), which
   owns what it opens (`plan.Own`). Anywhere else it runs only once no such subscription has surveyed
   for `suggestions.fallback_hours` (24; `suggest.survey_on_at` is its last claim, and one running now
   counts), the owners' choice on #6051, and then on excess compute alone
   (`plan.SurveyProvider`, `plan.SurveyExcess`, `plan.SurveyCount`, `providers.SurveyRoom`): on a
   strong seat, by the load balancer's order, in a 5-hour window that holds a survey of one
   suggestion (`run_costs.suggest`: `any`, 8.3%, the survey itself, plus `each`, 3.7%, a suggestion and
   its judging) plus, while the queue holds work the planner may start (`plan.Queued`: not `human`,
   `tracking` or waiting for another issue), `suggestions.work_reserve` (half) of the dearest run that
   work could still need there (a hard plan's 12%), with its week at or under its even pace plus
   `WeekPaceSlack` (5 points). Work on hold reserves nothing: it waits for a person, not the window.
   The survey then asks for as many suggestions as the rest of that room holds, at most
   `suggestions.per_survey` (4); one on `survey_on` asks for all 4. A forced one (`/harness suggest
   --force`) runs anywhere, for 4. A survey is due `suggestions.idle_minutes` (0) after
   `suggest.idle_since`, the clock each sweep tick keeps from the lanes still spare once the status loop
   has started all it can (`plan.SpareNow`): work starting on one lane leaves the others' clock running,
   so the tick after lanes first stand spare surveys on them, whatever else it starts. It never offers again what `suggest.declined` logs
   ([`go/internal/declined/`](go/internal/declined/)), save a part the judge named worth building
   alone ([item 7](#suggestions-that-approve-themselves)); one with the same title is not opened. A
   judge then reads its suggestions, and one it approves goes ahead as it opens
   ([Suggestions that approve themselves](#suggestions-that-approve-themselves)). The survey
   (`prompts/suggest.md`) and its judge (`prompts/judge.md`) share one rubric, `prompts/rubric.md`,
   which each takes as `$rubric`. Each suggestion has one class (`fuzz`, `checks`, `telemetry`,
   `refactor`, `ai`, `fairness`, `security`, `data`, `polish`, `feature`), which the footer names. A
   class sets no priority (#9620): a suggestion opens with none, and the judge's approval puts it at
   `priority:low`.

   Once a day it prunes the state file: an item's record goes 7 days after its thread closed, a
   closed thread's bulky parts at once (`plan.Prune`; the Contents API stops returning a file past 1
   MB).
2. **work** (up to about five and a half hours, holding only the chosen subscription's secret), on
   that subscription's own runner, where the CLI and a machine login sit in its user's home; a
   Claude token is written only into a private directory for the job ([setting
   up](#setting-up-each-subscription)). The runner deletes its working files and package store
   after. A worktree on `bot/issue-<n>` (or the pull request's branch, with `main` merged in), then
   the install. A build with no plan yet starts with a planning session on the planner's model. A
   build or revision that hands its lane to its [own review run](#the-own-review-run)
   (`own_review_run`) runs the builder and the checks, gives the builder up to two fix passes for
   checks it turned red, and stops; the own review run, next on the same subscription, starts from
   the pushed head with a review round. Squishy's run does both. Up to ten rounds:
   - a builder session on the builder's model (`claude --model sonnet --effort xhigh`, say) that can
     read, edit and run commands;
   - the checks from `.harness/config.json`, any also red on untouched `main` marked not this
     change's fault: `cargo fmt --check`, `cargo clippy`, the `cargo jackioh` catalog, patches,
     spec and comment-density checks (`comments check`, the ratchet CI's tools tests hold), the cargo tests, and the web's unit tests the change can affect
     ([`web-gate.mjs`](web-gate.mjs), without the daily audio, fx and asset tests): what
     `vitest --changed` selects, plus each test that reads a changed file by its path; a change to a
     language's words runs only the tests that can read a language (#10756). The WASM
     module is built only for a test to load or when what builds it changed; any other crate change
     is compiled for its target, unoptimized (#8277). The check's last lines say
     what the module and the tests each took. A check with a `scope` runs what CI would run for the change (#6045,
     [`go/internal/gates/scope.go`](go/internal/gates/scope.go)): `scripts/ci-scope.sh` prints the
     lines the diff turns on, and a check scoped to one (rustfmt and clippy to `clippy`, the web's
     tests to `web`) is skipped when it is off. The cargo tests (`"scope": "rust"`) run their command
     once for each group of `.github/ci/rust-test.toml` whose `rust_<group>` line is on, `{group}`
     being the group's `test` as `.github/ci/matrix.py` prints it, all inside the check's one
     `timeout_minutes` (30, #6758: the tools crate's own group, `tools, wasm`, takes about 23 minutes to
     build and run on CI's four-core runners): the groups of the crates the diff touches first, then the rest in CI's
     order, and no group when every Rust line is off. Whatever the harness cannot read runs
     everything. A check that runs out of time is inconclusive: it blocks nothing, never runs again
     on `main`, and CI decides; the run's summary names the groups that did not fit. A run that
     passed every group of the crates the diff touches and ran out of time only in the others leaves
     those to CI, and is not counted as running out of time (#6310): a broad change turns on groups
     no 30 minutes holds, and CI runs them anyway. With `rest_minutes` (3 for the cargo tests), the
     groups of the crates the diff does not touch get only that long once the touched ones passed,
     and the rest is left to CI the same way (#148): before it, every bot pull request's tests ran
     the whole 15 minutes then allowed, nearly all of it on groups CI runs again. Of those, the groups
     whose crates a touched group already compiled run (`Group.Warm`, #8277), and any other is left to
     CI without being started (`Group.Cold`): it mostly compiled past the 3 minutes. The server's groups drop CI's opt-level flags
     (`OneBuild`), so its crates compile once here, not once per flag. The `checks` step records a check
     left to CI as `left to CI: <name>`, not red. Each delivery counts the rest, and a check that ran
     out of time in most of its last twenty builds (11) gets one
     `human` issue saying so, once
     ([`go/internal/deliver/gatetimeouts.go`](go/internal/deliver/gatetimeouts.go)). On the bot's
     machine a run skips checks marked `"machine": false` (clippy and the tests), which CI runs, and
     its builder and reviewer check only what they changed (two shared vCPUs);
   - when `main` moved and merges cleanly, it is merged again and the checks rerun;
   - a reviewer session on the reviewing model, which may read and run but not edit, told to find
     every reason the change should not ship; in an own review run, a required check red in the pull
     request's CI on the reviewed head is a blocking finding too;
   - on blocking findings, red checks or red CI, a **fresh** builder fixes them.

   A change with no reviewer in its run that still holds a conflict marker gets one more fix pass;
   if a marker is left, it ends not approved and nothing is pushed. A planning run's plan goes back
   as the item's handoff.

   The harness puts back anything the builder changed under `.github/`, `.harness/` or `bot/` and
   records a blocking finding. A run whose thread closed stops at its next checkpoint. On a halt, a
   `stop`, the usage stop or the clock it commits its work in progress ([handing work
   over](#handing-work-over)) for its owner's next run, held for the owner up to two hours when only
   its 5-hour session stopped it. Every builder pass, check run and review leaves a checkpoint a
   killed or cancelled job hands on. An item cut off three runs in a row without progress is
   blocked. A failure not the item's fault (an expired Claude token, the CLI refusing to start, a
   call failing within a minute with nothing to show, dependencies that will not install on
   untouched `main`) leaves the item queued without counting against it and starts no further run
   that night. A builder session that failed and changed nothing ends the run failed. An approved
   change is delivered exactly as the reviewer saw it.
3. **deliver** (seconds, no model). It trusts nothing the model job wrote: the bundle's branch must
   be the head the result names and descend from where the work started, the branch on GitHub must
   not have moved, no forbidden path may change and no changed file may hold a conflict marker. Then
   it pushes (never with force) and opens or updates the pull request. A build or revision handing
   its lane to its own review run opens a draft (CI starts), keeps auto-merge off, reserves the lane
   (`own_review` on the record, `bot:reviewing`) and starts that run ([The own review
   run](#the-own-review-run)). The own review run's deliver pushes its fixes and, when it approved,
   marks the pull request ready, unless its final check found a pull request ahead of it that it
   conflicts with: then it waits as a draft (`bot:waiting-turn`, #2948). It turns on auto-merge only
   when the review rule holds, no `review_paths` file, migration or lock still needs its final audit
   ([Safety](#safety)) and `main`'s protection requires every CI check, recording the approver as
   merge owner; otherwise the change waits for a review run (`bot:cross-review`) or for you. A
   review run that asks for changes makes its subscription the fix's owner and queues the revision;
   an after-merge spot-check records its verdict and opens its follow-up ([The after-merge
   spot-check](#the-after-merge-spot-check)). A change never approved becomes a draft labelled
   `bot:blocked`, with the findings. It records usage and tokens, keeps a refreshed login and a
   handoff, appends the run to the item's journal ([handing work over](#handing-work-over)), applies
   a `/harness handoff` that came during the run, and starts the next run if a lane and work are
   free.

## Safety

- **Two gates before `main`.** An adversarial reviewer approves the change: the builder lane's
  reviewer in the [own review run](#the-own-review-run), a fresh session at the item's tier (a
  medium or strong model for a medium item, Opus on the same account for a hard one), whose approval
  ships it (#2748); or, when that never approves, its final audit, a review run on another
  subscription. The own review run uses the builder's subscription and login, so it installs and
  runs the branch as the build did; an audit's findings are fixed by the auditor's subscription in a
  revision run (a final audit runs nothing, holding another login), whose own review run must
  approve. Opus on another subscription [spot-checks](#the-after-merge-spot-check) every 5th merged
  medium or hard change. Then every CI check must pass before auto-merge merges. Deliver turns
  auto-merge on only after finding every `required_checks` check in `main`'s protection; without
  protection, or with `auto_merge` off, it hands the item over (`human required`): a setting only a
  person can change. When GitHub refuses auto-merge (or the protection cannot be read), it records
  `merge_retry` and the sweep tries again (`merge_retries`, `queue.RetryMerge`), up to
  `queue.MergeRetries` (3) times at that commit, then hands it over.
- **No person merges a bot pull request** (#8695): `ready for merge` and `person merges` are retired
  (`config.RetiredMergeLabels`; the sweep deletes them). Two automatic checks stand in for one:
  - **A change that loosens a check that judges it goes back for a revision** (`mergegate.Loosens`,
    `deliver.sendBack`, `source: loosened`): a ban gone from a `clippy.toml`, an ESLint rule turned
    off or down, more `eslint-suppressions.json` entries, a strict TypeScript option turned off. The
    revision is told to put the check back and fix the code instead (CLAUDE.md rules 12 and 15).
  - **A risky change waits for a strong model's final audit** (`deliver.auditFirst`): one touching a
    review path (`review_paths`), or held by a merge gate below, merges itself only once Opus approved
    its head, on another subscription when one is set up (`review_floor` strong, `audit_waits`,
    `plan.ReviewSeat`); the builder's own lane's Opus counts only when no other subscription can give a
    strong review (`providers.StrongElsewhere`). While one can, the planner never sends the audit to the
    builder's lane, not even for `/harness review`: it waits for one that is busy, near its cap or
    outside its hours.
    The review paths: `rust-toolchain.toml`, `rustfmt.toml`, the crates'
  `clippy.toml`, `.cargo/`, the vitest, vite, eslint, TypeScript and Cypress configs,
  `wrangler.jsonc`, `apps/edge/`, `apps/web/public/_headers`, `.npmrc`, `.nvmrc`,
  `pnpm-workspace.yaml`, `scripts/promote-production.sh` and `scripts/promote-staging.sh`.
- **Some wait for that audit only on a condition** (#2986; `deliver/mergegate.go`,
  `internal/mergegate`). A database migration (`migration_paths`) merges itself unless it loses data
  (outside SQL comments, function bodies included: a drop of a table, schema or column, `TRUNCATE`,
  `DELETE FROM`, an `UPDATE … SET` with no `WHERE` of its own, `UPDATE … FROM` included, a
  subquery's `WHERE` not counting; any `DROP` but of a function, trigger, index, view or constraint,
  and any `DROP … CASCADE`), changes access (a policy created, altered or dropped, row-level
  security on, off or forced, `GRANT`, `REVOKE`, `ALTER DEFAULT PRIVILEGES`, a `SECURITY DEFINER`
  function, the `auth` or `storage` schemas), or edits or deletes a migration `main` has. A manifest
  or lock (`Cargo.toml`, `package.json`, `lock_files`: `Cargo.lock`, `pnpm-lock.yaml`) merges itself
  unless a lock gains a package name `main`'s lacks, or a changed `Cargo.toml` names a package its
  `Cargo.lock` does not hold; a version change merges itself. Each comment names the statement or
  package that sends it to a strong audit. `build.rs`, the server's `Dockerfile` and the rest of
  `scripts/` merge themselves, `scripts/ci-scope.sh` too: ci.yml runs the base's copy and only reads
  the pull request's `LINES=`, so a pull request cannot shrink its own CI.
- **It cannot change its own rules.** `.github/`, `.harness/`, `bot/`, `.claude/`, `.mcp.json`,
  editor and devcontainer config, git hooks, `.gitattributes` and `.gitmodules` are
  `forbidden_paths`, enforced in the work job (put back, the next builder told) and in deliver
  (refuses the bundle). Untracked Claude settings and `.mcp.json` are deleted before every model
  call; calls run with `--strict-mcp-config` and only their role's tools (`--tools`, matching
  `--allowed-tools`), so no session has Workflow, the scheduling tools or the web.
- **The model never holds a GitHub write token.** The `work` job has one model secret
  (`secrets[...]`) and a read-only Actions token (which also reads [code scanning
  alerts](#code-scanning-alerts) and may dismiss none), and the model's environment has neither GitHub
  token nor another subscription's login. Pushing, commenting and labelling happen in `plan` and
  `deliver`, which run no model, on GitHub's runners, and see only whether each secret is set.
- **Each subscription is walled off on the machine**: a Linux user whose home no other can read, no
  `sudo` or Docker, its runner (`night-vm-<id>`) taking only its jobs; no inbound connections, and
  outside contributors' workflows wait for approval.
- **Text from GitHub is data.** Issue text, comments, reviews and CI logs reach the model fenced and
  labelled as data. Comments from people outside the trust list are left out, and their commands
  never start a runner.
- **Four off switches.** `/harness halt` (`start` undoes it), `/harness stop` for one item,
  `/harness suspend <subscription>` (`resume <subscription>` undoes it), and a committed
  `.harness/HALT`, which only someone who can push to `main` can lift. Halt and suspension are
  separate.
- **Usage.** Claude and Codex report each subscription's 5-hour and 7-day usage; the bot counts
  minutes for the others. Past its caps no new call starts on a subscription, and a refused call
  parks it until the reset while the item moves elsewhere.
- **Refreshed logins** from a secret (Codex rotates its own) sit on `_bot-state` only encrypted
  (AES-256 with an HMAC, via `openssl`) under a key derived from the subscription's secret. A
  machine login never leaves the machine.
- **A Claude run's own session** ([resumed sessions](#handing-work-over)) holds every tool output.
  It is kept in the run's `work` artifact, redacted and sealed with the subscription's vault key;
  only a pointer goes on `_bot-state`.

**What it cannot rule out.** The model has a shell and its login (`curl`, `wget`, `ssh` denied), so
an injection could leak that login or leave something for that subscription's next run (never
another's). The defences: only the trust list starts work, and each login can be revoked. Read a
stranger's issue before you label it `bot:build`.

Transcripts stay on the runner unless `upload_transcripts` is on (the repository is public).
`result.json` (the builder's report, the findings, the check output) and the git bundle are always
uploaded, for 14 days.

## Setting it up

1. **The machine** ([`archive/aws-machine/README.md`](archive/aws-machine/README.md)): build it, log each machine
   subscription in, register the runners, deploy the starter.
2. **Secrets** (Settings → Secrets and variables → Actions):
   - The Claude accounts' tokens, one secret each ([setting up each
     subscription](#setting-up-each-subscription)); `CLAUDE_CODE_OAUTH_TOKEN` alone is enough.
   - `BOT_GITHUB_TOKEN`: a classic token for `jgoetzmann-bot`, a collaborator with write access,
     with the `public_repo` and `workflow` scopes only (not fine-grained). Without it the bot uses
     the Actions token, whose pull requests start no CI, so auto-merge never fires.
3. **Labels, the state branch and the repository settings**, once, with an admin token (a logged-in
   `gh` works), and the `harness` binary (`cd bot/go && go build -o ~/.local/bin/harness
   ./cmd/harness`, or `go run ./cmd/harness …` in `bot/go`; [Working on the
   bot](#working-on-the-bot)):

   ```sh
   cd bot
   harness setup --repo-settings   # labels (created, or brought back to config.Labels), _bot-state branch, auto-merge, branch protection
   harness doctor                  # says what is still missing
   ```

   `--repo-settings` allows auto-merge, deletes merged branches and protects `main` so every check
   in `required_checks` must pass.
4. **Try it**: comment `/harness build --force` on an issue and watch `bot-night` in Actions.
   `workflow_dispatch` on `bot-night` takes `dry_run`, which records every GitHub write instead.

## Operating it

| I want to | Do this |
|---|---|
| see what it is doing | the pinned issue **Night bot status** (#148, labelled `night bot` and `tracking`), rewritten every two minutes by `bot-status.yml` (one job loops five and a half hours; an hourly schedule restarts it). The sweep runs five minutes after the last ended, the statistics every 10 minutes, the runner gate every 30 seconds. Under 1,500 REST calls left this hour, rewrites come every five minutes (the `rate:` line). Each tick rereads `.harness/providers.json` from `main` and `secrets` in the state file. The issue says each fact once, in this order: first, in capitals, whether the night bot needs more hard or more medium work and how many issues of each (`dashboard.NeedsWork`, #148), or one line that links [the needs issue](#the-needs-issue) while that is open; a headline; **Idle lanes, and why** (`dashboard.ExcessSection`, #3659, #5731): a verdict, then every subscription with a lane free and exactly why it is not working: no issue it can pick up (`dashboard.NoIssue`), with how the queue falls for it and whether a survey may fill it, or why it may not start (no runner room, near a cap, outside its hours, backing off with what its last run failed on; `dashboard.Idle`), the ones switched off in one line; **Needs a person**, only when something does (hand-overs and `bot:blocked` items, `dashboard.PeopleSection`); **Working now**: each lane's work, every subscription as a box saying what it does or why not, with its usage (`dashboard.LanesBoxes`), and the last runs in a line (`dashboard.RunsLine`); every runner as boxes (`dashboard.BoxSlots`, the gather box with how far it has played of `GATHER_HOURS`) and the runner gate, redrawn every minute (`dashboard.RefreshRunners`), its busy jobs' table folded and explained in one comment (`dashboard.Explain`); the queue in the planner's order, with who takes each item or what it waits for ([`go/internal/waiting/`](go/internal/waiting/)); each subscription's usage, caps, models and hours, folded, with a link to [the usage issue](#the-usage-issue) (`usage_issue`) and the disk and memory; the statistics; the other bots' sections; and the full status folded. Or `/harness status`, or `harness status` in `bot/` |
| see what it has done | the same issue's statistics (`bot/go/internal/stats/`), counted every 10 minutes by the loop (`dashboard --stats`) and kept between counts (`stats.Pulls`); `harness stats --force` in `bot/` counts now. Runs, outcomes, pull requests, lines, model hours, tokens and cost over 6 hours, 24 hours, 7 days and all time, then by day, per subscription and model; each set's card win rates over the last three patches with 1,000 games ([`go/internal/cardsets/`](go/internal/cardsets/), `cardsets.OutliersShown`); every merged pull request and who built and approved it. A rewrite without `--stats` keeps the issue's block. |
| stop everything now | `/harness halt`; for a lock nobody can lift by comment, commit `.harness/HALT` |
| start again | `/harness start` (and delete `.harness/HALT` if you committed it) |
| stop spending one subscription for a while | `/harness suspend <subscription> [reason]`, with its id as `/harness status` lists it; `/harness resume <subscription>` lifts it. For good, set `"enabled": false` in `.harness/providers.json` |
| run now, outside a subscription's hours | `/harness run`, `/harness build --force`, or Actions → bot-night → Run workflow |
| see each subscription | `/harness status`, or `harness providers` in `bot/` |
| add a subscription, or change its hours, limits or model | set its secret or machine login and edit `.harness/providers.json`; a new machine one also needs `setup.sh` and `register-runners.sh` ([`archive/aws-machine/`](archive/aws-machine/README.md)) |
| look at the machine | `aws ssm start-session --target <instance>`; it powers off after 30 idle minutes and the starter wakes it for a job |
| set how hard an item is | label it `difficulty:medium` or `difficulty:hard` (Opus only), or leave it to the planner's rating ([how hard it is](#how-hard-it-is)) |
| hand an issue to people or to the bot | label it `human` or `bot:build` ([Triage](#triage)) |
| build one of the bot's suggestions | comment `approve` on it, or label it `bot:build`, as any issue; `reject` closes it |
| start a failing pull request over from `main` | `/harness rebuild` on it or its issue; three strikes do it by themselves, an escalation ([below](#rating-strikes-and-escalation)) |
| ask for a review only | `/harness review [strong\|medium] [notes]` on the bot's pull request |
| keep the bot off an item altogether | label it `human` |
| change what a run decided | `/harness revise <notes>` on its pull request ([No questions](#no-questions)) |
| give the bot back an item it handed you (`human required`) | do the part its summary names, take the label off, then `/harness build` |
| change which subscription is spent first | reorder `priority` in `.harness/providers.json`; with `balance` on, it orders only subscriptions with the same room and runs held ([the load balancer](#difficulty-and-tiers)) |
| have an item picked up sooner or later | label it `priority:high`, `priority:medium` or `priority:low` |
| stop one item | `/harness stop` on its issue or pull request |
| drop an item it is working on | close the issue or pull request: nothing the run made is delivered or queued again |
| retry something it gave up on | fix what it asked about, then `/harness build`; `harness forget <n>` clears the failure count |
| read what the model did | the run's `work` artifact: `result.json` and the bundle (`upload_transcripts` adds the sessions) |
| change the rounds, budgets or checks | edit `.harness/config.json` in a pull request |
| let someone else command it | add a line to `.harness/trust.txt` |
| know when the bot has run short of work | the issue **Night bot needs new work** ([The needs issue](#the-needs-issue)), open only while it has |
| see how each subscription's usage works out over time | the pinned issue **Night bot usage** ([The usage issue](#the-usage-issue)), redrawn every 30 minutes; the CSV files on the `_bot-usage` branch ([The usage history](#the-usage-history)); `harness usage backfill` in `bot/` refills them |

## The usage history

The status loop records every subscription's usage (#2749) as CSV files on the unprotected orphan
branch **`_bot-usage`** ([`go/internal/usage/`](go/internal/usage/)), the identity's
`usage_branch`, turned on by `usage_history` in `.harness/config.json`; Squishy keeps none. The
branch deploys nowhere ([docs/deploy-cloudflare.md](../docs/deploy-cloudflare.md)). A failed read
or write is a warning; the loop, the run and the delivery go on.

**The files**, under `usage/`: `readings-`, `ticks-`, `pools-`, `sessions-` and
`runs-YYYY-MM.csv` by the UTC month of each row's time, `weeks.csv`, and `backfill.json`, the
backfill's marker. Times are UTC RFC3339, utilizations percent, flags 1 or 0, unknowns empty. A
new column joins at the end of its header (an older file is rewritten under it). No row twice: a
reading per subscription and `observed_at`, a run per `run_id`, a tick per subscription and `at`,
a session or week per subscription and reset.

**Where the rows come from.** A run keeps its readings in its `result.json` (`readings`): the start
ping, what each call streams (every 15 seconds, `work.Worker.noteReading`), Muse's and agy's
`/usage` before, every ten minutes during and after each call, and a refusal, each with the caps in
force. It keeps one only when a window moved a point, a reset, status, cap or refusal changed, or
ten minutes passed (`ThinPoints`, `ThinEvery`), at most 400 a run (`MaxRunReadings`). Its delivery
(`controller.Deliver` or a night run's deliver job) puts them, in the same write as its usage
(`providers.NoteUsage`), and the run's row in the state file's spool (`usage_spool`, at most 2,000
lines of each kind, `SpoolMax`); no delivery pushes the branch. The claim leaves `usage_facts` in
the plan. At each
five-minute tick the loop takes, from what the status issue already read (`dashboard.Looked`), the
spool's rows, each subscription's newest state-file reading no run handed on, a tick row per
subscription when anything changed (at least hourly, `TickEvery`), and the pools' row. Every 30
minutes (`FlushEvery`) and when the loop ends, it writes them to its shallow clone of the branch in
`RUNNER_TEMP`, derives closed sessions and weeks, draws the usage issue (`usage.Draw`), commits and
pushes with the job's token, then empties those rows from the spool. A push refused because the
branch moved is redone on the new tip up to three times (`PushAttempts`); any other failure keeps
the rows for the next flush.

**Sessions and weeks** are derived once a window's reset is six hours past (`SettleAfter`): a loop's
first flush looks back 40 days (`DeriveLookback`), each later one two (`DeriveRecent`). A window is
its subscription and the reset its readings name, within 10 minutes for a session and 3 hours for
a week (`ResetSlack`, `WeekSlack`), each derived once. `unused_at_reset` is 100 minus the last
reading before the reset; the share under the cap left unspent is `cap_max - util_last_read`.

**The backfill.** The first flush that finds no `usage/backfill.json` reads `_bot-journal` (one
shallow fetch): a runs row for every run section dated 2026-10-06 or later (`BackfillSince`), and a
readings row for each cut-off whose line names the reading and its reset (or a refusal and its
end), then derives what it can; missing lines leave cells empty. `harness usage backfill
[--since YYYY-MM-DD]` reads it again and adds only the rows the branch lacks.

**What it never records:** a prompt, the model's text, tool output, a reason's or note's words, a
token or a secret; a status, outcome or model that is not a short id is left empty. No model call
reads usage.

`usage/readings-YYYY-MM.csv`, one row per real reading:

| Column | Meaning |
|---|---|
| `observed_at` | when it was read (the loop's: the state file's `observed_at`) |
| `subscription` | whose |
| `source` | `ping`, `stream`, `usage-command` (Muse's and agy's `/usage`), `refusal`; empty for the loop's |
| `during` | `before`, `call`, `after`, `tick` |
| `run_id` | the night run that took it; empty for the loop's |
| `util_5h`, `util_7d` | the 5-hour session's and the week's usage |
| `resets_5h`, `resets_7d` | when each window resets |
| `status` | `allowed`, `allowed_warning`, `rejected`, … |
| `cap_5h_in_force`, `cap_7d_in_force` | the cap the run held it to (`providers.Provider.CapsAt`); empty for none |
| `refused_until` | added: a refusal's end |

`usage/ticks-YYYY-MM.csv`, one row per subscription per tick when anything changed, at least
hourly; a row stands until the next (at most 75 minutes, `TickCovers`):

| Column | Meaning |
|---|---|
| `at`, `subscription` | the tick, and whose |
| `enabled`, `suspended`, `in_hours` | flags: switched on (not past `off_from`), suspended, inside its `schedule` |
| `last_hour_now`, `late_week_now` | flags: its last hour lifts its 5-hour cap; its late week holds (`providers.LastHourOf`, `LateWeekHolds`) |
| `cap_5h_now`, `cap_7d_now`, `hard_cap`, `start_headroom_5h` | the caps in force (`CapsAt`), its hard cap, the 5-hour start headroom |
| `util_5h`, `util_7d`, `reading_at`, `reading_age_min`, `resets_5h`, `resets_7d` | its newest reading, when, how old |
| `refused_until` | a refusal not over yet |
| `lanes_allowed`, `lanes_held`, `runs_held`, `planning_held` | lanes in force now (`lanes_by_cap`), its lanes held, its runs, its planning runs |
| `state` | `working`, `ready`, `idle`, `capped`, `outside-hours`, `backing-off`, `off`, `no-runner` (`waiting.Subscriptions`, `usage.States`) |
| `queued_for_it`, `waiting_for_it` | queued items it may take, and of them those no run takes next |
| `held_for_it` | added: items held for it (`bot:waiting`) |
| `runs_plan`, `runs_build`, `runs_revise`, `runs_review` | added: its runs by kind |

`usage/pools-YYYY-MM.csv`, the pools at a tick, when anything changed and at least hourly:

| Column | Meaning |
|---|---|
| `at` | the tick |
| `github_slots_used`, `aws_slots_used`, `plan_lanes_used` | runs on GitHub's runners and the AWS boxes, planning runs |
| `queued_<kind>_<difficulty>` | the queue by kind (`plan`, `build`, `revise`, `review`) and difficulty (`medium`, `hard`, `unrated`) |
| `oldest_wait_min` | the longest-queued item's wait |
| `github_slots`, `aws_slots`, `plan_lanes` | added: their limits (`max_parallel`, `machine_parallel`, `plan_lanes`) |
| `queued`, `held_for_owner` | added: the whole queue, items held for their owner |

`usage/sessions-YYYY-MM.csv`, one row per closed 5-hour session (by its reset's month):

| Column | Meaning |
|---|---|
| `subscription`, `started_at`, `reset_at` | whose, and its five hours |
| `cap_min`, `cap_max` | the lowest and highest 5-hour cap in force |
| `peak_util`, `util_last_read`, `unused_at_reset` | highest reading, last, 100 minus the last |
| `hit_cap_at` | first reading, refusal or tick at or over the cap in force |
| `minutes_capped`, `minutes_capped_with_work_queued` | minutes `capped`, and of them with work queued for it |
| `last_hour_used` | points risen in its last hour |
| `runs`, `model_minutes`, `cut_offs`, `refusals` | runs ended in it, their model minutes, those stopped at a 5-hour cap or by a refusal |
| `overshoot_max` | highest reading minus the cap in force then, in points |
| `readings` | added: readings it was derived from |

`usage/weeks.csv`, one row per closed week:

| Column | Meaning |
|---|---|
| `subscription`, `reset_at` | whose, and its reset |
| `peak_util`, `util_at_reset`, `unused_at_reset` | highest reading, last, 100 minus the last |
| `first_capped_at` | first reading or tick at or over its weekly cap |
| `days_refused` | days refused within the week, to a tenth |
| `runs`, `model_hours`, `tokens`, `usd_reported` | runs ended in it, model hours, tokens, reported USD |
| `readings` | added: readings it was derived from |

`usage/runs-YYYY-MM.csv`, one row per delivered run:

| Column | Meaning |
|---|---|
| `ended_at`, `run_id`, `subscription` | the result's `finished_at`, its night run, whose |
| `models`, `kind`, `item`, `difficulty` | its seats' models (joined with `+`), `plan`/`build`/`revise`/`review`/`suggest`, its thread, difficulty |
| `outcome`, `stop_reason` | how it ended; `5-hour cap`, `weekly cap`, `refusal`, `time budget`, `halt`, `stop`, `infra`, `died`, or empty (`usage.StopReason`) |
| `model_minutes`, `tokens_in`, `tokens_out`, `tokens_cached`, `usd_reported` | as its journal section says (USD is the CLI's API-price figure, not a bill) |
| `util_5h_start`, `util_5h_end`, `util_7d_start`, `util_7d_end` | first and last readings of each window |
| `queue_wait_min` | time queued before its claim (`usage_facts`) |
| `previous_subscription` | the thread's last run's subscription (`usage_facts`) |
| `session` | added: `resumed`, `fresh`, `none` |
| `handed_off` | added: why it changed subscription (the claim's `owner_why`): `cap`, `time budget`, `person` (`/harness handoff`), `other`, or empty |
| `model_calls` | added |
| `opened`, `approved` | added (#6051): of a `suggest` run, how many suggestions it opened and how many its judge would approve (`usage.JudgeApproved`); empty on every other run |
| `asked` | added (#6294): of a `suggest` run, how many suggestions its plan asked for (the plan's `count`, sized to its window, #6293), which prices `run_costs.suggest.each`; empty on every other run and on a survey delivered before it (the backfill cannot recover it) |

## The needs issue

**Night bot needs new work** (#10499, [`go/internal/dashboard/needs.go`](go/internal/dashboard/needs.go))
tells people the bot has run short: one issue for both the hard and the medium work it wants, labeled
`night bot` and `tracking`, so no bot takes it. The status loop keeps it at each rewrite of #148; no
other run does.

- **Opens** once lanes want work and a suggestion survey runs to fill them. The lane a survey holds
  counts as wanting work, since the survey runs only for want of an issue.
- **Rewritten** when its counts change, and only then.
- **Closes** once every lane that may start has had work for `EnoughFor` (30 minutes). The same issue is
  reopened the next time, so there is never a second. One a person closes stays closed until the bot
  has had enough work in between.

The state file keeps `needs_issue` (`issue`, `open`, `muted`: a person closed it, `enough_since`). A lost
number is found again by its labels, title and marker (`<!-- jackioh-bot:needs-work -->`). A failed call is
said in the loop's log and tried again at the next rewrite. A halted bot leaves it as it is.

## The usage issue

At each flush (the loop's first tick and every `FlushEvery`) the loop draws the history from its
clone of `_bot-usage` into a pinned issue, **Night bot usage** (#2749,
[`go/internal/usage/issue.go`](go/internal/usage/issue.go)), before the push. A failed drawing is a
warning.

The loop opens it once, labels it `night bot` and `tracking` (`dashboard.Labels`, which keeps queue
paths off it) and pins it; the state file keeps `usage_issue` (`{"issue": 2751, "pinned": true}`).
A failed pin (GitHub allows three) is logged and retried at the next drawing. When the number is
lost or the issue closed, an open issue with its title and marker (`<!-- jackioh-bot:usage -->`)
by the bot or a trusted author is adopted (`dashboard.Trusted`, `dashboard.Find`), else a new one
opened; a removed label is put back. Squishy draws none. #148 links it from its subscriptions.

Sections fold (`dashboard.Fold`); charts are mermaid `xychart-beta` bars and lines; hours are in
`timezone`; a section with no data yet says so. Subscriptions follow #148's lanes order.

| Section | What it shows |
|---|---|
| 1. Headline | per subscription, 7 days: sessions capped, median unused at reset, minutes capped with work queued, weekly peak and cap time, cut-offs by reason, cost, its first suggestion |
| 2. 5-hour usage, last 48 hours | per Claude account, hourly readings against the cap in force, resets named |
| 3. Weekly usage, last 4 weeks | per weekly subscription, daily readings against the weekly cap |
| 4. Hour of day, last 14 days | `▁▂▃▄▅▆▇█` tables: mean 5-hour usage, cut-offs (`CutReasons`), share capped |
| 5. Left on the table | per account per day: mean unused at reset, and rises outside its runs |
| 6. Time capped | per account per day: minutes `capped` with work it may take queued |
| 7. Idle with room | per account per day: minutes idle with no run held, by why (`IdleReasons`) |
| 8. Lanes and runners | hourly, 7 days: lanes held and allowed; GitHub slots, AWS slots, planning lanes |
| 9. The queue | hourly, 7 days: queued by kind and difficulty, held for owner; holds; median wait |
| 10. Cost | per account per day: model minutes, tokens, USD; a line a day of surveys (how many, where, their minutes and USD, the suggestions they opened and how many their judge approved, #6051); per approved item, median minutes and USD |
| 11. Overshoot | runs stopped at a cap, highest and 90th-percentile points past it (`OvershootShare`), to tune `LastHourSlack`, `HardCapMargin`, `start_headroom` |
| 12. The shared account | per day, rises outside the bot's runs (`SharedAccounts`: claude-1) |
| 13. Weekly walls | per medium subscription, last 4 weeks and this: peak, weekly-cap time, days refused |
| 14. Holds and handoffs | holds (one lasting `hold_minutes` less a tick, `HoldTick`, ran out), handoffs by reason, resumed against fresh sessions |
| 15. Tuning suggestions | `subscription \| providers.json key \| now \| suggested \| the evidence` |
| 16. The raw data | the files linked, and `=IMPORTDATA("https://raw.githubusercontent.com/<repo>/_bot-usage/usage/sessions-YYYY-MM.csv")` for a public repository, else download and import |

A rise outside the bot's runs (`usage.RisesOutside`) is one of at least `RisePoints` between two
readings in a session while none of the subscription's runs went; a run spans its first to last
reading, or else its model minutes before its end (`RunSpans`).

**The tuning suggestions** are computed and the harness applies none: it cannot edit its own
limits. A Claude session outside it, or a person, applies one its evidence supports in
`providers.json` (or `config.json`), by pull request, and says why it declines one; a higher cap is
its subscription's owner's call. "Now" is the loaded config. Each rule is a function in
[`go/internal/usage/suggest.go`](go/internal/usage/suggest.go) with its thresholds named there; a
rule over sessions needs `SuggestMinSessions` (4). Windows are 14 days (`SuggestDays`) unless said.

| Rule | Key | When | Constants |
|---|---|---|---|
| a 5-hour cap may go up | `limits.five_hour` (or `off_hours.five_hour`) | hit with work queued in half its sessions, no rise outside its runs; +10, at most its hard cap | `CapRaisePoints`, `CapHitShare`, `ReserveUnusedPoints` |
| a 5-hour cap, or its lanes, should come down | `lanes`, else `limits.five_hour` or `limits.five_hour_minutes` | the 3-day least-squares trend of weekly readings (12 hours at least) passes its weekly cap by the reset | `ProjectSpan`, `ProjectMinSpan`, `CapStep` |
| two lanes, or three, may be too many | `lanes_by_cap.high`, `lanes_by_cap.top.lanes` for an account it names, or `lanes` | 3 sessions in a week went past `providers.LastHourSlack` with two or more runs going | `LaneSessions`, `LaneWeek` |
| `start_headroom` may be too small | `start_headroom.five_hour` | of 4+ runs started inside it, over half cut at the 5-hour cap within 10 minutes; +5 | `HeadroomMinRuns`, `HeadroomCutShare`, `HeadroomCutMinutes`, `HeadroomStep` |
| `last_hour` is being wasted | `last_hour` | in 3 sessions its last hour lifted the cap with work queued, no run, under a point used | `LastHourWastedSessions` |
| `hold_minutes` needs moving | `hold_minutes` (config.json) | over 4+ holds, the median outlasted a handoff's median wait, or over half ran out; 5-minute steps | `HoldMinHolds`, `HoldRanOutShare`, `HoldStep` |
| the plan load may move | `roles` | a medium subscription hit its weekly cap before day 6 in 2 weeks (plans to Opus), or left 50% unused (plans to it) | `PlanLoadDay`, `PlanLoadWeeks`, `PlanLoadSpare` |
| a run's cost has moved | `run_costs.<role>.<difficulty>` | 10+ uncut runs alone on their account whose 75th-percentile 5-hour share is 5 points off (#5337); for a survey priced by its suggestions (#6294), of 10+ such runs that record `asked`, `suggest.each` is the least-squares slope of share on suggestions asked (with 2 or more counts among them; it moves at 2 points off) and `suggest.any` the 75th percentile of each run's share less that slope times what it asked for (read against the committed `each` when every run asked for the same count) | `RunCostMinRuns`, `RunCostPercentile`, `RunCostStepPoints`, `RunCostEachStepPoints`, `RunCostEachAskedValues` |

**Under GitHub's limit.** The body stays under `dashboard.MaxBody` (65,000): it shrinks in named
steps (`usage.Shrinks`), said under its title, coarsening the hourly then the daily charts, then
section 4 to Claude accounts; past that, sections are cut from the bottom, 14 first, keeping the
suggestions and the raw data (`usage.Cuts`).

## Squishy

`@squishy-squooby` is a second bot (#60): this harness run from `.squishy/`
(`HARNESS_HOME=.squishy`, `go/internal/identity/`) on its own Claude Max account. It takes only
what a person hands it (a `/squishy` command, a `squishy:*` label or an assignment) and makes no
suggestions; workflows hand their issues to the night bot, except the weekly agent instructions
issue (#3676).

| | Night bot | Squishy |
|---|---|---|
| Account | `@jgoetzmann-bot`, token `BOT_GITHUB_TOKEN` | `@squishy-squooby`, token `SQUISHY_GITHUB_TOKEN` |
| Commands | `/harness <verb>`, `@jgoetzmann-bot <verb>` | `/squishy <verb>`, `@squishy-squooby <verb>` |
| Labels | `bot:build`, `bot:building`, … | `squishy:build`, `squishy:building`, … (`squishy:resolving`, `squishy:merging`, `squishy:waiting`, and `squishy:waiting-turn`, which its one-run flow never puts on); a retired `squishy:working` reads as held |
| Lanes | a Claude account's by its 5-hour cap in force (`lanes_by_cap`) | its account's own `lanes` (2) |
| Branches, state, journal, usage | `bot/issue-<n>`, `_bot-state`, `_bot-journal`, `_bot-usage` | `squishy/issue-<n>`, `_squishy-state`, `_squishy-journal`, and no usage history |
| Switches | `.harness/` (`config.json`, `providers.json`, `HALT`) | `.squishy/` (the same; the trust list is `.harness/trust.txt`) |
| Workflows | `bot-night.yml`, `bot-commands.yml` | `squishy-run.yml`, `squishy-commands.yml` |
| Subscriptions | the pool above | `claude-squishy` only (`CLAUDE_CODE_OAUTH_TOKEN_SQUISHY`): Opus for every role, on GitHub's runners |

Everything else is the night bot's: reviews, CI fixes, handoffs, `human`, priorities, forbidden
paths, merge gates (`review_paths`, `migration_paths`, `lock_files` in `.squishy/config.json`),
deciding for itself ([No questions](#no-questions)), and the hand-over archive. Squishy builds,
checks and reviews in one run (`own_review_run: false`, no [own review run](#the-own-review-run)),
opens its pull request ready, and its reviewer's approval ships it
([the review rule](#difficulty-and-tiers)). It holds nothing for an owner (`hold_minutes: 0`,
[Ownership and the hold](#ownership-and-the-hold)), `/squishy handoff [medium|hard|human]` works as
the night bot's, and it spot-checks nothing (`spot_check_every: 0`).

**Its modes.** Each is a command, or a label beside its queue label:

| Label | Command | What it does |
|---|---|---|
| `squishy:build` | `/squishy build` | a plain build (an explicit `build` takes a mode label off) |
| `squishy:split` | `/squishy split` | an Opus session answers with sub-issues (`prompts/split.md`, `go/internal/split/`), opened as GitHub sub-issues linked by "blocked by", each with its **Plan** (Decisions, **Files to touch** and Acceptance, as a planner's, so the overlap hold and the forbidden-paths hand-over read it, #8032), difficulty and the parent's priority, queued `squishy:build` |
| `squishy:split-bot` | `/squishy split bot` | the same, queued `bot:build`; the Plan counts as a strong plan |

A split leaves the parent `squishy:tree` with a checklist; once every sub-issue closes, the sweep
queues a close-out that checks its "Done when" against `main` and closes it or opens what is
missing. `/squishy stop` on a tree stops its open sub-issues (the night bot's by commenting
`@jgoetzmann-bot stop`).

**One owner per issue.** Neither bot takes the other's issue: its queue, state, pull request, mode
or tree labels, or assigned to it (`queue.Owner`); take those off to hand it over. A bot acts on
the other's comment only when it is a bare `stop`, and never answers it. The night bot knows
Squishy's words by its marker (`marker` in `.harness/config.json`'s `others`,
`identity.Other.Wrote`); one from `@squishy-squooby` without it is a person's (#961, #3508).
Squishy reads everything from `@jgoetzmann-bot` as the night bot's.

**The weekly hygiene run.** Tuesdays at 22:07 UTC, `.github/workflows/hygiene.yml` (#839, #888)
opens, each unless its last is still open, two issues that hand cleanup to a bot (`difficulty:hard`;
each pull request merges itself once approved, #8695): `Architecture: weekly hygiene, dead files and archives, <date>` (`bot:build`, #3676)
and `…, agent instructions, <date>` (`squishy:build`). The second carries a digest of Anthropic's
guidance the workflow's model reads (on `CLAUDE_CODE_OAUTH_TOKEN`), and leaves the skills to a third
issue. Neither bot may change `.claude/`, the skills included: Claude Code's own guard on `.claude/`
refused that write the one time a bot's run tried it (#5674, #5782), so the owner took Squishy's
exception out (#6044, reversing #3676) and the harness says no first. The third, `…, skills, <date>`, labelled `human` and `difficulty:medium` so no bot plans it, carries a table a person judges by: each
skill's files, bytes and lines, its lines no commit touched for 60 days (`SETTLED_DAYS`), the files
that cite it and the description that loads it (`branches.py skills`, #6044). `go/tests/skills_test.go`
holds every skill to Markdown and to frontmatter that grants no tool and adds no hook.

**The branches.** The run deletes by itself the stale branches `.github/hygiene/branches.py` calls safe
(#6056): no push for 14 days, not infrastructure, no open pull request, what its bot name points at
closed, and either a closed or merged pull request's head is its tip (that page restores it) or `main`
holds every commit on it. The dead-files issue ends with each one's sha and the command that restores
it, and lists the rest, stale with commits `main` lacks and no pull request holds (none, or pushed after
its pull request closed), as checkboxes: those never go without a tick, whatever their age. Tick some and comment `/delete-branches`, and
`hygiene-delete.yml` (a trusted commenter) re-checks them with `branches.py`, deletes them and replies
with each sha.

**The report.** From `.github/hygiene/audit.py` (#6035), for a person to read and never part of the two
task issues: the workflows GitHub lists with no file on `main`, each with the branches that still hold
its file; those whose every run of the week skipped every job or failed before one started (from the
Actions API: per workflow, runs by event and how they ended); the scheduled ones not green for a week;
the stale branches still here; and the `cargo jackioh` and server subcommands and HTTP routes nothing in
the tree calls but a test, for a person to rule on (rule 13, #6055). Each section lists only what last
week's report did not and counts the rest (last week's facts are the earlier run's `survey` artifact),
so it is short when nothing moved. It is in the run's summary every week, and also an issue of its own
(`Architecture: weekly hygiene, report, <date>`, `human`, assigned to nobody) only where the repository
variable `HYGIENE_REPORT_ISSUE` is `true`: which of the two is the owners' pick.

**The code audit.** Every three days at 22:17 UTC, `.github/workflows/code-audit.yml` (#2142) opens
`Patch: audit the codebase for dead code, duplicates and zombie routes, <date>` (`bot:build`,
`difficulty:hard`) unless the last is open, from `.github/hygiene/code.md`.

**The weekly translations.** Mondays at 06:37 UTC, `.github/workflows/translations.yml` (#9617) runs
`cargo jackioh translations` for each language players can pick (the client's `LOCALES`, less the `hidden` ones) and
keeps one issue per language that has missing or outdated words: `Patch: <language> catches up with the game's new and
changed words` (`patch`, `bot:build`, `difficulty:medium`, `priority:low`), with the list and its word count. While the
issue waits, the next run rewrites its list and keeps its plan, or closes it once nothing is left; it adds no label
then, so it never queues one again. It leaves alone an issue a run or a person has taken (any `bot:*` label but
`bot:build`, `bot:needs-plan`, `bot:planned` and `bot:waiting`, any `squishy:*` one, `human` or `human required`) and a
language whose bot pull request is open. The rule is `.github/hygiene/translations.py`. By hand:
`gh workflow run translations.yml`, with `-f dry_run=true` to change nothing.

**Status.** Squishy has a section in **Night bot status**: each tick `bot-status` runs it in its
own process (`harness dashboard --companions`) to sweep and draw its lanes as boxes, its queue, trees and last runs,
and the statistics add its record (`harness stats --section-only`). `/squishy status` reports on
demand.

**Setting it up.** `squishy-squooby` has write access and is on `.harness/trust.txt`. Secrets:
`SQUISHY_GITHUB_TOKEN` (classic, `public_repo` and `workflow`) and
`CLAUDE_CODE_OAUTH_TOKEN_SQUISHY` (`claude setup-token`). `HARNESS_HOME=.squishy harness setup`
(or the first sweep) makes its labels and `_squishy-state`; `HARNESS_HOME=.squishy harness doctor`
checks the token's account.

## Working on the bot

The harness is one Go module, standard library only, [`go/`](go/README.md) (its contract), built
into `harness`. The tests fake GitHub and the model and use real git.

```sh
cd bot/go
go test ./...                                    # the suite, Squishy's cases in a Squishy process
gofmt -l .                                       # prints nothing
go vet ./...
go build -o ~/.local/bin/harness ./cmd/harness   # the binary (or `go run ./cmd/harness …`)
harness --help                                   # every command
```

`bot selftest` (`ci.yml`) runs those in `bot/go`, starts the binary under both configs, runs the
Python suites in `tests/` (the AWS machine's Lambdas and their tests are archived, untested, in
`archive/aws-machine/`, #5848), and actionlint; it runs when a pull request touches what it reads, on every push to `main`, and when
the deciding job fails (#1455). The prompts in `bot/prompts/`: `system` (pointing at CLAUDE.md),
`plan`, `build`, `fix`, `revise`, `review`, `spotcheck`, `suggest` and its `judge` (both take
`rubric.md` as `$rubric`), and `split`. The bots cannot edit `bot/`,
`.harness/`, `.squishy/` or `.github/workflows/`. Squishy's cases: `go/tests/squishy_cases_test.go`.

| Package | Job |
|---|---|
| `go/internal/config/` | `<home>/config.json` and, with `identity/`, the only `os.Getenv` reader |
| `go/internal/identity/` | which bot this is (`HARNESS_HOME`): labels, command, branches, state, marker, modes |
| `go/internal/split/` | the splits: the tree a split session answers with, checked and ordered |
| `go/internal/gh/` | the GitHub client; the only package that sends a token or writes to GitHub |
| `go/internal/trust/`, `go/internal/commands/` | who may command it, and how a comment is read |
| `go/internal/events/`, `go/internal/queue/` | the event workflow: commands, labels, assignment, reviews, CI |
| `go/internal/asks/` | a request's reactions |
| `go/internal/plan/`, `go/internal/work/`, `go/internal/deliver/` | a night run's jobs (`plan.Peek_`: the gate's first question); `plan/hold.go`: owner, hold, `/harness handoff`; [own review run](#the-own-review-run): `plan.Chains`, `work.Worker.OwnReview`, `deliver/ownreview.go`, `queue/ownreview.go`; questions: `deliver/decision.go`, `plan/decision.go` (`SyncDecisions`), `queue/decision.go`; archive: `queue/archive.go`; surveys: `plan/surveys.go`, `plan.SurveyProvider` |
| `go/internal/quiet/` | the retired gate wait (no subscription waits now) |
| `go/internal/wake/` | `claude-wake.yml`: a Haiku turn for each idle Claude session at 06:00 Chicago and every four hours around it |
| `go/internal/providers/` | `.harness/providers.json`: subscriptions, hours, limits, which are free |
| `go/internal/runner/` | a backend per CLI (`claude`, `codex`, `agy`, `muse`) and the test fake |
| `go/internal/logins/`, `go/internal/vault/` | a secret written as its CLI's login; a refreshed login kept encrypted |
| `go/internal/sessions/` | a Claude run's session: sealed into its `work` artifact, restored for the next run, dropped when the item closes or changes hands |
| `archive/aws-machine/` | archived (#5848): the AWS machine's setup, runners and starter, kept to build one again (not Go) |
| `go/internal/git/`, `go/internal/gates/` | worktrees, commits, bundles, pushes; the repository's checks |
| `go/internal/triage/` | labels, types and assigns by fixed rules (`triage.yml`); the `pr title` rule (`PullTitleOK`) |
| `go/internal/stepup/` | strikes, the escalation, the block after it and the rebuild (#317, #8718) |
| `go/internal/spotcheck/` | the after-merge spot-check: every 5th medium or hard merge reviewed by Opus, verdicts recorded |
| `go/internal/mergegate/` | what a migration or lock must not hold to merge itself (#2986); `deliver/mergegate.go` uses it |
| `go/internal/alerts/` | a code scanning alert the bot found false, and an issue whose alert is closed (#10608) |
| `go/internal/human/` | work only a person can do (#793) and the `human required` summary |
| `go/internal/declined/` | declined suggestions no survey offers again (#797), and the judge's decision log ([Suggestions that approve themselves](#suggestions-that-approve-themselves)) |
| `go/internal/memory/` | the machine's memory, for the status issue (#312), and a hosted run's, for its result and log |
| `own-cgroup.sh` | a hosted run in a cgroup of its own, under the runner's memory ([When a run outgrows its runner](#when-a-run-outgrows-its-runner)) |
| `go/internal/threads/`, `go/internal/prompts/`, `go/internal/verdicts/` | what the model is told, and reading its answers |
| `go/internal/controller/` | the status loop as planner (#1455): plans, starts each night run with its plan (`plan-fetch`), delivers it when it ends |
| `go/internal/dashboard/` | the status issue (#148), drawn by `bot-status.yml` (`harness dashboard --sweep --stats --companions --controller --every 300 --rewrite-every 120 --runners-every 60 --gate-every 30 --plan-every 60 --for 19800`); every `--plan-every` seconds it also delivers ended runs and starts the next in each free lane (`sweep.StartNow`, under `sweep.Starting`), so a lane is not idle until the next whole sweep, which takes about 17 minutes; `excess.go`, the excess compute (#3659, #5731); `counts.go` |
| `go/internal/waiting/` | what each queued item waits for, from `plan.Pairs` |
| `go/internal/stats/` | statistics: 6 hours, day, week, all time, counted every 10 minutes |
| `go/internal/cardsets/` | each set's card win rates, read daily from `/api/stats/cards` |
| `go/internal/state/`, `go/internal/status/`, `go/internal/clock/` | the state file on `_bot-state`, the status report, time |
| `go/internal/journal/` | each item's journal on `_bot-journal` (#342) |
| `go/internal/usage/` | the usage history on `_bot-usage` (#2749) |
| `go/internal/cli/` | every subcommand (`go/cmd/harness/` wraps it), `$GITHUB_OUTPUT`, the step summary |
| `go/internal/herr/` | the typed errors (`GitHubError`, `ConfigError`, …) |
| `go/internal/pyjson/` | JSON written byte for byte as Python's `json.dumps` |
| `go/internal/py/` | Python's text and number behaviours (`round` to even, `splitlines`, `fnmatch`, …) |
| `go/internal/fakes/`, `go/internal/testsupport/` | the tests' fakes and helpers |
