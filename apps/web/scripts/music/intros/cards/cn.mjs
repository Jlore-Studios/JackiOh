// The cn family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM, DR, line } from "../../compose.mjs";
import { wobble, introDrums, beforeLastBar } from "../gestures.mjs";

export const CARDS = [
  // ---- Meditative ----
  { card: "meditative-039-4", family: "cn", name: "Red Jade", set: "Meditative", type: "Spell", tags: ["CN", "Token"], rarity: "Mythic" },
  { card: "meditative-039-5", family: "cn", name: "Jade Beauty", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Mythic" },
  {
    card: "meditative-040", family: "cn", name: "Feng Shui", set: "Meditative", type: "Field Spell", tags: ["CN"], rarity: "Legendary",
    // The five elements: the motif and its answer on the pentatonic's five tones, one per element (水, 木, 火, 金, 土).
    tune: {
      tonic: "G", mode: "major", bpm: 104, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-042", family: "cn", name: "CN Flea Market", set: "Meditative", type: "Spell", tags: ["CN"], rarity: "Legendary",
    // A night market: the dulcimer haggling with a xylophone over hand drums.
    tune: { palette: { second: GM.xylophone, style: "bounce" }, mode: "major", bpm: 124 },
  },
  { card: "meditative-045", family: "cn", name: "Knowledge Breaker", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Catalyst"], rarity: "Legendary" },
  { card: "meditative-045-1", family: "cn", name: "Knowledge Breaker Prime", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Prime", "Token"], rarity: "Legendary" },
  {
    card: "meditative-047", family: "cn", name: "饕餮", set: "Meditative", type: "Unit", tags: ["CN"], rarity: "Legendary",
    // The glutton of the old bronzes wakes: tuba and trombone in phrygian, an orchestra hit swallowing each downbeat.
    tune: {
      palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.orchHit, style: "boom", center: 50 },
      tonic: "C", mode: "phrygian", bpm: 100,
    },
  },
  {
    card: "meditative-049", family: "cn", name: "YileGPT", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed"], rarity: "Mythic",
    // Its theme's leash: the square wave stutters the motif, and a dulcimer joins it on the way home.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 72, extra: GM.dulcimer },
      tonic: "E", mode: "dorian", bpm: 120, prog: ["i", ["IV", "i"]],
      melody: [[4, 0.25], [4, 0.25], [6, 0.5], [9, 1.5], [7, 0.5], [6, 0.5], [4, 0.5], [6, 0.5], [4, 0.5], [2, 1], [0, 2]],
      extra: (sec, s) => line(sec, { ch: 7, notes: [[null, 4], [6, 0.5], [4, 0.5], [2, 1], [0, 2]], octave: s.leadOctave, vel: 84 }),
    },
  },
  {
    card: "meditative-049-1", family: "cn", name: "YileGPT Prime", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // Off the leash: the Tamed motif on a saw lead, faster, running on up to the octave.
    tune: {
      palette: { lead: GM.saw, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 69 },
      tonic: "E", mode: "minor", bpm: 140, prog: ["i", ["V+", "i"]],
      melody: [[4, 0.25], [4, 0.25], [6, 0.5], [9, 1.5], [7, 0.5], [6, 0.5], [4, 0.5], [11, 0.25], [11, 0.25], [10, 0.5], [9, 0.5], [8, 0.5], [7, 2]],
    },
  },
  {
    card: "meditative-049-2", family: "cn", name: "Yile's Virus", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // A virus in the system: the square lead's pitch glitching in a fast wobble, in phrygian.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67 },
      mode: "phrygian", bpm: 132,
      extra: (sec) => wobble(sec, 0, { depth: 700, perBeat: 4 }),
    },
  },
  {
    card: "meditative-049-3", family: "cn", name: "AI Girlfriend", set: "Meditative", type: "Field Spell", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // A soft voice: an electric piano's motif over vibraphone chimes and a warm pad.
    tune: {
      palette: { lead: GM.ep1, second: GM.vibes, bass: GM.fingerBass, color: GM.warmPad, style: "chime", center: 72 },
      mode: "major", bpm: 100,
    },
  },
  {
    card: "meditative-071-1", family: "cn", name: "The Cane", set: "Meditative", type: "Field Spell", tags: ["CN", "Token"], rarity: "Mythic",
    // The Cane itself: a side stick's crack on the off-beats.
    tune: { bpm: 116, extra: (sec) => introDrums(sec, [[1.5, DR.stick, 84], [3.5, DR.stick, 92]], { skip: beforeLastBar(sec) }) },
  },
  { card: "meditative-087", family: "cn", name: "Tatches the Totem", set: "Meditative", type: "Unit", tags: ["Human", "Felinor", "KY", "CN", "Jlockeed"], rarity: "Legendary" },
  {
    card: "meditative-095-1", family: "cn", name: "CN Golem", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary",
    // Stone on the march, as the Classic Golem, the dulcimer ringing on the close.
    tune: { palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.dulcimer, style: "march", center: 52 } },
  },
];
