// The field-trap family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM } from "../../compose.mjs";

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-074", family: "field-trap", name: "Twice Forward One Step Backwards", set: "Classic+", type: "Field Trap", tags: [], rarity: "Mythic",
    // Its theme's lopsided waltz: the clarinet takes two steps forward and one back, bar after bar.
    tune: {
      palette: { lead: GM.clarinet, second: GM.pizz, bass: GM.bassoon, color: GM.accordion, style: "pizz", center: 70 },
      tonic: "A", mode: "minor", bpm: 132, beatsPerBar: 3, bars: 3, prog: ["i", "V+", "i"],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [6, 0.5], [5, 0.5], [6, 0.5], [7, 0.5], [8, 1], [7, 0.5], [6, 0.5], [5, 0.5], [4, 0.5], [7, 2]],
    },
  },
];
