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
  {
    card: "classicplus-012-1", family: "pancake", name: "Devour", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A hungry bite in C minor: thirds, a long fourth, a gulp down to the tonic.
    tune: {
      mode: "minor", tonic: "C", bpm: 112, prog: ["i", ["V+", "i"]],
      melody: [[0, 0.5], [3, 0.5], [2, 0.5], [3, 0.5], [4, 1], [3, 1], [2, 0.5], [1, 0.5], [2, 0.5], [0, 2.5]],
    },
  },
  {
    card: "classicplus-012-2", family: "pancake", name: "Death Boil", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A rolling boil in D harmonic: up to the sixth, a fall, a held second, a bubble home.
    tune: {
      mode: "harmonic", tonic: "D", bpm: 116, prog: ["i", ["V", "i"]],
      melody: [[0, 1], [6, 0.5], [5, 0.5], [4, 1], [3, 0.5], [2, 0.5], [4, 1], [3, 0.5], [2, 1], [0, 1.5]],
    },
  },
  {
    card: "classicplus-012-3", family: "pancake", name: "Fluffy Grip", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A fluffy stack in F major: doubled fourths, a held second, a pat onto the tonic.
    tune: {
      tonic: "F", mode: "major", bpm: 120, prog: [["I", "IV"], ["V", "I"]],
      melody: [[4, 0.5], [4, 0.5], [5, 0.5], [4, 0.5], [2, 1], [4, 1], [5, 0.5], [4, 0.5], [2, 0.5], [0, 2.5]],
    },
  },
  {
    card: "classicplus-012-4", family: "pancake", name: "Powder Spray", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // Sugar in the air in G lydian: the raised fourth rung twice, a long fall home.
    tune: {
      tonic: "G", mode: "lydian", bpm: 124, prog: ["I", ["II", "I"]],
      melody: [[0, 0.5], [4, 0.5], [6, 1], [4, 0.5], [5, 0.5], [4, 0.5], [2, 1.5], [4, 0.5], [2, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-012-5", family: "pancake", name: "Anti-Waffle Shell", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A crisp shell in A mixolydian: sevenths, a held fourth, a crunch onto the tonic.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 128, prog: ["I", ["VII", "I"]],
      melody: [[7, 0.5], [4, 0.5], [5, 1], [4, 1], [2, 0.5], [4, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [0, 2.5]],
    },
  },
  {
    card: "classicplus-012-6", family: "pancake", name: "Frozen Wastes", set: "Classic+", type: "Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A cold short stack in Eb minor: a long tonic, a fifth's arc, a shiver home.
    tune: {
      mode: "minor", tonic: "Eb", bpm: 104, prog: ["i", ["V+", "i"]], palette: { color: GM.celesta },
      melody: [[0, 1], [2, 0.5], [3, 0.5], [5, 0.5], [3, 0.5], [2, 1], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2.5]],
    },
  },
  {
    card: "classicplus-012-7", family: "pancake", name: "Legion of the Hungry", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // The hungry march in Bb lydian: up to the high tonic, a long sixth, a landing in line.
    tune: {
      palette: { style: "march" }, tonic: "Bb", mode: "lydian", bpm: 132, prog: [["I", "V"], ["II", "I"]],
      melody: [[4, 0.5], [6, 0.5], [7, 1], [8, 0.5], [7, 0.5], [6, 1.5], [4, 0.5], [2, 0.5], [4, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-012-8", family: "pancake", name: "Frostspatula", set: "Classic+", type: "Field Spell", tags: ["Pancake", "Token"], rarity: "Legendary",
    // A frosted flip in C lydian: the raised fourth, a long fall, a scrape home.
    tune: {
      palette: { color: GM.celesta }, tonic: "C", mode: "lydian", bpm: 136, prog: ["I", ["II", "I"]],
      melody: [[0, 0.5], [2, 0.5], [4, 0.5], [6, 1], [4, 0.5], [5, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-013", family: "pancake", name: "Mommy Barker", set: "Classic+", type: "Unit", tags: ["Human", "Pancake"], rarity: "Legendary",
    // Mommy's call in F major: doubled tonics, a fifth held, a long second home.
    tune: {
      tonic: "F", mode: "major", bpm: 140, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [0, 0.5], [4, 1], [2, 0.5], [4, 0.5], [5, 1], [4, 0.5], [2, 1.5], [1, 0.5], [0, 1.5]],
    },
  },
];
