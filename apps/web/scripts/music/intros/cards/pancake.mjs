// The pancake family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM } from "../../compose.mjs";

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-012", family: "pancake", name: "The Mother Pancake", set: "Classic+", type: "Unit", tags: ["Pancake"], rarity: "Legendary",
    // The whole griddle: bright brass, the motif opened to a fifth and an octave, a glockenspiel on top.
    tune: {
      palette: { second: GM.brass, color: GM.glock },
      tonic: "Bb", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [4, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [8, 0.5], [6, 0.5], [4, 0.5], [6, 0.5], [7, 2]],
    },
  },
  { card: "classicplus-012-1", family: "pancake", name: "Devour", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "minor" } },
  { card: "classicplus-012-2", family: "pancake", name: "Death Boil", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "harmonic" } },
  { card: "classicplus-012-3", family: "pancake", name: "Fluffy Grip", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-4", family: "pancake", name: "Powder Spray", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-5", family: "pancake", name: "Anti-Waffle Shell", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary" },
  { card: "classicplus-012-6", family: "pancake", name: "Frozen Wastes", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { mode: "minor", palette: { color: GM.celesta } } },
  { card: "classicplus-012-7", family: "pancake", name: "Legion of the Hungry", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { palette: { style: "march" } } },
  { card: "classicplus-012-8", family: "pancake", name: "Frostspatula", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary", tune: { palette: { color: GM.celesta } } },
  { card: "classicplus-013", family: "pancake", name: "Mommy Barker", set: "Classic+", type: "Unit", tags: ["Human", "Pancake"], rarity: "Legendary" },
];
