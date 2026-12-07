// The chaos family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM } from "../../compose.mjs";
import { slotMachine } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-095", family: "chaos", name: "Call to Chaos (Core Edition)", set: "Core", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // The slot machine spins, and one bell rings for the one effect it rolls.
    tune: {
      palette: { extra: GM.bells },
      tonic: "C", mode: "mixolydian", bpm: 138,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  // ---- Classic+ ----
  { card: "classicplus-073", family: "chaos", name: "Call to Chaos (Classic Edition)", set: "Classic+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Its own slot machine, on a square wave in harmonic minor.
    tune: {
      palette: { lead: GM.square, extra: GM.bells },
      tonic: "E", mode: "harmonic", bpm: 144,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-095", family: "chaos", name: "Call to Chaos (Meditative Edition)", set: "Meditative", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary",
    // Its own slot machine, on the yangqin's dulcimer in D dorian.
    tune: {
      palette: { lead: GM.dulcimer, extra: GM.bells },
      tonic: "D", mode: "dorian", bpm: 140,
      extra: (sec) => slotMachine(sec, 10, 1),
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-150", family: "chaos", name: "Call to Chaos (Stinky Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  { card: "stinkyscape-151", family: "chaos", name: "Call to Chaos (Scape Edition)", set: "Stinkyscape", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-039", family: "chaos", name: "Call to Chaos (Training-Grounds Edition)", set: "Training Grounds", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-142", family: "chaos", name: "Call to Chaos (Mindustrial-Swarm Edition)", set: "Stinkyscape+", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-100", family: "chaos", name: "Call to Chaos (Felinors vs. Humans Edition)", set: "Felinors vs Humans", type: "Spell", tags: ["Call to Chaos"], rarity: "Legendary" },
];
