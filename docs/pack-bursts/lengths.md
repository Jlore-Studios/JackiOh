# Issue #10190: each set's burst, as captured

The stills show every pack that opens mid-tear, about 60% through `PACK_TEAR_MS`: the
swollen, twisting pack, its set-colored shock ring and its set's burst throws. The two
recordings play three packs' whole openings back to back — Stinkyscape, Classic and
Meditative — on a desktop viewport (`pack-bursts-desktop.mp4`, 1280x720) and a phone one
(`pack-bursts-phone.mp4`, 390x844), each in real time.

## The before and after length

No timing constant moved (`PACK_ALTAR_REST_MS`, `PACK_TEAR_MS` and `PACK_DEAL_MS` are what
they were), so the lengths are the same before and after:

- Placed to landed: 1000 + 900 + 690 = 2590ms, plus whatever the server takes to answer.
- Tear committed to landed: 900 + 690 = 1590ms; the `R10190000 opening to landed keeps its
  bound` test holds it under 1700ms.
- Skip to haul, Reveal all and reduced motion play nothing new and take nothing longer.

## How they were taken

Headless Chromium against the client, with nothing of Hearthstone's in the frames but the
game's own packs and particles. The stills came from a temporary Cypress component spec that
taps a refused pack of each id and screenshots mid-tear; the recordings came from a temporary
`/burst-capture` route that opens the three packs with a fast scripted answer, captured over
CDP at each run's measured frame rate so they play in real time. Both scaffolds were deleted
after the capture; the behavior stays pinned by `PackOpening.test.tsx`, `PackObject.test.tsx`
and `RunScreen.test.tsx`.
