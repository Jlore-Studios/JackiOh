// The chaos family's card intros (R1352, R5827000).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Core ----
  {
    card: "core-095", family: "chaos", name: "Call to Chaos (Core Edition)", set: "Core", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The core summons in C mixolydian: doubled tonics, a lurching arc, a wrong-note landing.
    tune: {
      tonic: "C", mode: "mixolydian", bpm: 140, beatsPerBar: 5, bars: 2, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [0, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 1], [4, 0.5], [1, 1], [0, 1], [4, 0.5], [2, 1], [0, 2]],
    },
  },
  // ---- Classic+ ----
  {
    card: "classicplus-073", family: "chaos", name: "Call to Chaos (Classic Edition)", set: "Classic+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The classic summons in E harmonic: fourths, a low dip, a sixth's wail, a fall home.
    tune: {
      tonic: "E", mode: "harmonic", bpm: 148, beatsPerBar: 5, bars: 2, prog: ["i", ["V", "i"]],
      melody: [[0, 0.5], [4, 0.5], [3, 1], [4, 0.5], [2, 0.5], [0, 1], [6, 0.5], [5, 1.5], [4, 0.5], [1, 0.5], [0, 3]],
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-095", family: "chaos", name: "Call to Chaos (Meditative Edition)", set: "Meditative", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The meditative summons in D mixolydian: a held seventh, a sway up, a long fall home.
    tune: {
      tonic: "D", mode: "mixolydian", bpm: 144, beatsPerBar: 5, bars: 2, prog: [["I", "IV"], ["VII", "I"]],
      melody: [[7, 1], [5, 0.5], [4, 0.5], [5, 1], [7, 0.5], [5, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [2, 0.5], [0, 3]],
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  {
    card: "stinkyscape-150", family: "chaos", name: "Call to Chaos (Stinky Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The stinky summons in G harmonic: a long tonic, thirds circling, a sixth's wail home.
    tune: {
      tonic: "G", mode: "harmonic", bpm: 152, beatsPerBar: 5, bars: 2, prog: [["i", "iv"], ["V", "i"]],
      melody: [[0, 1], [2, 0.5], [3, 0.5], [4, 1], [3, 0.5], [2, 0.5], [0, 1], [6, 1.5], [5, 0.5], [0, 3]],
    },
  },
  {
    card: "stinkyscape-151", family: "chaos", name: "Call to Chaos (Scape Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The scape summons in A mixolydian: doubled fourths, a high fifth, a march home.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 156, beatsPerBar: 5, bars: 2, prog: ["I", ["VII", "I"]],
      melody: [[4, 0.5], [4, 0.5], [5, 1], [7, 1], [5, 0.5], [4, 0.5], [2, 2], [4, 0.5], [2, 0.5], [0, 3]],
    },
  },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  {
    card: "traininggrounds-039", family: "chaos", name: "Call to Chaos (Training-Grounds Edition)", set: "Training Grounds", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The yard's summons in Bb harmonic: a flat second's sting, a sixth's climb, a fall home.
    tune: {
      tonic: "Bb", mode: "harmonic", bpm: 132, beatsPerBar: 5, bars: 2, prog: ["i", ["V", "i"]],
      melody: [[0, 0.5], [1, 0.5], [0, 1], [6, 0.5], [5, 1], [4, 0.5], [3, 0.5], [2, 2], [1, 0.5], [0, 3]],
    },
  },
  // ---- Stinkyscape+ (R3572000) ----
  {
    card: "stinkyscapeplus-142", family: "chaos", name: "Call to Chaos (Mindustrial-Swarm Edition)", set: "Stinkyscape+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The swarm summons in E mixolydian: a long tonic, fourths, a fifth held, a landing.
    tune: {
      tonic: "E", mode: "mixolydian", bpm: 160, beatsPerBar: 5, bars: 2, prog: [["I", "v"], ["IV", "I"]],
      melody: [[0, 1], [4, 0.5], [2, 0.5], [4, 1], [5, 0.5], [7, 0.5], [5, 1], [4, 2], [2, 0.5], [0, 2.5]],
    },
  },
  // ---- #8341: Stinkyscape++ Balance Changes VI made it Legendary ----
  // No tag names a family: a Starship Piece whose one hook, when launched, casts a random Call to Chaos.
  {
    card: "stinkyscapeplus-154", family: "chaos", name: "Chaos Accelerator", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary",
    // The accelerator spins up in A harmonic: a climb, a seventh's spark, a fall home.
    tune: {
      tonic: "A", mode: "harmonic", bpm: 156, beatsPerBar: 5, bars: 2, prog: [["i", "iv"], ["V", "i"]],
      melody: [[0, 0.5], [2, 0.5], [4, 1], [7, 1], [6, 0.5], [4, 0.5], [5, 1], [4, 0.5], [2, 0.5], [1, 1], [0, 3]],
    },
  },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  {
    card: "felinorsvshumans-100", family: "chaos", name: "Call to Chaos (Felinors vs. Humans Edition)", set: "Felinors vs Humans", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The war's summons in F harmonic: a fourth held, a low dip, a sixth's cry, a fall home.
    tune: {
      tonic: "F", mode: "harmonic", bpm: 136, beatsPerBar: 5, bars: 2, prog: [["i", "VI"], ["V", "i"]],
      melody: [[4, 1], [3, 0.5], [2, 0.5], [0, 1], [2, 0.5], [4, 0.5], [6, 2], [5, 0.5], [4, 0.5], [0, 3]],
    },
  },
  // ---- #8016 ----
  {
    card: "vainglorious-192", family: "chaos", name: "Call to Chaos (Vain Edition)", set: "Vainglorious", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Vain summons in G harmonic: fourths, a seventh's cry, a fall home.
    tune: {
      tonic: "G", mode: "harmonic", bpm: 140, beatsPerBar: 5, bars: 2, prog: [["i", "VI"], ["V", "i"]],
      melody: [[0, 1.5], [4, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [7, 1], [5, 1], [4, 1], [2, 1], [0, 1.5]],
    },
  },
  {
    card: "vainglorious-193", family: "chaos", name: "Call to Chaos (Glorious Edition)", set: "Vainglorious", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Glorious summons in A mixolydian: a long fourth, a fifth held, a landing.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 152, beatsPerBar: 5, bars: 2, prog: [["I", "v"], ["IV", "I"]],
      melody: [[4, 1.5], [2, 0.5], [4, 0.5], [5, 1], [7, 0.5], [5, 0.5], [4, 1], [2, 1], [4, 1], [2, 1], [0, 1.5]],
    },
  },
];
