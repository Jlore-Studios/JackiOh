// The felinor family's card intros (R1352, R5827000).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-046", family: "felinor", name: "Felinor Flagbearer", set: "Classic+", type: "Unit", tags: ["Felinor", "Catalyst"], rarity: "Legendary",
    // A flagbearer's prowl in G dorian: stepwise up, a pounce to the fourth, a slink home.
    tune: {
      tonic: "G", mode: "dorian", bpm: 132, prog: ["i", ["IV", "i"]],
      melody: [[0, 0.5], [1, 0.5], [2, 1], [3, 0.5], [2, 0.5], [1, 1], [4, 0.5], [2, 0.5], [0, 1], [4, 0.5], [0, 1.5]],
    },
  },
  {
    card: "classicplus-046-1", family: "felinor", name: "Felinor Flagbearer Prime", set: "Classic+", type: "Unit", tags: ["Felinor", "Prime", "Token"], rarity: "Legendary",
    // The Prime's prowl in A dorian: a pounce down, a climb, a held second, a soft landing.
    tune: {
      tonic: "A", mode: "dorian", bpm: 136, prog: [["i", "VII"], ["IV", "i"]],
      melody: [[4, 0.5], [2, 0.5], [0, 1], [1, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 1], [1, 0.5], [0, 1.5]],
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  {
    card: "stinkyscape-087", family: "felinor", name: "Siva 1", set: "Stinkyscape", type: "Unit", tags: ["Felinor", "Acclaimed"], rarity: "Legendary",
    // Siva's sneak in E major: thirds traded, a high fifth, a long-tailed landing.
    tune: {
      tonic: "E", mode: "major", bpm: 140, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 1.5], [1, 0.5], [1, 0.5], [0, 1.5]],
    },
  },
  // ---- Stinkyscape+ (R3572000) ----
  {
    card: "stinkyscapeplus-004", family: "felinor", name: "Profe Yates", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Felinor", "Catalyst", "Acclaimed"], rarity: "Legendary",
    // The professor's stalk in C dorian: a long second, a fifth's arc, a walk home.
    tune: {
      tonic: "C", mode: "dorian", bpm: 128, prog: ["i", ["IV", "i"]],
      melody: [[2, 1], [1, 0.5], [0, 0.5], [2, 1], [4, 0.5], [5, 0.5], [4, 1], [2, 0.5], [0, 1], [2, 0.5], [0, 1]],
    },
  },
  // Issue #4440 (R4440004): its Prime, printed Legendary; rendered by gen:music on a machine with FluidSynth.
  {
    card: "stinkyscapeplus-004-1", family: "felinor", name: "Profe Yates Prime", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Felinor", "Acclaimed", "Prime", "Token"], rarity: "Legendary",
    // The Prime's stalk in D harmonic: thirds circling, a high fourth, a held fall home.
    tune: {
      tonic: "D", mode: "harmonic", bpm: 132, prog: ["i", ["V", "i"]],
      melody: [[0, 0.5], [2, 0.5], [3, 1], [2, 0.5], [0, 0.5], [4, 1], [3, 0.5], [2, 1.5], [1, 0.5], [0, 1.5]],
    },
  },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  {
    card: "felinorsvshumans-070", family: "felinor", name: "Felinor Commander", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor"], rarity: "Legendary",
    // The commander's orders in F dorian: a fourth held out, steps down, a long tonic.
    tune: {
      tonic: "F", mode: "dorian", bpm: 144, prog: [["i", "III"], ["IV", "i"]],
      melody: [[4, 1], [3, 0.5], [2, 0.5], [1, 1], [2, 0.5], [4, 0.5], [5, 1], [4, 0.5], [2, 0.5], [0, 2]],
    },
  },
  {
    card: "felinorsvshumans-098", family: "felinor", name: "Yarma", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Catalyst"], rarity: "Legendary",
    // Yarma's dart in G major: fourths, a long fifth, a step home.
    tune: {
      tonic: "G", mode: "major", bpm: 136, prog: [["I", "vi"], ["V", "I"]],
      melody: [[0, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [5, 1.5], [4, 1], [2, 0.5], [1, 0.5], [2, 0.5], [0, 2]],
    },
  },
  {
    card: "felinorsvshumans-098-1", family: "felinor", name: "Yarma Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Prime", "Token"], rarity: "Legendary",
    // The Prime's dart in A major: a climb to the octave, a held fourth, a fall home.
    tune: {
      tonic: "A", mode: "major", bpm: 140, prog: ["I", ["V", "I"]],
      melody: [[2, 0.5], [4, 0.5], [5, 1], [7, 0.5], [5, 0.5], [4, 1], [2, 0.5], [1, 0.5], [2, 0.5], [0, 2.5]],
    },
  },
  {
    card: "felinorsvshumans-100-1", family: "felinor", name: "Felinor Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Felinor", "Golem", "Token"], rarity: "Legendary",
    // A golem's lumber in Bb dorian: doubled steps, a held fourth, a heavy landing.
    tune: {
      tonic: "Bb", mode: "dorian", bpm: 124, prog: ["i", ["IV", "i"]],
      melody: [[0, 1], [0, 0.5], [1, 0.5], [2, 1], [4, 1], [2, 0.5], [1, 0.5], [0, 1], [4, 0.5], [2, 0.5], [0, 1]],
    },
  },
];
