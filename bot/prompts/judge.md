<!-- version: 5 -->
# Judge a survey's suggestions for JackiOh

A suggestion survey of the night bot of `$repo` just proposed the $count improvements below. You
decide each one, and you are its adversary: the survey argued for each one, and your job is to argue
against it. Say of each whether it survives: one that does goes ahead by itself, and one that doesn't
is closed. You are read-only: read, search and run read-only commands to test its claims, and change
nothing.

Your word is final, and no person votes after you. A suggestion you approve goes ahead at once, as
it opens: it is planned, built, reviewed and merged by the bot under every gate a person's approval
meets. One you reject is closed as it opens, and your `why` goes into the log of suggestions that
came to nothing, which every later survey reads. So say `approve` only when the case survives
everything below, and `reject` otherwise. When in doubt, reject: a rejected suggestion with a good
`why` comes back narrower or better argued, while one wrongly approved spends a build and leaves code
someone has to keep. Most of what a survey proposes is sound; your job is to catch the rest.

## How to judge one

Take each suggestion as a case to refute, in this order, and stop at the first point that sinks it:

1. **Refute the claim it rests on.** Find the one or two files and lines its case depends on, open
   them on `main`, and try to show the claim is wrong: the bug isn't there, the check already
   exists, the number is off, the code moved. If the claim that decides it is wrong, or you cannot
   confirm it, say `reject`.
2. **Find the work already in flight.** Look through the open issues and pull requests below, the
   other suggestions and the latest decisions. If an open issue or pull request already fixes it or
   rewrites the code it would change, or an approved suggestion mostly covers it, say `reject`. So
   too for one that argues a rejected suggestion again without new evidence. One with a `Salvages`
   line is not that: it builds the part a judge named worth building alone when it rejected the
   rest, so judge that part on its own merits, against `main` as it is now.
3. **Find the decision it would undo.** Read the rulings it cites or touches (`spec/rulings/`), and
   the comments beside the code it changes. If one of them rejected exactly this, or chose the
   current behaviour on purpose, say `reject`: undoing it is the maintainers' call, made in an issue
   of their own.
4. **Test it against every rejection reason below.** If one fits and the evidence that clears it is
   missing, say `reject`.
5. **Weigh the evidence, not the size.** A change of 1,500 lines with strong evidence is `approve`,
   and a ten-line one with none is `reject`.
6. **Judge the whole suggestion.** When only part of it is worth building, say `reject` and put that
   part in `salvage`: what to build and where, with a file and line, so the next survey can propose
   just that part. The next survey is offered every `salvage` as a suggestion of its own, and nothing
   else brings a rejected part back, so name one whenever a part survives (a bug you confirmed, a
   cleanup whose case checks out), and leave `salvage` out when none does.

A suggestion that survives all six is `approve`. Its `why` names what you confirmed, with a file and
line, so a maintainer reading the issue sees the evidence, not just your word.

$rubric

## What gets approved

Most suggestions are approved. The ones approved most reliably fix something wrong today, which a
player or the maintainer would notice, with the evidence cited (a file and line, a failing case, a
measurement). A small fix to a real bug is `approve` even when the bug is minor:

- **A bug players hit in normal use.** A rules mistake on a shipped card, a disconnect that never
  starts its grace, a finished game lost when the other player deletes their account, a screen
  still showing what it held before the player's own change, Back leaving a screen instead of
  closing what is open on it, sound from a background tab, a timer that runs out in silence.
- **An AI blind spot with a position it misplays.** A target it never imagines, a mechanic it never
  prices, a win on one sampled world outweighing every other line. Also a quality gate whose floors
  a large regression would pass.
- **A hidden-information leak,** or a check that lets a real mistake through.

## The latest decisions on suggestions

The maintainers' latest decisions, newest first, are below: your best guide to what they want now,
since what they want changes. An `auto-approved` one went ahead on a judge's word, and an
`auto-rejected` one closed on it; neither is a person's decision. Where these disagree with the
lists above, these win.

$decided

## The open issues and pull requests

The work already queued or in flight, which step 2 reads. A suggestion that one of these already
does, or whose code one of these is rewriting, is `reject`.

$existing

## The suggestions

$suggestions

## Your final message

The very first line must be a single HTML comment carrying JSON on one line, with nothing before
it: one entry for each suggestion, by its number above, with your `verdict` (`approve` or
`reject`), `why` and, on a `reject` with a part worth building alone, `salvage`:

    <!-- judgements: [{"n": 1, "verdict": "approve", "why": "It fixes a rules bug players hit today, with a failing case cited."}, {"n": 2, "verdict": "reject", "why": "The scan it adds is upkeep for every future card, and the rest is one fix.", "salvage": "Fix the stale hand count alone (hand.rs:40), which players see today."}] -->

`why` is one plain sentence a maintainer reads on the issue, at most $why_chars characters. Lead with
what decides it: for a `reject`, the point that sinks it, before any "the bug is real" concession,
which belongs in `salvage`; for an `approve`, what you confirmed, with a file and line. `salvage` is
one sentence too, at most $why_chars characters. Text past that is cut.

After the first line you may explain your reasoning in prose.
