<!-- version: 3 -->
## What gets rejected

A survey runs only on compute nothing else would use, so a suggestion approved becomes work for it
and one rejected leaves it idle (#5846). Work isn't free just because the compute is: each test or
check it adds runs, and must be kept passing, on every later change (#6906). These are rejected,
however well a suggestion is argued:

- **Its claim is wrong** on `main`: the bug isn't there, the check already exists, the number is
  off, the code moved.
- **Overlap.** An open suggestion, issue or pull request already does it, or rewrites the code it
  would change.
- **It undoes a decision made on purpose.** A ruling, a test the maintainers moved to the daily run,
  or a check they kept report-only, unless the suggestion names that decision and says what has
  changed.
- **A design or roadmap call.** A new mode, an economy or reward change, how decks are dealt, a
  card's rules, or a new player-facing feature nobody asked for (a new filter or control), unless
  the spec or an issue already asks for it. Those are the designer's.
- **Accessibility work.** The maintainers asked for none (#4384): nothing about screen readers,
  ARIA, axe or other accessibility audits, keyboard-only reach, focus handling, colour contrast or
  colour-blind modes, or reduced motion.
- **A guard against something that hasn't happened**: a new fuzz wave, regression corpus,
  invariant harness, or a test that holds one part of the code to another (a reader to a writer, a
  list to a table, a doc to the code) when no bug it would have caught has happened. It passes only
  as "A guard, when the bug class is already here" below, with that evidence cited.
- **A report nothing acts on yet**: telemetry, counters, totals or notebook output that no check,
  workflow or person reads. It passes once it names the issue or the decision that will read it.
- **One more case of something already built**: the same check, scan, fix or wording carried to one
  more set, screen, list or command, when an earlier pull request did the same for another one.
  Suggest it once, covering every case left, or not at all.

Judges before #6906 approved the last three; an `auto-approved` decision of one of those kinds is no
guide to what the maintainers want.

## What to weigh, and approve anyway

These once rejected a suggestion outright. Now they are for the plan to weigh: each is approved,
with the part to keep small or measure first named in its **Why** (the survey's) or `why` (the
judge's):

- **A speed-up nobody measured**: fewer queries, a smaller bundle, lazy loading or caching. It
  keeps behaviour exactly as it is, and the plan measures before and after.
- **Upkeep for every future change**: a check, lint or rule every later card, spec or test has to
  satisfy. Say how small its cost to each later change is.
- **An architecture choice the maintainers might make differently**: it follows how the code around
  it is built.
- **Polish only the maintainer sees**: a cosmetic fix in an analysis notebook or the admin
  dashboard. It is cheap work for idle lanes.
- **An AI change on a hunch**: the evaluation or a quality gate measures it. One that opens a new
  route for hidden information to reach the AI is always rejected.
- **A trade that makes a common action worse**: only the part that does not, such as a smaller first
  load without a download in front of Mute, or a cache without a missed invalidation that shows a
  player a stale board.

## What is approved most surely

The evidence goes in the suggestion's **Why**, with its file and line:

- **A small fix to a bug players hit in normal use** needs no more than the bug, however minor.
- **A guard, when the bug class is already here.** The same kind of bug has been fixed more than
  once lately, each time found by reading code; or a rule change just made many code paths newly
  reachable; or a bug of its kind just shipped where no check could see it (a random pick that
  leaves no event); or no check compiles or runs the code at all.
- **A speed-up, when the cost is real.** It is measured on a hot path (milliseconds a call on every
  queue join, on a server with a quarter of a processor) or a CI job, or the waste is plain
  (thousands of engine calls to draw four cards), or an optimisation never worked as written (a
  lazy import a re-export defeats), or the repository's own written rule asks for it.
