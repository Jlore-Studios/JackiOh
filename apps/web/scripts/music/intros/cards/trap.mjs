// The Traps' card intros (R1352, R5827000, R5835006).
// ../README.md says who owns this file. Each row files a Trap under snare, the horror sting (issue #5835).

/** Each mode's cadence over two bars: the tonic, then the dominant (or its mode's own) home. */
const PROG = {
  phrygian: ["i", ["II", "i"]],
  harmonic: ["i", ["V", "i"]],
};

/** The snare family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const STAB = {
  hours: [[0, 1.5], [1, 0.5], [0, 1], [-1, 1]],
  plan: [[0, 1], [2, 1], [4, 1], [6, 1]],
};
const STAB_AFTER = {
  hours: [[1, 1], [0, 1], [-1, 0.5], [1, 0.5], [0, 1]],
  plan: [[4, 1], [2, 1], [1, 1], [0, 1]],
};

export const CARDS = [
  {
    card: "core-085", family: "snare", name: "Unlicensed Experimentation", set: "Core", type: "Trap", tags: [], rarity: "Legendary",
    // A lab after hours: a reed screams out of silence, tremolo strings whispering under it.
    tune: { tonic: "Gb", mode: "phrygian", bpm: 104, prog: PROG.phrygian, melody: [...STAB.hours, ...STAB_AFTER.hours] },
  },
  {
    card: "core-096", family: "snare", name: "My Pawn", set: "Core", type: "Trap", tags: [], rarity: "Mythic",
    // The long plan: each step a third higher than the last, until the trap shuts.
    tune: { tonic: "E", mode: "harmonic", bpm: 108, prog: PROG.harmonic, melody: [...STAB.plan, ...STAB_AFTER.plan] },
  },
  {
    card: "classic-009", family: "snare", name: "Income Tax", set: "Classic", type: "Trap", tags: [], rarity: "Legendary",
    // The tax collector counting coins: a reed counting the take in repeated notes, the bass under it patient.
    tune: { tonic: "G", mode: "harmonic", bpm: 116, prog: PROG.harmonic, melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [5, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]] },
  },
];
