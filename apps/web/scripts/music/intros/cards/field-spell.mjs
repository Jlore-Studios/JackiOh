// The field-spell family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM, DR, DRUMS, MOTIF_CELL, note, arp } from "../../compose.mjs";
import { lastBarOf, THEME_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-093", family: "field-spell", name: "Combo-Index", set: "Core", type: "Field Spell", tags: [], rarity: "Legendary",
    // The grades climb from E to S: the motif, then a run up through the scale to the octave.
    tune: {
      palette: { lead: GM.vibes, color: GM.harp, center: 72 },
      tonic: "E", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [...MOTIF_CELL, [1, 0.25], [2, 0.25], [3, 0.25], [4, 0.25], [5, 0.25], [6, 0.25], [7, 2.5]],
    },
  },
  // ---- Classic ----
  { card: "classic-007", family: "field-spell", name: "InfiniScepter", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "classic-028", family: "field-spell", name: "Second Wind", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary" },
  // ---- Classic+ ----
  {
    card: "classicplus-078", family: "field-spell", name: "Claude's Datacenter", set: "Classic+", type: "Field Spell", tags: [], rarity: "Legendary",
    // Racks humming: an FM piano over a warm pad, crystal arpeggios, a pulse like fans spinning up.
    tune: {
      palette: { lead: GM.ep2, second: GM.warmPad, bass: GM.synthBass1, color: GM.crystal, style: "synth", center: 72 },
      tonic: "C", mode: "dorian", bpm: 116,
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-007", family: "field-spell", name: "Introspection", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // Turning inward: a pan flute takes the motif upside down over a choir that swells in.
    tune: {
      palette: { lead: GM.panFlute, center: 72 },
      bpm: 100,
      melody: [[0, 0.5], [-1, 0.5], [-3, 1.5], [-2, 0.5], [-1, 0.5], [0, 0.5], [2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-011", family: "field-spell", name: "Double Header", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // The first card twice: the motif, then its copy (not Radiant) a fourth lower, which lands home.
    tune: { bpm: 104, melody: [...THEME_MOTIF, ...MOTIF_CELL] },
  },
  { card: "meditative-026", family: "field-spell", name: "Alternate Fate", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "meditative-063", family: "field-spell", name: "Skull of J'Nari", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  {
    card: "meditative-071", family: "field-spell", name: "Pareto Optimality", set: "Meditative", type: "Field Spell", tags: [], rarity: "Mythic",
    // Its theme's study: the piccolo's motif in F harmonic minor over the marimba's four-notes-in-five, the Cane's crack before the cadence.
    tune: {
      palette: { lead: GM.piccolo, second: GM.pizz, bass: GM.pizz, color: GM.dulcimer, style: "pizz", center: 79, extra: GM.marimba },
      tonic: "F", mode: "harmonic", bpm: 120, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec) => {
        arp(sec, { ch: 7, step: 0.25, pattern: [0, 0, 0, 0, 2], center: 60, vel: 44, until: lastBarOf(sec) });
        note(sec, DRUMS, lastBarOf(sec) - 0.5, 0.25, DR.stick, 96, { exact: true });
      },
    },
  },
  { card: "meditative-075", family: "field-spell", name: "Ever Growing Tree", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "meditative-080", family: "field-spell", name: "Aluneth", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary" },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-007", family: "field-spell", name: "The Greatest Heist", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary" },
  { card: "stinkyscape-018-1", family: "field-spell", name: "MELCHIOR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-018-2", family: "field-spell", name: "BALTHASAR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-018-3", family: "field-spell", name: "CASPER", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-039", family: "field-spell", name: "The Narcor Project", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-112", family: "field-spell", name: "Job Application", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary" },
  { card: "stinkyscape-147-2", family: "field-spell", name: "Wardrum Blob", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-152", family: "field-spell", name: "Sanctum", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-061-1", family: "field-spell", name: "Shawarma Law", set: "Stinkyscape+", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-050", family: "field-spell", name: "Field Kit", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-060-1", family: "field-spell", name: "Tools of Creation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-060-2", family: "field-spell", name: "Tools of Cremation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-115", family: "field-spell", name: "Chaos Vending Machine", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary" },
];
