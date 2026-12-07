// The trap family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM } from "../../compose.mjs";
import { wobble, THEME_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-085", family: "trap", name: "Unlicensed Experimentation", set: "Core", type: "Trap", tags: [], rarity: "Legendary",
    // A lab after hours: a theremin's wobble over tremolo strings, in phrygian.
    tune: {
      palette: { lead: GM.whistle, center: 76 },
      tonic: "Gb", mode: "phrygian", bpm: 100,
      extra: (sec) => wobble(sec, 0),
    },
  },
  {
    card: "core-096", family: "trap", name: "My Pawn", set: "Core", type: "Trap", tags: [], rarity: "Mythic",
    // Its theme's baroque hall: the motif on pizzicato, the harpsichord's sixteenths, a bassoon walking.
    tune: {
      palette: { lead: GM.pizz, second: GM.harpsichord, bass: GM.bassoon, color: GM.strings, style: "baroque", center: 69 },
      tonic: "E", mode: "harmonic", bpm: 104, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  // ---- Classic ----
  {
    card: "classic-009", family: "trap", name: "Income Tax", set: "Classic", type: "Trap", tags: [], rarity: "Legendary",
    // The tax collector's march: a muted trumpet counting coins over a tuba.
    tune: {
      palette: { lead: GM.mutedTrumpet, second: GM.strings, bass: GM.tuba, color: GM.celesta, style: "march", center: 69 },
      tonic: "G", mode: "harmonic", bpm: 116, prog: ["i", ["V", "i"]],
      melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
];
