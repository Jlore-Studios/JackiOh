// The quickdraw family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM, bass } from "../../compose.mjs";
import { glintRun, timpaniRoll, THEME_MOTIF, HIGH_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-098", family: "quickdraw", name: "Heroic Power", set: "Core", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // Its theme's fanfare: the timpani's crescendo roll, then the motif on the trumpet, closed on the tonic.
    tune: {
      palette: { lead: GM.trumpet, second: GM.horn, bass: GM.contrabass, color: GM.strings, style: "fanfare", center: 70, extra: GM.trombone },
      tonic: "C", mode: "major", bpm: 96, prog: ["I", ["V", "I"]],
      melody: [...THEME_MOTIF, [2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec) => {
        timpaniRoll(sec, 4, 0, 1, 78);
        bass(sec, { ch: 7, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.8]], octave: -1, vel: 60 });
      },
    },
  },
  // ---- Classic ----
  {
    card: "classic-090", family: "quickdraw", name: "In Too Deep", set: "Classic", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // Its theme's deep water: the harp descending, vibes on the motif sinking back to the tonic.
    tune: {
      palette: { lead: GM.vibes, second: GM.haloPad, bass: GM.fretless, color: GM.harp, style: "swell", center: 74, extra: GM.atmosphere },
      tonic: "Eb", mode: "lydian", bpm: 100, prog: ["I", ["ii", "I"]],
      melody: [...HIGH_MOTIF, [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
      extra: (sec) => glintRun(sec, 3, 0, { count: 8, step: 0.25, center: 72, vel: 46, down: true }),
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-008", family: "quickdraw", name: "Reach the Summit", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // Its theme's climb: the motif in D major's pentatonic on the pan flute, then a run up to the summit two octaves on.
    tune: {
      palette: { lead: GM.panFlute, second: GM.strings, bass: GM.contrabass, color: GM.dulcimer, style: "swell", center: 74 },
      tonic: "D", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [4, 0.5], [7, 0.5], [8, 0.5], [9, 0.5], [11, 0.5], [14, 1.5]],
    },
  },
  {
    card: "meditative-020", family: "quickdraw", name: "Aestheticize the Game", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // Its theme's garden: three bars of 3/4, the flute's motif over a koto's harp, a bowed pad holding the close.
    tune: {
      palette: { lead: GM.flute, second: GM.harp, bass: GM.cello, color: GM.bowedPad, style: "chime", center: 72 },
      tonic: "Eb", mode: "major", bpm: 112, beatsPerBar: 3, bars: 3, prog: ["I", "IV", ["V", "I"]],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [5, 0.5], [4, 0.5], [7, 0.5], [8, 0.5], [7, 1], [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  // ---- Meditative+ ----
  {
    card: "meditativeplus-001", family: "quickdraw", name: "Bob's Plan", set: "Meditative+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A plan in two moves over a quick gallop: the pan flute climbs as Reach the Summit's theme does, then
    // turns home through Aestheticize the Game's lift to the octave, in D major.
    tune: {
      palette: { lead: GM.panFlute, second: GM.harp, bass: GM.acBass, color: GM.dulcimer, style: "gallop", center: 74 },
      tonic: "D", mode: "major", bpm: 120, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [4, 0.5], [5, 0.5], [7, 1], [1, 0.5], [0, 1.5]],
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-016", family: "quickdraw", name: "Rod of Ages", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-044", family: "quickdraw", name: "Great Paperclip Theory", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-116", family: "quickdraw", name: "Megabase", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Legendary" },
  { card: "stinkyscape-148", family: "quickdraw", name: "Alteran Reach", set: "Stinkyscape", type: "Field Spell", tags: ["Wincon",  "Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscape-154", family: "quickdraw", name: "Dice of Doom", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-040", family: "quickdraw", name: "Goetzmann Game Design", set: "Training Grounds", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-082", family: "quickdraw", name: "Endless Expedition", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic" },
  { card: "stinkyscapeplus-132", family: "quickdraw", name: "Great Paperclip Theory II", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw", "Mindustrial", "Paperclip"], rarity: "Mythic" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-073", family: "quickdraw", name: "Bloodforged Crusader", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Quickdraw"], rarity: "Mythic" },
];
