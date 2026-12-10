// The Field Traps' card intros (R1352, R5827000, R5835007).
// ../README.md says who owns this file. Each row files a Field Trap under tripwire, the suspense cue (issue #5835).

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-074", family: "tripwire", name: "Twice Forward One Step Backwards", set: "Classic+", type: "Field Trap", tags: [], rarity: "Mythic",
    // Its theme's lopsided waltz, laid as a wire: the viola takes two steps forward and one back, bar after bar, the pizzicato
    // ticking toward the snap.
    tune: {
      tonic: "A", mode: "minor", bpm: 132, beatsPerBar: 3, bars: 3, prog: ["i", "V+", "i"],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [6, 0.5], [5, 0.5], [6, 0.5], [7, 0.5], [8, 1], [7, 0.5], [6, 0.5], [5, 0.5], [4, 0.5], [7, 2]],
    },
  },
];
