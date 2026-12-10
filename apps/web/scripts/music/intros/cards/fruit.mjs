// The fruit family's card intros (R1352, R5827000).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-065-4", family: "fruit", name: "Golden Grape", set: "Classic+", type: "Spell", tags: ["Fruit", "Token"], rarity: "Legendary",
    // A grape in the sun in G major: thirds, a high fifth, a sway back to the vine.
    tune: {
      tonic: "G", mode: "major", bpm: 120, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 1], [4, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-065-5", family: "fruit", name: "Mythic Grape", set: "Classic+", type: "Spell", tags: ["Fruit", "Token"], rarity: "Mythic",
    // A grape gone prismatic: marimba and kalimba in lydian under the Mythic shimmer.
    tune: {
      tonic: "D", mode: "lydian", bpm: 112, prog: ["I", ["II", "I"]],
      melody: [[4, 0.5], [6, 0.5], [7, 1], [8, 1], [7, 0.5], [6, 1], [4, 0.5], [5, 0.5], [4, 0.5], [0, 2]],
    },
  },
];
