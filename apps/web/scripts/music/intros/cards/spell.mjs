// The spell family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { GM, DR, line, note } from "../../compose.mjs";
import { pitch } from "../../theory.mjs";
import { holdCadence, glintRun, introDrums, beforeLastBar, lastBarOf, THEME_MOTIF, HIGH_MOTIF, LEAGUE_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-083", family: "spell", name: "Transmogulate", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // Everything turns Legendary: a celesta in lydian, and brass taking the cadence as the change lands.
    tune: {
      palette: { lead: GM.celesta, color: GM.harp, extra: GM.brass },
      tonic: "Ab", mode: "lydian", bpm: 104,
      extra: (sec) => holdCadence(sec, 7, 60, 58),
    },
  },
  {
    card: "core-087", family: "spell", name: "Pocket Chaos", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // A swap: the motif goes up on the xylophone and comes back upside down.
    tune: {
      palette: { lead: GM.xylophone, second: GM.calliope, bass: GM.tuba, color: GM.glock, style: "carnival", center: 76 },
      tonic: "B", mode: "harmonic", bpm: 138, prog: ["i", ["V", "i"]],
      melody: [...THEME_MOTIF, [3, 0.5], [1, 0.5], [2, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "core-097", family: "spell", name: "Zephrys", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's west wind: flute over string tremolo, the harp's glissando, the lydian fourth on top.
    tune: {
      palette: { lead: GM.flute, second: GM.tremolo, bass: GM.fretless, color: GM.harp, style: "swell", center: 79 },
      tonic: "F", mode: "lydian", bpm: 96, prog: ["I", ["ii", "I"]],
      melody: [...HIGH_MOTIF, [10, 0.5], [8, 0.5], [5, 0.5], [6, 0.5], [7, 2]],
      extra: (sec) => glintRun(sec, 3, 0, { count: 9, step: 0.125, center: 60, vel: 50 }),
    },
  },
  {
    card: "core-099", family: "spell", name: "Craft a Card", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's workshop: kalimba on the motif over marimba and woodblocks, climbing to the octave.
    tune: {
      palette: { lead: GM.kalimba, second: GM.marimba, bass: GM.pizz, color: GM.clarinet, style: "bounce", center: 76 },
      tonic: "G", mode: "major", bpm: 108, prog: ["I", ["V", "I"]],
      melody: [...HIGH_MOTIF, [8, 0.5], [9, 0.5], [11, 0.5], [13, 0.5], [14, 2]],
      extra: (sec) => introDrums(sec, [[0, DR.blockLo, 56], [1, DR.blockHi, 44], [1.5, DR.blockHi, 36], [2, DR.blockLo, 52], [3, DR.blockHi, 44], [3.5, DR.claves, 40]], { skip: beforeLastBar(sec) }),
    },
  },
  // ---- Classic ----
  { card: "classic-044", family: "spell", name: "Back from the GY", set: "Classic", type: "Spell", tags: [], rarity: "Legendary" },
  // ---- Classic+ ----
  {
    card: "classicplus-019", family: "spell", name: "League of Losers", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // The match is starting: a synth-brass call to arms that its five Losers each go on to fumble.
    tune: {
      palette: { lead: GM.synthBrass, second: GM.strings, bass: GM.synthBass1, color: GM.bells, style: "orchestral", center: 64 },
      tonic: "A", mode: "minor", bpm: 104, prog: [["i", "VI"], ["V+", "i"]],
      melody: [...LEAGUE_MOTIF, [4, 0.5], [6, 0.5], [8, 1], [7, 2]],
    },
  },
  {
    card: "classicplus-027", family: "spell", name: "Zephrys Zealotism", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's chant: timpani on every beat, the motif on pan flute over organ and choir, in dorian.
    tune: {
      palette: { lead: GM.panFlute, second: GM.organ, bass: GM.contrabass, color: GM.choir, style: "chant", center: 74 },
      tonic: "D", mode: "dorian", bpm: 104, prog: ["i", ["IV", "i"]],
      melody: [...THEME_MOTIF, [5, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-029", family: "spell", name: "Portal to the Past", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's music box: the motif, then the motif turned back on itself, a viola rising against it.
    tune: {
      palette: { lead: GM.musicBox, second: GM.strings, bass: GM.cello, color: GM.glock, style: "sparkle", center: 79, extra: GM.viola },
      tonic: "Bb", mode: "major", bpm: 100, prog: [["I", "vi"], ["V", "I"]],
      melody: [...HIGH_MOTIF, [7, 0.25], [8, 0.25], [9, 0.5], [10, 1], [8, 0.5], [7, 1.5]],
      extra: (sec) => line(sec, { ch: 7, notes: [[2, 1], [3, 1], [4, 1], [5, 1], [4, 2], [2, 2]], octave: -1, vel: 60 }),
    },
  },
  { card: "classicplus-035", family: "spell", name: "Rollback", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary" },
  {
    card: "classicplus-043", family: "spell", name: "AI Slop", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // Generated: the motif stutters in on a square wave over synths.
    tune: {
      palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", center: 67 },
      tonic: "E", mode: "minor", bpm: 128, prog: ["i", ["V+", "i"]],
      melody: [[4, 0.25], [4, 0.25], [4, 0.25], [5, 0.25], [7, 1.5], [6, 0.5], [5, 0.5], [4, 0.5], [3, 0.25], [3, 0.25], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    },
  },
  {
    card: "classicplus-047", family: "spell", name: "Jogg's Box", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // A box of spells opening: a music box over strings, a celesta's ripple.
    tune: {
      palette: { lead: GM.musicBox, second: GM.strings, bass: GM.cello, color: GM.celesta, style: "sparkle", center: 79 },
      tonic: "G", mode: "major", bpm: 112,
    },
  },
  { card: "classicplus-075-1", family: "spell", name: "J-lease J-Jungle EX-plorer Pack", set: "Classic+", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  // ---- Meditative ----
  {
    card: "meditative-017", family: "spell", name: "True Craft a Card", set: "Meditative", type: "Spell", tags: [], rarity: "Mythic",
    // Its theme's workshop: Craft a Card's climb to the octave on the yangqin's dulcimer, in A major's pentatonic, a bell as it lands.
    tune: {
      palette: { lead: GM.dulcimer, second: GM.marimba, bass: GM.pizz, color: GM.kalimba, style: "bounce", center: 76, extra: GM.bells },
      tonic: "A", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[7, 0.5], [8, 0.5], [11, 1.5], [9, 0.5], [8, 0.5], [7, 0.5], [8, 0.5], [9, 0.5], [11, 0.5], [12, 0.5], [14, 2]],
      extra: (sec) => note(sec, 7, lastBarOf(sec), 2, pitch(sec.k, 7, 0), 64, { exact: true }),
    },
  },
  // ---- Meditative+ ----
  {
    card: "meditativeplus-026", family: "spell", name: "Scratch Pad", set: "Meditative+", type: "Spell", tags: [], rarity: "Mythic",
    // A blank page: True Craft a Card's climb to the octave on an electric piano, in E major, then written
    // back down a step at a time to the tonic.
    tune: {
      palette: { lead: GM.ep1, second: GM.marimba, bass: GM.fingerBass, color: GM.crystal, style: "sparkle", center: 76 },
      tonic: "E", mode: "major", bpm: 112, prog: ["I", ["V", "I"]],
      melody: [[7, 0.5], [8, 0.5], [11, 1.5], [9, 0.5], [8, 0.5], [7, 0.5], [10, 0.5], [9, 0.5], [8, 1], [7, 2]],
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-004", family: "spell", name: "Olivian Expanse", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Mythic" },
  { card: "stinkyscape-018", family: "spell", name: "Imitated Instrumentality", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-112-1", family: "spell", name: "Paycheck", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscape-148-1", family: "spell", name: "Edge of the Universe", set: "Stinkyscape", type: "Spell", tags: ["Wincon",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-149", family: "spell", name: "Wildar", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-153", family: "spell", name: "Stimmycheck", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-176", family: "spell", name: "Preemptive Strike", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscape-t-narcor", family: "spell", name: "Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource",  "Token"], rarity: "Legendary" },
  { card: "stinkyscape-t-red-narcor", family: "spell", name: "Red Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource",  "Token"], rarity: "Mythic" },
  { card: "stinkyscape-t-anomaly-found", family: "spell", name: "Anomaly Found!", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Mythic" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-037", family: "spell", name: "Seance", set: "Training Grounds", type: "Spell", tags: [], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-075-1", family: "spell", name: "J-lease S-Space EX-plorer Pack", set: "Stinkyscape+", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "stinkyscapeplus-095", family: "spell", name: "JC Backed", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-098", family: "spell", name: "Doomed Ship", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "stinkyscapeplus-155", family: "spell", name: "The Far Vagabond", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Mythic" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-016", family: "spell", name: "Travertine", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-016-1", family: "spell", name: "Travertine Stack", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-031", family: "spell", name: "Desperate Plea", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
  { card: "felinorsvshumans-034", family: "spell", name: "Half-True Craft a Card", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Mythic" },
  { card: "felinorsvshumans-098-2", family: "spell", name: "Dream Portal", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-114", family: "spell", name: "Kethspiracy", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary" },
];
