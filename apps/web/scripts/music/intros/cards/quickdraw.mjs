// The quickdraw family's card intros (R1352, R5827000).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Core ----
  {
    card: "core-098", family: "quickdraw", name: "Heroic Power", set: "Core", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A showdown at high noon in C mixolydian: the whistle arcs up the fifth and rides home.
    tune: {
      tonic: "C", mode: "mixolydian", bpm: 132, prog: ["I", ["VII", "I"]],
      melody: [[0, 0.5], [4, 0.5], [5, 1], [4, 0.5], [2, 0.5], [1, 0.5], [2, 1], [0, 1], [4, 1], [0, 1.5]],
    },
  },
  // ---- Classic ----
  {
    card: "classic-090", family: "quickdraw", name: "In Too Deep", set: "Classic", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A slow drawl in Eb mixolydian: the whistle hangs high, then walks down to the tonic.
    tune: {
      tonic: "Eb", mode: "mixolydian", bpm: 128, prog: [["I", "IV"], ["VII", "I"]],
      melody: [[7, 0.5], [5, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [2, 1], [1, 0.5], [2, 0.5], [0, 2]],
    },
  },
  // ---- Meditative ----
  {
    card: "meditative-008", family: "quickdraw", name: "Reach the Summit", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // A climb in D major: the whistle rises a fourth, circles, and plants the flag on the octave.
    tune: {
      tonic: "D", mode: "major", bpm: 140, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1], [2, 0.5], [1, 0.5], [5, 1], [4, 0.5], [5, 0.5], [7, 1], [0, 2]],
    },
  },
  {
    card: "meditative-020", family: "quickdraw", name: "Aestheticize the Game", set: "Meditative", type: "Spell", tags: ["Quickdraw", "Wincon"], rarity: "Mythic",
    // A garden duel in Eb major: the whistle lifts to the octave and settles by step.
    tune: {
      tonic: "Eb", mode: "major", bpm: 136, prog: [["I", "vi"], ["V", "I"]],
      melody: [[4, 0.5], [5, 0.5], [7, 1], [5, 0.5], [4, 0.5], [7, 0.5], [8, 1.5], [7, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [0, 1]],
    },
  },
  // ---- Meditative+ ----
  {
    card: "meditativeplus-001", family: "quickdraw", name: "Bob's Plan", set: "Meditative+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A plan in two moves in D major: the whistle climbs, turns home, and tips its hat.
    tune: {
      tonic: "D", mode: "major", bpm: 144, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [4, 0.5], [5, 0.5], [7, 1], [1, 1], [0, 1]],
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  {
    card: "stinkyscape-016", family: "quickdraw", name: "Rod of Ages", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // An old rod's drawl in A dorian: a long tonic, a fifth's arc, a walk back down.
    tune: {
      tonic: "A", mode: "dorian", bpm: 140, prog: ["i", ["IV", "i"]],
      melody: [[0, 1], [2, 0.5], [3, 0.5], [5, 1], [3, 0.5], [2, 0.5], [4, 1], [3, 0.5], [2, 0.5], [1, 0.5], [0, 1.5]],
    },
  },
  {
    card: "stinkyscape-044", family: "quickdraw", name: "Great Paperclip Theory", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A clerk's quick draw in G mixolydian: doubled fourths, a fifth held, a bow to the tonic.
    tune: {
      tonic: "G", mode: "mixolydian", bpm: 136, prog: ["I", ["VII", "I"]],
      melody: [[4, 0.5], [4, 0.5], [5, 1], [7, 0.5], [5, 0.5], [4, 0.5], [2, 1], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "stinkyscape-116", family: "quickdraw", name: "Megabase", set: "Stinkyscape", type: "Field Spell", tags: ["Quickdraw"], rarity: "Legendary",
    // The base's anthem in E dorian: a doubled tonic, a third held, a salute home.
    tune: {
      tonic: "E", mode: "dorian", bpm: 132, prog: [["i", "VII"], ["IV", "i"]],
      melody: [[0, 0.5], [0, 0.5], [3, 1], [2, 0.5], [3, 0.5], [5, 1], [3, 0.5], [2, 0.5], [1, 0.5], [2, 0.5], [0, 2]],
    },
  },
  {
    card: "stinkyscape-148", family: "quickdraw", name: "Alteran Reach", set: "Stinkyscape", type: "Field Spell", tags: ["Wincon", "Quickdraw"], rarity: "Mythic",
    // A long reach in B mixolydian: the whistle holds high, dips, and rides back up to fall home.
    tune: {
      tonic: "B", mode: "mixolydian", bpm: 140, prog: [["I", "v"], ["IV", "I"]],
      melody: [[7, 1], [4, 0.5], [5, 0.5], [4, 0.5], [7, 1], [5, 0.5], [4, 0.5], [7, 0.5], [5, 1], [2, 0.5], [0, 1.5]],
    },
  },
  {
    card: "stinkyscape-154", family: "quickdraw", name: "Dice of Doom", set: "Stinkyscape", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // Loaded dice in F mixolydian: a stepwise throw, a held fourth, a roll onto the tonic.
    tune: {
      tonic: "F", mode: "mixolydian", bpm: 148, prog: ["I", ["VII", "I"]],
      melody: [[0, 0.5], [2, 1], [4, 0.5], [5, 0.5], [4, 1], [2, 0.5], [4, 0.5], [5, 1], [4, 0.5], [2, 0.5], [0, 1.5]],
    },
  },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  {
    card: "traininggrounds-040", family: "quickdraw", name: "Goetzmann Game Design", set: "Training Grounds", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A designer's duel in A mixolydian: a fourth held out, a climb, a long tonic bow.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 144, prog: [["I", "IV"], ["VII", "I"]],
      melody: [[4, 1.5], [5, 0.5], [4, 0.5], [2, 1], [4, 0.5], [5, 0.5], [7, 1], [5, 0.5], [4, 0.5], [0, 1.5]],
    },
  },
  // ---- Stinkyscape+ (R3572000) ----
  {
    card: "stinkyscapeplus-082", family: "quickdraw", name: "Endless Expedition", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // An endless ride in D dorian: the whistle wanders up, circles, and trots home.
    tune: {
      tonic: "D", mode: "dorian", bpm: 138, prog: ["i", ["IV", "i"]],
      melody: [[2, 0.5], [3, 0.5], [5, 1], [3, 1], [2, 0.5], [1, 0.5], [2, 1], [0, 0.5], [4, 0.5], [0, 2]],
    },
  },
  {
    card: "stinkyscapeplus-132", family: "quickdraw", name: "Great Paperclip Theory II", set: "Stinkyscape+", type: "Spell", tags: ["Quickdraw", "Mindustrial", "Paperclip"], rarity: "Mythic",
    // The sequel's draw in G dorian: up to the octave, a held fourth, a step home.
    tune: {
      tonic: "G", mode: "dorian", bpm: 142, prog: [["i", "III"], ["IV", "i"]],
      melody: [[4, 0.5], [5, 0.5], [7, 0.5], [8, 1], [7, 0.5], [5, 0.5], [4, 1], [2, 0.5], [3, 0.5], [2, 0.5], [0, 2]],
    },
  },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  {
    card: "felinorsvshumans-073", family: "quickdraw", name: "Bloodforged Crusader", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Quickdraw"], rarity: "Mythic",
    // A crusader's charge in E mixolydian: fourths traded, a fifth held, a fall to the tonic.
    tune: {
      tonic: "E", mode: "mixolydian", bpm: 146, prog: ["I", ["VII", "I"]],
      melody: [[0, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [5, 1], [7, 0.5], [5, 0.5], [4, 1.5], [2, 0.5], [2, 0.5], [0, 1.5]],
    },
  },
  // ---- Vainglorious (#8014) ----
  {
    card: "vainglorious-091", family: "quickdraw", name: "Coronation", set: "Vainglorious", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A crowning at high noon: the whistle climbs to the crown and holds it.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 128, prog: ["I", ["VII", "I"]],
      melody: [[0, 1], [4, 1], [5, 0.5], [7, 0.5], [5, 1], [4, 1], [2, 1], [0, 2]],
    },
  },
  {
    card: "vainglorious-096", family: "quickdraw", name: "Hero's Journey", set: "Vainglorious", type: "Field Spell", tags: ["Quickdraw", "Quest"], rarity: "Mythic",
    // A quest met trial by trial: the whistle climbs, turns back once, reaches the octave.
    tune: {
      tonic: "D", mode: "mixolydian", bpm: 138, prog: ["I", ["VII", "I"]],
      melody: [[0, 1], [2, 1], [1, 0.5], [2, 0.5], [4, 1], [5, 1], [4, 0.5], [5, 0.5], [7, 2]],
    },
  },
  // #8015: Quickdraw tag names the family
  {
    card: "vainglorious-120", family: "quickdraw", name: "Rivershop", set: "Vainglorious", type: "Field Spell", tags: ["Quickdraw"], rarity: "Legendary",
    // A riverbank stall, open to whoever draws first.
    tune: {
      tonic: "A", mode: "mixolydian", bpm: 134, prog: ["I", ["VII", "I"]],
      melody: [[0, 0.5], [2, 0.5], [4, 0.5], [5, 0.5], [4, 1], [2, 0.5], [1, 0.5], [2, 1], [4, 0.5], [2, 0.5], [0, 2]],
    },
  },
  // ---- #8016 ----
  {
    card: "vainglorious-190", family: "quickdraw", name: "Deal with the Devil", set: "Vainglorious", type: "Spell", tags: ["Quickdraw"], rarity: "Mythic",
    // A high-noon bargain in Bb mixolydian: the whistle circles and signs.
    tune: {
      tonic: "Bb", mode: "mixolydian", bpm: 138, prog: ["I", ["VII", "I"]],
      melody: [[0, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 0.5], [4, 1], [5, 0.5], [4, 0.5], [2, 1], [0, 1.5]],
    },
  },
  // ---- Vainglorious (#8017) ----
  {
    card: "vainglorious-215", family: "quickdraw", name: "Frozen Through Time", set: "Vainglorious", type: "Field Spell", tags: ["Quickdraw", "Quest"], rarity: "Legendary",
    // A draw frozen mid-pull: the held note cracks and slides to the tonic.
    tune: {
      tonic: "G", mode: "dorian", bpm: 140, prog: ["i", ["IV", "i"]],
      melody: [[4, 1.5], [4, 0.5], [3, 1], [1, 1], [2, 0.5], [1, 0.5], [-1, 1], [0, 2]],
    },
  },
];
