// The jlockeed family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { THEME_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Classic ----
  { card: "classic-004", family: "jlockeed", name: "Palantir", set: "Classic", type: "Field Spell", tags: ["Jlockeed"], rarity: "Legendary" },
  // ---- Classic+ ----
  { card: "classicplus-048", family: "jlockeed", name: "Jlockeed's Lobbyist", set: "Classic+", type: "Unit", tags: ["Jlockeed"], rarity: "Legendary" },
  // ---- Meditative ----
  {
    card: "meditative-097", family: "jlockeed", name: "Jlockeed's Evil Blueprints", set: "Meditative", type: "Spell", tags: ["Jlockeed"], rarity: "Mythic",
    // Its theme's drafting table: synth brass on the motif in C minor, a sly answer through the raised seventh.
    tune: {
      tonic: "C", mode: "minor", bpm: 112, prog: ["i", ["V+", "i"]],
      melody: [...THEME_MOTIF, [4, 0.5], [1, 0.5], [3, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  { card: "meditative-097-9", family: "jlockeed", name: "Jlockeed's Headquarters", set: "Meditative", type: "Unit", tags: ["Jlockeed", "Token"], rarity: "Mythic" },
];
