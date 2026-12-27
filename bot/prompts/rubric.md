<!-- version: 4 -->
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
- **It gives back speed already won** (the last section below), unless the trade is worth it: the
  suggestion says what it slows and by how much, and what it buys is worth more than that.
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
- **A change to code made fast on purpose** (the last section below) that need not slow it. The
  `why` names the speed to keep, and the plan measures it before and after.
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

## Speed already won

These were measured and paid for. Keep them, and don't suggest a change that quietly undoes one: a
cleanup that drops a cache, a "simpler" build, a test moved back to where it was slow.

- **CI** (#9618, #5997). The text scans (`crates/scans`) link no game crate. The release binaries
  (`.github/ci/release_key.py`) and the WASM module are reused until a source of theirs changes. A pull
  request runs only the jobs that read what it changes (`scripts/ci-scope.sh`), and plays the fuzz
  slice judged against its base, never the daily fuzz. A push to `main` repeats what the merge queue
  skipped once in six hours. What slows it: a new build or job on every pull request, a scan that
  needs a game crate, a scope widened to be safe, a daily test moved back.
- **The gather lane** (#9468), 2.17 times the games on the same compute, every record the same. One
  profiled build serves all seven parts (`scripts/build-gather.sh`). The engine skips hooks no card in
  the game has (`crates/engine/src/texts.rs`) and keeps unit views while a state stands still
  (`views.rs`), and the AI reuses steps it already walked (`crates/ai/src/simulate.rs`). What slows
  it: work added to every step, every copy of a `GameState` or every search node, or a scan of the
  board that doesn't ask first whether a card in the game needs it.
- **The card history** (#9569), 23 times faster to first use in the browser and a sixth of the memory.
  `crates/cards/build.rs` writes a card's entry only for the versions that change it, and
  `crates/cards/src/history.rs` reads each file, and builds each card's past, when first asked. What
  slows it: writing every card at every version, or building the whole past at once.

Any other speed-up a merged pull request measured counts the same.

**When the trade is worth it.** A wrong game result, a leak of hidden information, lost data or a
security hole is worth fixing at any of these costs, by the cheapest fix that works. So is a check that
would have caught a bug that reached `main`, when nothing cheaper catches it and it can't run daily
instead. Tidier code, fewer lines or a guard with no bug behind it never is. When you can't tell whether a
suggestion slows one of these, it goes under "What to weigh" above.
