// The unit family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM, MOTIF_CELL, line, note } from "../../compose.mjs";
import { pitch } from "../../theory.mjs";
import { droop, LOSER_MELODY, LOSER_PROG } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-100", family: "unit", name: "Ceaseless Void", set: "Core", type: "Unit", tags: [], rarity: "Mythic",
    // Its theme's void: the motif stretched to twice its length on celesta stars, over choir and drone.
    tune: {
      palette: { lead: GM.celesta, second: GM.choir, bass: GM.contrabass, color: GM.metalPad, style: "chant", center: 79 },
      tonic: "C", mode: "phrygian", bpm: 112, prog: ["i", ["ii", "i"]],
      melody: [[0, 1], [1, 1], [3, 2.5], [2, 0.5], [1, 1], [0, 2]],
    },
  },
  // ---- Classic ----
  {
    card: "classic-033", family: "unit", name: "Joro", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A spider on its web: harpsichord in harmonic minor, the answer creeping over the flat sixth.
    tune: {
      palette: { lead: GM.harpsichord, second: GM.pizz, bass: GM.cello, color: GM.celesta, style: "baroque", center: 67 },
      tonic: "Db", mode: "harmonic", bpm: 108, prog: ["i", ["V", "i"]],
      melody: [...MOTIF_CELL, [6, 0.5], [5, 0.5], [6, 0.5], [4, 0.5], [0, 2]],
    },
  },
  {
    card: "classic-045", family: "unit", name: "Nature Titan", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // Something huge waking: horns on the motif widened to a fifth and an octave, choir, timpani.
    tune: {
      palette: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 60 },
      tonic: "Eb", mode: "mixolydian", bpm: 96, prog: ["I", ["VII", "I"]],
      melody: [[0, 1], [4, 0.5], [7, 1.5], [6, 0.5], [4, 0.5], [6, 1], [3, 1], [0, 2]],
    },
  },
  {
    card: "classic-056", family: "unit", name: "Spell Tyrant", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A tyrant's entrance: trombone and organ in B-flat minor.
    tune: {
      palette: { lead: GM.trombone, second: GM.organ, bass: GM.contrabass, color: GM.celesta, style: "fanfare", center: 58 },
      tonic: "Bb", mode: "minor", bpm: 104,
    },
  },
  {
    card: "classic-085", family: "unit", name: "King Wagtoggle", set: "Classic", type: "Unit", tags: [], rarity: "Legendary",
    // A royal herald: trumpet with a repeated-note pickup over strings, harpsichord and timpani.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.harpsichord, style: "fanfare", center: 72 },
      tonic: "D", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[4, 0.25], [4, 0.25], [5, 0.5], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [3, 0.5], [1, 0.5], [0, 2]],
    },
  },
  // ---- Classic+ ----
  {
    card: "classicplus-019-1", family: "unit", name: "Top Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The top lane's tank: the League's call on a trombone that sags on its last note.
    tune: {
      palette: { lead: GM.trombone, second: GM.strings, bass: GM.tuba, color: GM.harp, style: "fanfare", center: 56 },
      tonic: "A", mode: "minor", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => droop(sec, 0, 6.5),
    },
  },
  {
    card: "classicplus-019-2", family: "unit", name: "Jungle Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "A", mode: "dorian", bpm: 120, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-019-3", family: "unit", name: "Mid Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // The mid lane's mage flips a coin: two bright tings over a synth that comes down on tails.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67, extra: GM.bells },
      tonic: "A", mode: "minor", bpm: 128, prog: LOSER_PROG, melody: LOSER_MELODY,
      extra: (sec) => {
        note(sec, 7, 0, 0.5, pitch(sec.k, 7, 1), 64, { exact: true });
        note(sec, 7, 0.5, 0.75, pitch(sec.k, 11, 1), 58, { exact: true });
      },
    },
  },
  {
    card: "classicplus-019-4", family: "unit", name: "Support Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.flute, second: GM.choir, bass: GM.cello, color: GM.harp, style: "swell", center: 74 },
      tonic: "A", mode: "dorian", bpm: 100, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-019-5", family: "unit", name: "Bot Loser", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    tune: {
      palette: { lead: GM.saw, second: GM.square, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 69 },
      tonic: "A", mode: "minor", bpm: 140, prog: LOSER_PROG, melody: LOSER_MELODY,
    },
  },
  {
    card: "classicplus-073-1", family: "unit", name: "Classic Golem", set: "Classic+", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // Stone on the march: low brass and timpani.
    tune: { palette: { lead: GM.tuba, second: GM.trombone, bass: GM.contrabass, color: GM.harp, style: "march", center: 52 } },
  },
  {
    card: "classicplus-075", family: "unit", name: "J-lease J-Jungle EX-plorer", set: "Classic+", type: "Unit", tags: [], rarity: "Legendary",
    // Into the jungle: pan flute over marimba and bongos.
    tune: {
      palette: { lead: GM.panFlute, second: GM.marimba, bass: GM.acBass, color: GM.kalimba, style: "bounce", center: 74 },
      tonic: "F", mode: "mixolydian", bpm: 120,
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-051", family: "unit", name: "Devin Bot", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // A bot spinning up: a square wave's motif over a sixteenth arpeggio that fills the bar, as its 1/1s fill the board.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 72 },
      mode: "dorian", bpm: 132,
    },
  },
  {
    card: "meditative-065", family: "unit", name: "Keymaster Keenus", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary",
    // Every keyword at once: the whole orchestra on the motif, a glockenspiel doubling it an octave up.
    tune: {
      palette: { lead: GM.trumpet, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", center: 67 },
      bpm: 112,
      extra: (sec, s) => line(sec, { ch: 10, notes: s.melody, octave: s.leadOctave + 1, vel: 48 }),
    },
  },
  { card: "meditative-086", family: "unit", name: "Mayor Medinamogger", set: "Meditative", type: "Unit", tags: [], rarity: "Legendary" },
  {
    card: "meditative-097-8", family: "unit", name: "Prison", set: "Meditative", type: "Unit", tags: ["Token"], rarity: "Legendary",
    // A cell door: a trombone over string tremolo, a timpani stroke and a bell's clang falling.
    tune: { palette: { lead: GM.trombone, second: GM.tremolo, bass: GM.contrabass, color: GM.bells, style: "dark", center: 60 }, mode: "harmonic" },
  },
  // ---- Meditative+ ----
  {
    card: "meditativeplus-024", family: "unit", name: "Bob, Wisconsin's Strongest Soldier", set: "Meditative+", type: "Unit", tags: [], rarity: "Legendary",
    // Wisconsin's strongest on parade: the trumpet's motif over brass on every beat, a tuba and a snare's march, in B-flat.
    tune: {
      palette: { lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "march", center: 67 },
      tonic: "Bb", mode: "major", bpm: 112,
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-066", family: "unit", name: "Miner mk5", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-070", family: "unit", name: "Z'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-071", family: "unit", name: "A'Zoth", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-073", family: "unit", name: "Paragon mk2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-074", family: "unit", name: "Paragon-X", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-080", family: "unit", name: "Galaxy", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-085", family: "unit", name: "Prototype-X1", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-086", family: "unit", name: "Prototype-X2", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-150-1", family: "unit", name: "Stinkyscape Golem", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-t-dormant-starship", family: "unit", name: "Dormant Starship", set: "Stinkyscape", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-t-shield-layer", family: "unit", name: "Drone Battleship (Shield Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-propagation-layer", family: "unit", name: "Drone Battleship (Propagation Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-meltdown-layer", family: "unit", name: "Drone Battleship (Meltdown Layer)", set: "Stinkyscape", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-039-1", family: "unit", name: "Training-Grounds Golem", set: "Training Grounds", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-003", family: "unit", name: "High Evolutionary", set: "Stinkyscape+", type: "Unit", tags: ["Swarm"], rarity: "Legendary" },
  { card: "stinkyscapeplus-007", family: "unit", name: "Churnwalker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-081", family: "unit", name: "Doomsayer", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscapeplus-084", family: "unit", name: "Bogos Binted", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // Issue #5691: patched Epic to Mythic.
  { card: "stinkyscapeplus-156", family: "unit", name: "Horizon Breaker", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "stinkyscapeplus-157", family: "unit", name: "Phantom Shipyard", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-160", family: "unit", name: "Icarus", set: "Stinkyscape+", type: "Unit", tags: [], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-016-2", family: "unit", name: "Travertine Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-037", family: "unit", name: "Old Grum", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-046", family: "unit", name: "Manifestor", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-099", family: "unit", name: "Jlorewalker Cho", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-112", family: "unit", name: "Jilliax Deluxe", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Mythic" },
  { card: "felinorsvshumans-112-1", family: "unit", name: "Recursion Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-2", family: "unit", name: "Durability Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-3", family: "unit", name: "Haywire Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-4", family: "unit", name: "Starpiece Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-5", family: "unit", name: "Pylon Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-6", family: "unit", name: "Power Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-7", family: "unit", name: "Heavy Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-8", family: "unit", name: "Utility Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-9", family: "unit", name: "Twin Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-10", family: "unit", name: "Viral Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-11", family: "unit", name: "Perfect Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-12", family: "unit", name: "Debuff Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-112-13", family: "unit", name: "Indestructible Module", set: "Felinors vs Humans", type: "Unit", tags: ["Token"], rarity: "Mythic" },
];
