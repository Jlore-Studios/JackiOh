# Issue #10190: each set's burst, as captured

The stills show every pack that opens 850ms into its 900ms tear, 160ms after its burst is
thrown: the pack at its full swell and its set's burst past the edges. The two recordings play
three packs' whole openings back to back (Stinkyscape, Classic and Meditative) on a desktop
viewport (`pack-bursts-desktop.mp4`, 1280x720) and a phone one (`pack-bursts-phone.mp4`,
390x844), at 30 frames a second.

## The before and after length

No timing constant moved (`PACK_ALTAR_REST_MS`, `PACK_TEAR_MS` and `PACK_DEAL_MS` are what
they were), so the lengths are the same before and after:

- Placed to landed: 1000 + 900 + 690 = 2590ms, plus whatever the server takes to answer.
- Tear committed to landed: 900 + 690 = 1590ms; the `R10190000 opening to landed keeps its
  bound` test holds it under 1700ms.
- The burst is thrown 690ms into a tapped tear and 150ms after a swipe's commit at 60%, so its
  longest-lived particle (900ms) is out as the last card lands.
- Skip to haul, Reveal all and reduced motion play nothing new and take nothing longer.

## How they were taken

Headless Chrome against the dev client, with nothing in the frames but the game's own packs and
particles. A temporary page mounted `PackScene` with a scripted answer, and its clock (timers,
frames and CSS animations) was stepped by hand, so each frame shows its exact moment and the
recordings play at the game's speed whatever the capture machine's. They show the look and the
length, not a device's frame rate. The stills tear a refused pack by a tap. The page was deleted
after the capture; the behavior stays pinned by `PackOpening.test.tsx`, `PackObject.test.tsx` and
`RunScreen.test.tsx`.
