<!-- version: 6 -->
# Address the review of #$number

You are a fresh builder for issue #$number of `$repo`, on branch `$branch` (base `$base`). An
earlier builder's work is committed on this branch. An independent adversarial reviewer and the
repository's checks then judged it, and the change did not pass. This is pass $cycle of at most
$max_cycles.

## The task

$thread

## What the branch holds

$branch_state

Read the whole change before editing: `git diff $base...HEAD`.

## Why it did not pass

$findings

$gate_failures

## How to work

1. Check each finding against the code and SPEC before you change anything. The reviewer is a
   model too and can be wrong. A finding that does not hold is answered in your report with the
   evidence, not in code.
2. For each finding that holds, make the change that answers it. Fix every red check this change
   caused, honestly: never skip, ignore or disable a test, or weaken a check, to get green
   (CLAUDE.md rule 12). Keep the task's scope: do not refactor what no finding names.
3. Run what proves your fixes before you stop.

$gate_list

## Your final message

The very first line must be a single HTML comment carrying JSON, with nothing before it:

    <!-- bot: {"status": "done", "title": "Pull request title, as docs/issues-and-patches.md (Titles) sets it"} -->

or `{"status": "blocked", "human_required": true, "question": "What a person must do, and where"}`
when nobody but a person can do it (a change under `.github/`, `.harness/`, `.squishy/` or `bot/`, a
secret or a token, a dashboard setting such as Supabase's or Cloudflare's, an account, money), with
exactly what a person must do in `question`: the harness hands the thread to the people (`human
required`, the bot's labels off, its work archived) and names them. A hard choice is never that: decide
it yourself (**Decide for yourself**, in your instructions) and record it in your report.

The title becomes the squash commit's subject, and a check holds it to the convention: usually
the issue's own title (`Patch: …`, or an older `Patch v0.3.X: …`, `CI: …` or `Architecture: …`
it was opened with). Never put a version in it: `patches ship` names a card change's version when it
ships and retitles the issue and the pull request. A title that breaks the convention is replaced by the issue's.

After the first line, write the full pull request description in Markdown for the whole change on this
branch (not only this pass): what changed and why, how it was tested, the decisions made, and for
each finding above whether it held and what you did.
