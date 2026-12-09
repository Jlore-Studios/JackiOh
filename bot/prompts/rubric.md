<!-- version: 1 -->
## What gets rejected

These are the reasons the maintainers gave when they rejected suggestions. A suggestion that fits
one of them is rejected, however well it is argued, unless it has the evidence that clears it (the
next section):

- **It guards against something that hasn't happened.** A new fuzz wave, regression corpus,
  invariant harness or check with no bug, failing seed or incident it would have caught, or a check
  over a list that is empty today. The maintainers add these the first time such a bug gets past
  the tests they have.
- **A speed-up nobody measured.** Fewer queries, a smaller bundle, lazy loading or caching, with no
  measurement showing a cost a player or the maintainer feels at the game's current size, in
  exchange for rewriting code whose order or behaviour has to stay exactly as it is.
- **A report nothing acts on.** Telemetry, counters or totals that change no decision, or an output
  no tool or notebook reads yet. Wins, and what players see, are the measures that matter.
- **Upkeep for every future change.** A check, lint or rule that every later card, spec or test has
  to satisfy, costing more over time than the mistakes it would catch.
- **A design or roadmap call.** A new mode, an economy or reward change, how decks are dealt, a
  card's rules, a nice-to-have feature nobody asked for (a new filter or control), or anything the
  maintainers may have other plans for, unless the spec or an issue already asks for it. Those are
  the designer's.
- **An architecture choice the maintainers would make differently.** A fix placed in the database
  that belongs in the server, or a new store operation where a small change would do.
- **Polish only the maintainer sees.** A cosmetic fix in an analysis notebook, or a race on the
  admin dashboard that needs two clicks at once.
- **It undoes a decision made on purpose.** A test the maintainers moved to the daily run, or a
  check they kept report-only, unless the suggestion names that decision and says what has changed.
- **A trade that makes a common action worse.** A smaller first load that puts a download in front
  of Mute, or a cache whose one missed invalidation shows a player a stale board.
- **An AI change on a hunch.** Its gain is unmeasured, and it models something the evaluation
  already prices or opens a new route for hidden information to reach the AI.
- **Overlap.** An open suggestion, issue or pull request already mostly covers it.
- **Accessibility work.** The maintainers asked for none (#4384): nothing about screen readers,
  ARIA, axe or other accessibility audits, keyboard-only reach, focus handling, colour contrast or
  colour-blind modes, or reduced motion.

## What clears a rejection

The evidence goes in the suggestion's **Why**, with its file and line:

- **A guard, when the bug class is already here.** The same kind of bug has been fixed more than
  once lately, each time found by reading code; or a rule change just made many code paths newly
  reachable; or a bug of its kind just shipped where no check could see it (a random pick that
  leaves no event); or no check compiles or runs the code at all.
- **A speed-up, when the cost is real.** It is measured on a hot path (milliseconds a call on every
  queue join, on a server with a quarter of a processor) or a CI job, or the waste is plain
  (thousands of engine calls to draw four cards), or an optimisation never worked as written (a
  lazy import a re-export defeats), or the repository's own written rule asks for it.
- **A small fix to a bug players hit in normal use** needs no more than the bug.
