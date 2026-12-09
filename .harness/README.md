# `.harness/`: the night bot's switches

The bot reads these files from `main` and never changes them: `.harness/` is one of its
forbidden paths, so a change it makes here is reverted before review and refused at delivery.

| File | What it does |
|---|---|
| `config.json` | Every knob but the subscriptions (below) |
| `providers.json` | The subscriptions it may spend (below) |
| `trust.txt` | Who may command the bot, and at which level |
| `HALT` | Absent normally. Commit a file here (any content) to stop every model call at once; delete it to allow them again. `/harness halt` and `/harness start` are the everyday switch; this file is the one nobody but a committer can lift |

See [`bot/README.md`](../bot/README.md) for how the bot works.

## `config.json`

- `repo`, `default_branch`, `bot_login`, `bot_user_id`, `operator`, `timezone`: who and where the
  bot is.
- `identity`: the other bot in the repository, Squishy, whose issues the night bot leaves alone and
  whose section the status loop draws (its switches are in [`.squishy/`](../.squishy/README.md));
  its `modes` give the night bot `fullsend` ([Fullsend](../bot/README.md#fullsend)).
- `max_turns`: each role's turn cap. `call_timeout_minutes`, `job_budget_minutes`,
  `min_minutes_for_a_call`: a call's and a run's time limits. `call_timeout_minutes` is one number
  or one per role beside a `default`: a plan call stops at 45 minutes, every other at 150 ([The
  plan](../bot/README.md#the-plan)).
- `max_review_cycles`: build and review rounds per item, by difficulty. `max_failures`: failures
  before an item steps up ([Rating, strikes and the step
  up](../bot/README.md#rating-strikes-and-the-step-up)).
- `controller`: the status loop plans and starts the night runs.
- `auto_merge`, `merge_method`: whether an approved pull request merges itself, and how.
- `ci_workflow`, `required_checks`: the CI workflow and the checks a pull request needs.
- `ci_reruns`: how many times CI may run again on one head with no commit when a CI fix's failing
  check passes locally (1); past it a local pass is no answer ([Stopping red CI
  early](../bot/README.md#stopping-red-ci-early)).
- `suggestions`: the survey of improvements: on or off, the cap on open suggestions, which
  subscriptions survey, each class's priority, and `auto_approve` (whether the judge's approval
  queues a suggestion: `wait_hours`, `per_day`, `votes`, `window`; [Suggestions that approve
  themselves](../bot/README.md#suggestions-that-approve-themselves)).
- `quiet`: the quiet check.
- `forbidden_paths`: what no bot may change; the harness puts such a change back.
- `review_paths`, `migration_paths`, `lock_files`: which changes wait for a person
  ([Safety](../bot/README.md#safety)). A path in `review_paths` always does; a migration merges
  itself unless it loses data, changes who may read or write what, or edits or deletes one `main`
  has; a lock merges itself unless it gains a package `main`'s lock lacks or a changed `Cargo.toml`
  names one its lock does not hold.
- `decision_wait_hours` (24; 0 never goes ahead), `decision_assignees`: how long a question with a
  suggestion waits for a trusted answer, and whom `needs decision` assigns ([A question and its
  answer](../bot/README.md#a-question-and-its-answer)).
- `upload_transcripts`: whether a run uploads its model transcripts.
- `resume_sessions`: a Claude run resumes its own kept session ([Handing work
  over](../bot/README.md#handing-work-over)).
- `hold_minutes` (120; 0 holds nothing), `hold_exempt`: how long an item waits for the
  subscription that owns it while only its 5-hour session keeps it, and the subscriptions nobody
  waits for; also the most an approved draft waits its turn behind an overlapping pull request
  (`bot:waiting-turn`), and the most a planned item waits unbuilt behind work that edits the same
  files (#6085, [The own review run](../bot/README.md#the-own-review-run))
  ([Ownership and the hold](../bot/README.md#ownership-and-the-hold)).
- `spot_check_every` (5; 0 checks none): every how many merged bot pull requests one gets an
  after-merge spot-check ([The after-merge spot-check](../bot/README.md#the-after-merge-spot-check)).
- `fullsend_adopt`, `fullsend_send_backs` (1): whether an issue queued for a plain build that has
  open sub-issues is adopted as a fullsend tree, and how many times its reconcile may send one part
  back to the subscription that built it ([Fullsend](../bot/README.md#fullsend)).
- `own_review_run`, `own_review_reserve_minutes` (30): a run that changes code hands its lane to
  its own review run on the same subscription, and how long that lane stays reserved for it; with
  it on, a plan, its build and its own review run share one lane ([The own review
  run](../bot/README.md#the-own-review-run)).
- `usage_history`: the status loop records every subscription's usage over time on `_bot-usage`
  ([The usage history](../bot/README.md#the-usage-history)).
- `install`, `gates`: the install command and the checks a run runs (`"machine": false` leaves one
  to CI when the run is on the bot's machine).
- `resolvers`: conflicted files of a merge of `main` the harness resolves before any model sees
  them: `take` `main`'s version, `union` both sides' lines, or `run` a command that rewrites the
  file; after Mergiraf, the merge driver `.gitattributes` names for Rust, Markdown, TypeScript,
  JavaScript, JSON and YAML (Rust and Markdown since #6050; a Rust file it merged is then formatted
  by `rustfmt`).

A retired key (`max_self_check_rounds`) fails setup with a message saying so.

## `providers.json`

Each subscription (Claude accounts, Codex, agy, Muse) under `providers`:

- `enabled`: `false` turns it off. A Claude account without its `secret` set sits out too.
- `cli`, `family`, `model`, `effort`, `tier` (`medium` or `strong`), `extra_models` (Sonnet,
  medium, on every Claude account, which switches between it and Opus).
- `fix_effort`, `build_effort`: the effort of fix passes and of the builder's own calls.
- `secret` or `login` (`machine`), `runs_on`: how it logs in and the runner its model job runs on.
- `schedule`, `limits`, `off_hours`, `start_headroom`, `quiet_check`: its hours and usage caps.
- `last_hour`: it spends its session's last hour past its 5-hour cap while nobody else spent it.
- `late_week`: a raised cap from Sunday 17:00 until its week resets.
- `hard_cap`: no cap on either window goes past it, and a run stops a point under it.
- `build_last`: it builds only after every other subscription that may.
- `off_from`, `off_reason`: from that day it takes no new work, and the planner asks a person.
- `usage_since`: no cap holds before it.
- `note`: free text.

At the top level: `max_parallel` (on GitHub's runners) and `machine_parallel` (on the machine),
`plan_lanes` (the planning lane), `lanes_by_cap` (a Claude account's lanes, from the 5-hour cap in
force when a run starts), `start_headroom`, `run_costs` (what each kind of Claude run spends of a
5-hour window, so a run starts only where its window can hold it), `balance`, `priority` (the usage
order) and `tiers` (each tier's model order). A retired key (`self_check`) or tier (`weak`) fails
setup with a message saying so. See [Subscriptions](../bot/README.md#subscriptions) and [the
machine](../bot/archive/aws-machine/README.md).
