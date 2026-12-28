// The Spells' card intros (R1352, R5827000, R5835000, R5835001, R5835002, R5835003).
// ../README.md says who owns this file. Each row files a Spell under the family of its theme: heist for a
// spell that steals, swaps or rigs, hymn for one that heals or answers, workshop for one that crafts or
// opens, cosmos for one from the dark between the stars (issue #5835).
import { LEAGUE_MOTIF } from "../gestures.mjs";

/** Each mode's cadence over two bars: the tonic, then the dominant (or its mode's own) home. */
const PROG = {
  lydian: ["I", ["II", "I"]],
  minor: ["i", ["V+", "i"]],
  major: ["I", ["V", "I"]],
  mixolydian: ["I", ["VII", "I"]],
  dorian: ["i", ["IV", "i"]],
  phrygian: ["i", ["II", "i"]],
  harmonic: ["i", ["V", "i"]],
};

/** The heist family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const HEIST = {
  tiptoe: [[0, 0.5], [2, 0.5], [0, 0.5], [2, 0.5], [4, 1], [2, 1]],
  doubleTake: [[4, 0.75], [4, 0.25], [2, 0.5], [4, 0.5], [5, 1], [4, 1]],
  swap: [[0, 0.5], [4, 0.5], [2, 1], [4, 0.5], [0, 0.5], [-1, 1]],
  rewind: [[7, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [1, 1]],
  spin: [[0, 0.25], [2, 0.25], [4, 0.25], [6, 0.25], [4, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [0, 1]],
  pocket: [[4, 1], [2, 0.5], [4, 0.5], [5, 0.5], [4, 0.5], [2, 1]],
  bag: [[0, 1], [4, 0.5], [2, 0.5], [-1, 0.5], [2, 0.5], [0, 1]],
};
const HEIST_AFTER = {
  a: [[2, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
  b: [[4, 0.5], [2, 0.5], [4, 0.5], [0, 0.5], [-1, 0.5], [0, 1.5]],
  c: [[2, 0.5], [0, 0.5], [-1, 1], [0, 2]],
  d: [[4, 0.25], [2, 0.25], [0, 0.5], [2, 0.5], [-1, 0.5], [0, 2]],
};

/** The hymn family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const HYMN = {
  answer: [[0, 1], [2, 1], [4, 1], [2, 1]],
  lecture: [[2, 1], [4, 1], [5, 1], [4, 1]],
  rise: [[0, 1], [4, 1], [7, 2]],
  spirits: [[4, 1.5], [5, 0.5], [4, 1], [2, 1]],
  quarry: [[2, 0.5], [4, 0.5], [2, 1], [0, 1], [-1, 1]],
  prayer: [[4, 2], [2, 1], [1, 1]],
  night: [[0, 2], [2, 1], [0, 1]],
  snap: [[4, 0.5], [4, 0.5], [2, 1], [5, 2]],
};
const HYMN_AFTER = {
  a: [[2, 1], [1, 1], [0, 2]],
  b: [[4, 1], [3, 1], [2, 0.5], [1, 0.5], [0, 1]],
  c: [[5, 1], [4, 1], [2, 1], [0, 1]],
  d: [[2, 2], [1, 1], [0, 1]],
  e: [[4, 1], [2, 1], [1, 0.5], [-1, 0.5], [0, 1]],
  f: [[3, 1], [2, 1], [1, 1], [0, 1]],
};

/** The workshop family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const BENCH = {
  climb: [[7, 0.5], [8, 0.5], [9, 0.5], [11, 0.5], [9, 1], [8, 1]],
  blank: [[4, 1], [2, 0.5], [0, 0.5], [2, 1], [4, 1]],
  wonders: [[0, 0.25], [2, 0.25], [4, 0.25], [7, 0.25], [4, 0.5], [7, 0.5], [9, 0.5], [7, 1.5]],
  lastGame: [[0, 1], [2, 0.5], [4, 0.5], [7, 1], [4, 1]],
  foil: [[7, 0.5], [4, 0.5], [7, 0.5], [9, 0.5], [7, 1], [4, 1]],
  dust: [[4, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [0, 1], [2, 1]],
  apart: [[0, 1.5], [2, 0.5], [4, 1], [2, 1]],
  gold: [[0, 0.5], [4, 0.5], [7, 0.5], [11, 0.5], [14, 2]],
};
const BENCH_AFTER = {
  a: [[7, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [0, 2]],
  b: [[2, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
  c: [[9, 0.5], [7, 0.5], [4, 1], [2, 0.5], [0, 1.5]],
  d: [[4, 0.5], [2, 0.5], [0, 0.5], [2, 0.5], [0, 0.5], [-1, 0.5], [0, 1]],
  e: [[5, 0.5], [4, 0.5], [7, 1], [4, 0.5], [2, 0.5], [0, 1]],
  f: [[2, 1], [0, 0.5], [2, 0.5], [0, 2]],
  g: [[11, 1], [9, 0.5], [7, 0.5], [4, 0.5], [7, 0.5], [7, 1]],
};

/** The cosmos family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const VOID = {
  chart: [[4, 2], [3, 1], [1, 1]],
  edge: [[0, 1], [4, 1], [7, 2]],
  fire: [[0, 0.5], [0, 0.5], [0, 0.5], [4, 0.5], [3, 1], [1, 1]],
  found: [[1, 1.5], [0, 0.5], [-1, 1], [1, 1]],
  minds: [[0, 1], [2, 1], [4, 1], [2, 1]],
  map: [[7, 2], [6, 1], [4, 1]],
  through: [[4, 1], [7, 1], [9, 1], [7, 1]],
  frost: [[4, 1.5], [2, 0.5], [1, 2]],
  black: [[0, 2], [-1, 1], [1, 1]],
};
const VOID_AFTER = {
  a: [[3, 1], [2, 1], [1, 1], [0, 1]],
  b: [[4, 1.5], [1, 0.5], [0, 2]],
  c: [[2, 1], [-1, 1], [0, 2]],
  d: [[6, 1], [4, 1], [1, 1], [0, 1]],
  e: [[1, 2], [-1, 1], [0, 1]],
  f: [[7, 1], [4, 1], [3, 0.5], [1, 0.5], [0, 1]],
};

export const CARDS = [
  {
    card: "core-083", family: "workshop", name: "Transmogulate", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // Everything turns Legendary: the music box runs up through gold to the octave and beyond.
    tune: { tonic: "Ab", mode: "lydian", bpm: 132, prog: PROG.lydian, melody: [...BENCH.gold, ...BENCH_AFTER.g] },
  },
  {
    card: "core-087", family: "heist", name: "Pocket Chaos", set: "Core", type: "Spell", tags: [], rarity: "Legendary",
    // A swap plot: the muted trumpet trades a high note for a low one under a creeping bass and brushes, the door closing on B minor.
    tune: { tonic: "B", mode: "minor", bpm: 118, prog: PROG.minor, melody: [...HEIST.swap, ...HEIST_AFTER.b] },
  },
  {
    card: "core-097", family: "hymn", name: "Zephrys", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // The perfect answer: the choir rises on the lydian fourth and comes to rest, an organ pedal under it, bell and amen at either end.
    tune: { tonic: "F", mode: "lydian", bpm: 100, prog: PROG.lydian, melody: [...HYMN.answer, ...HYMN_AFTER.a] },
  },
  {
    card: "core-099", family: "workshop", name: "Craft a Card", set: "Core", type: "Spell", tags: [], rarity: "Mythic",
    // The workbench: a music box climbs to the octave over xylophone ticks and woodblocks, the lid shut on G.
    tune: { tonic: "G", mode: "major", bpm: 116, prog: PROG.major, melody: [...BENCH.climb, ...BENCH_AFTER.a] },
  },
  {
    card: "classic-044", family: "hymn", name: "Back from the GY", set: "Classic", type: "Spell", tags: [], rarity: "Legendary",
    // They rise: the choir climbs from the tonic to the octave in long notes, and the hymn lifts the dead with it.
    tune: { tonic: "Bb", mode: "major", bpm: 100, prog: PROG.major, melody: [...HYMN.rise, ...HYMN_AFTER.d] },
  },
  {
    card: "classicplus-019", family: "hymn", name: "League of Losers", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // The match is starting: the call to arms its five Losers go on to fumble, now sung straight by a choir in A major.
    tune: { tonic: "A", mode: "major", bpm: 104, prog: PROG.major, melody: [...LEAGUE_MOTIF, [4, 0.5], [6, 0.5], [8, 1], [7, 2]] },
  },
  {
    card: "classicplus-027", family: "hymn", name: "Zephrys Zealotism", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // The lecture: the choir intones, line by line, the way a sermon is read, the organ answering every phrase.
    tune: { tonic: "D", mode: "mixolydian", bpm: 104, prog: PROG.mixolydian, melody: [...HYMN.lecture, ...HYMN_AFTER.c] },
  },
  {
    card: "classicplus-029", family: "workshop", name: "Portal to the Past", set: "Classic+", type: "Spell", tags: [], rarity: "Mythic",
    // The last game's music box: the tune winds up, goes round and ends on the octave.
    tune: { tonic: "Bb", mode: "major", bpm: 118, prog: PROG.major, melody: [...BENCH.lastGame, ...BENCH_AFTER.g] },
  },
  {
    card: "classicplus-035", family: "heist", name: "Rollback", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // The score rewinds: the trumpet's line walks back down the scale it climbed, a step at a time, over a stalking bass.
    tune: { tonic: "G", mode: "dorian", bpm: 112, prog: PROG.dorian, melody: [...HEIST.rewind, ...HEIST_AFTER.c] },
  },
  {
    card: "classicplus-043", family: "workshop", name: "AI Slop", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // An assembly line: the same note struck again and again, then the line runs on to its end (its old stutter's last climb is reordered, so it quotes no motif).
    tune: { tonic: "E", mode: "mixolydian", bpm: 128, prog: PROG.mixolydian, melody: [[4, 0.25], [4, 0.25], [4, 0.25], [5, 0.25], [7, 1.5], [6, 0.5], [4, 0.5], [5, 0.5], [3, 0.25], [3, 0.25], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]] },
  },
  {
    card: "classicplus-047", family: "workshop", name: "Jogg's Box", set: "Classic+", type: "Spell", tags: [], rarity: "Legendary",
    // A box of wonders: the music box runs up its comb, sixteenth by sixteenth, and a glockenspiel twinkles over it.
    tune: { tonic: "G", mode: "lydian", bpm: 130, prog: PROG.lydian, melody: [...BENCH.wonders, ...BENCH_AFTER.b] },
  },
  {
    card: "classicplus-075-1", family: "workshop", name: "J-lease J-Jungle EX-plorer Pack", set: "Classic+", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // A foil pack torn open: bright notes spill out and settle.
    tune: { tonic: "F", mode: "mixolydian", bpm: 134, prog: PROG.mixolydian, melody: [...BENCH.foil, ...BENCH_AFTER.a] },
  },
  {
    card: "meditative-017", family: "workshop", name: "True Craft a Card", set: "Meditative", type: "Spell", tags: [], rarity: "Mythic",
    // The workbench again, truer: the music box's climb lands a step lower in mixolydian and runs the cadence down by thirds.
    tune: { tonic: "A", mode: "mixolydian", bpm: 122, prog: PROG.mixolydian, melody: [...BENCH.climb, ...BENCH_AFTER.c] },
  },
  {
    card: "meditativeplus-026", family: "workshop", name: "Scratch Pad", set: "Meditative+", type: "Spell", tags: [], rarity: "Mythic",
    // A blank page: one note, then the music box fills it in a step at a time.
    tune: { tonic: "E", mode: "major", bpm: 120, prog: PROG.major, melody: [...BENCH.blank, ...BENCH_AFTER.d] },
  },
  {
    card: "stinkyscape-004", family: "cosmos", name: "Olivian Expanse", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Mythic",
    // Where the chart ends: a long note and the voice falling off the edge of it into the phrygian dark.
    tune: { tonic: "C", mode: "phrygian", bpm: 100, prog: PROG.phrygian, melody: [...VOID.chart, ...VOID_AFTER.c] },
  },
  {
    card: "stinkyscape-018", family: "cosmos", name: "Imitated Instrumentality", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary",
    // Three minds vote: three voices of one rise and fall, then settle on the tonic.
    tune: { tonic: "Bb", mode: "minor", bpm: 106, prog: PROG.minor, melody: [...VOID.minds, ...VOID_AFTER.d] },
  },
  {
    card: "stinkyscape-112-1", family: "heist", name: "Paycheck", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // A roulette wheel: sixteenth notes spin up the chord and slow to a stop on the tonic, vibraphone ticking like the ball.
    tune: { tonic: "Eb", mode: "mixolydian", bpm: 124, prog: PROG.mixolydian, melody: [...HEIST.spin, ...HEIST_AFTER.d] },
  },
  {
    card: "stinkyscape-148-1", family: "cosmos", name: "Edge of the Universe", set: "Stinkyscape", type: "Spell", tags: ["Wincon", "Token"], rarity: "Mythic",
    // Walking off the map: the voice steps from the tonic to the fifth to the octave and just keeps going.
    tune: { tonic: "Gb", mode: "harmonic", bpm: 98, prog: PROG.harmonic, melody: [...VOID.edge, ...VOID_AFTER.b] },
  },
  {
    card: "stinkyscape-149", family: "heist", name: "Wildar", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary",
    // The share is rigged: the trumpet repeats its note, then does a double take and sidles off it.
    tune: { tonic: "D", mode: "minor", bpm: 108, prog: PROG.minor, melody: [...HEIST.doubleTake, ...HEIST_AFTER.a] },
  },
  {
    card: "stinkyscape-153", family: "heist", name: "Stimmycheck", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary",
    // Free money: the trumpet pockets note after note, brisk and pleased with itself, the bass swaggering in mixolydian.
    tune: { tonic: "Ab", mode: "mixolydian", bpm: 120, prog: PROG.mixolydian, melody: [...HEIST.pocket, ...HEIST_AFTER.b] },
  },
  {
    card: "stinkyscape-176", family: "cosmos", name: "Preemptive Strike", set: "Stinkyscape", type: "Spell", tags: [], rarity: "Legendary",
    // Fire first: three hard strikes on one note, and the answer falls.
    tune: { tonic: "D", mode: "phrygian", bpm: 110, prog: PROG.phrygian, melody: [...VOID.fire, ...VOID_AFTER.a] },
  },
  {
    card: "stinkyscape-t-narcor", family: "workshop", name: "Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource", "Token"], rarity: "Legendary",
    // Narcor dust drifting: a little repeated note stirred up and let fall.
    tune: { tonic: "D", mode: "lydian", bpm: 124, prog: PROG.lydian, melody: [...BENCH.dust, ...BENCH_AFTER.f] },
  },
  {
    card: "stinkyscape-t-red-narcor", family: "workshop", name: "Red Narcor", set: "Stinkyscape", type: "Spell", tags: ["Resource", "Token"], rarity: "Mythic",
    // Red Narcor: the same dust, hotter and faster, in Gb.
    tune: { tonic: "Gb", mode: "mixolydian", bpm: 136, prog: PROG.mixolydian, melody: [...BENCH.dust, ...BENCH_AFTER.b] },
  },
  {
    card: "stinkyscape-t-anomaly-found", family: "cosmos", name: "Anomaly Found!", set: "Stinkyscape", type: "Spell", tags: ["Token"], rarity: "Mythic",
    // The anomaly found you: the voice circles one note and cannot leave it.
    tune: { tonic: "E", mode: "harmonic", bpm: 100, prog: PROG.harmonic, melody: [...VOID.found, ...VOID_AFTER.e] },
  },
  {
    card: "traininggrounds-037", family: "hymn", name: "Seance", set: "Training Grounds", type: "Spell", tags: [], rarity: "Legendary",
    // The spirits answer: a voice calls from the dominant and the choir echoes it softly, high and far in the lydian light.
    tune: { tonic: "E", mode: "lydian", bpm: 98, prog: PROG.lydian, melody: [...HYMN.spirits, ...HYMN_AFTER.e] },
  },
  {
    card: "stinkyscapeplus-075-1", family: "workshop", name: "J-lease S-Space EX-plorer Pack", set: "Stinkyscape+", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // A second pack from the stars: the same spilling notes, higher and faster.
    tune: { tonic: "Db", mode: "major", bpm: 140, prog: PROG.major, melody: [...BENCH.foil, ...BENCH_AFTER.c] },
  },
  {
    card: "stinkyscapeplus-095", family: "heist", name: "JC Backed", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary",
    // A sponsor's bag changes hands: the trumpet carries the line low and quiet, the vibraphone winking on the handover.
    tune: { tonic: "E", mode: "dorian", bpm: 114, prog: PROG.dorian, melody: [...HEIST.bag, ...HEIST_AFTER.a] },
  },
  {
    card: "stinkyscapeplus-098", family: "workshop", name: "Doomed Ship", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Legendary",
    // Seated apart: a long note, then the others come in one at a time and sit down.
    tune: { tonic: "Bb", mode: "lydian", bpm: 120, prog: PROG.lydian, melody: [...BENCH.apart, ...BENCH_AFTER.e] },
  },
  {
    card: "stinkyscapeplus-155", family: "cosmos", name: "The Far Vagabond", set: "Stinkyscape+", type: "Spell", tags: [], rarity: "Mythic",
    // The whole map at once: the voice from the top, stepping down through every region.
    tune: { tonic: "A", mode: "phrygian", bpm: 98, prog: PROG.phrygian, melody: [...VOID.map, ...VOID_AFTER.f] },
  },
  {
    card: "felinorsvshumans-016", family: "hymn", name: "Travertine", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary",
    // Quarried hope: the choir cuts its notes out of one stone, a step at a time, and finds the way down to rest.
    tune: { tonic: "G", mode: "major", bpm: 104, prog: PROG.major, melody: [...HYMN.quarry, ...HYMN_AFTER.b] },
  },
  {
    card: "felinorsvshumans-016-1", family: "hymn", name: "Travertine Stack", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // The stack of Travertine: the same quarried hope, laid down in plain steps, Ab major and a little lower.
    tune: { tonic: "Ab", mode: "major", bpm: 102, prog: PROG.major, melody: [...HYMN.quarry, ...HYMN_AFTER.f] },
  },
  {
    card: "felinorsvshumans-031", family: "hymn", name: "Desperate Plea", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary",
    // The last prayer: one long held note, then the choir sinking by step onto the tonic.
    tune: { tonic: "C", mode: "mixolydian", bpm: 98, prog: PROG.mixolydian, melody: [...HYMN.prayer, ...HYMN_AFTER.a] },
  },
  {
    card: "felinorsvshumans-034", family: "workshop", name: "Half-True Craft a Card", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Mythic",
    // Half a craft: the climb stops short and lifts to the lydian fourth before it settles.
    tune: { tonic: "Eb", mode: "lydian", bpm: 126, prog: PROG.lydian, melody: [...BENCH.climb, ...BENCH_AFTER.e] },
  },
  {
    card: "felinorsvshumans-098-2", family: "cosmos", name: "Dream Portal", set: "Felinors vs Humans", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // Stepping through a portal: up, up and through, and out the other side.
    tune: { tonic: "Ab", mode: "minor", bpm: 108, prog: PROG.minor, melody: [...VOID.through, ...VOID_AFTER.c] },
  },
  {
    card: "felinorsvshumans-114", family: "heist", name: "Kethspiracy", set: "Felinors vs Humans", type: "Spell", tags: [], rarity: "Legendary",
    // A conspiracy pinned to the wall, the diagrams drawn: the trumpet tiptoes its tune, never leaving its own two notes.
    tune: { tonic: "C", mode: "minor", bpm: 110, prog: PROG.minor, melody: [...HEIST.tiptoe, ...HEIST_AFTER.c] },
  },
  {
    card: "stinkyscapeplusplus-041", family: "racket", name: "Coercive Compute Build Out", set: "Stinkyscape++", type: "Spell", tags: [], rarity: "Legendary",
    // A datacenter nobody approved, Claude's Datacenter itself, built by force: its racket's street band, the tonic hammered in like piles and the band stepping round the site.
    tune: { tonic: "E", mode: "minor", bpm: 132, prog: PROG.minor, melody: [[0, 0.5], [0, 0.5], [0, 0.5], [4, 0.5], [0, 0.5], [0, 0.5], [5, 1], [4, 1], [2, 0.5], [1, 0.5], [0, 2]] },
  },
  // ---- Vainglorious (#8012): themed by hand ----
  {
    card: "vainglorious-054-1", family: "hymn", name: "Harmony Note", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // Heals and armors the allies: the choir sings it plain and warm.
    tune: { tonic: "E", mode: "major", bpm: 100, prog: PROG.major, melody: [[0, 1], [2, 0.5], [4, 0.5], [5, 1], [4, 1], [2, 0.5], [4, 0.5], [2, 1], [0, 2]] },
  },
  {
    card: "vainglorious-054-2", family: "hymn", name: "Discord Note", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // Harmony's pair, striking every enemy: no tag names a family, so hymn, sung sour in phrygian.
    tune: { tonic: "C", mode: "phrygian", bpm: 108, prog: PROG.phrygian, melody: [[0, 0.5], [1, 0.5], [0, 0.5], [1, 0.5], [3, 1], [1, 1], [3, 1], [1, 0.5], [-1, 0.5], [0, 2]] },
  },
  {
    card: "vainglorious-080-3", family: "workshop", name: "Mechanic Break mk1", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Mythic",
    // The first gadget, built with one effect fixed at random: a small bench tune.
    tune: { tonic: "Db", mode: "major", bpm: 140, prog: PROG.major, melody: [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [4, 1], [7, 1], [4, 0.5], [2, 0.5], [4, 0.5], [0, 0.5], [2, 0.5], [-1, 0.5], [0, 1]] },
  },
  {
    card: "vainglorious-080-4", family: "workshop", name: "Mechanic Break mk2", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Mythic",
    // The second gadget: the bench tune made grander, in lydian.
    tune: { tonic: "Gb", mode: "lydian", bpm: 124, prog: PROG.lydian, melody: [[0, 0.5], [4, 0.5], [7, 0.5], [4, 0.5], [9, 1], [7, 1], [5, 1], [4, 0.5], [2, 0.5], [0, 2]] },
  },
  {
    card: "vainglorious-080-5", family: "workshop", name: "Mechanic Break mk3", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Mythic",
    // The third gadget, the finest: the music box runs up in sixteenths.
    tune: { tonic: "Ab", mode: "mixolydian", bpm: 132, prog: PROG.mixolydian, melody: [[0, 0.25], [2, 0.25], [4, 0.25], [7, 0.25], [9, 0.5], [7, 0.5], [11, 0.5], [9, 0.5], [7, 1], [9, 0.5], [7, 0.5], [4, 1], [2, 0.5], [0, 1.5]] },
  },
  {
    card: "vainglorious-215-1", family: "cosmos", name: "The First Winter", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // The first cold out of a dark sky: a long note sinking.
    tune: { tonic: "B", mode: "minor", bpm: 98, prog: PROG.minor, melody: [...VOID.frost, ...VOID_AFTER.a] },
  },
  {
    card: "vainglorious-215-2", family: "hymn", name: "The Second Winter", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // The long night sung through: the choir holds, steps, comes home.
    tune: { tonic: "D", mode: "mixolydian", bpm: 100, prog: PROG.mixolydian, melody: [...HYMN.night, ...HYMN_AFTER.b] },
  },
  {
    card: "vainglorious-215-3", family: "cosmos", name: "The Third Winter", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // The sky gone black: the tonic held, a step below, a step back.
    tune: { tonic: "A", mode: "harmonic", bpm: 96, prog: PROG.harmonic, melody: [...VOID.black, ...VOID_AFTER.e] },
  },
  {
    card: "vainglorious-215-4", family: "hymn", name: "Coldsnap", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // A sudden frost: two quick notes, then a held one cracking upward.
    tune: { tonic: "F", mode: "lydian", bpm: 104, prog: PROG.lydian, melody: [...HYMN.snap, ...HYMN_AFTER.f] },
  },
  {
    card: "vainglorious-215-5", family: "snare", name: "Permafrost", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // Ground frozen fast: the reed stuck on its note, never let go.
    tune: { tonic: "Db", mode: "harmonic", bpm: 112, prog: PROG.harmonic, melody: [[0, 1], [0, 1], [1, 0.5], [0, 0.5], [-1, 1], [3, 1.5], [2, 0.5], [1, 1], [0, 1]] },
  },
  // ---- Vainglorious (#8014) ----
  {
    card: "vainglorious-081", family: "cosmos", name: "The Mimicked Otherworld", set: "Vainglorious", type: "Spell", tags: ["Otherworldly"], rarity: "Mythic",
    // A being drawn out of another world: an octave leap, then down by thirds.
    tune: { tonic: "F", mode: "minor", bpm: 104, prog: PROG.minor, melody: [[0, 1.5], [7, 0.5], [4, 1], [3, 1], [5, 1], [2, 1], [0, 2]] },
  },
  {
    card: "vainglorious-082", family: "heist", name: "DC Glitch", set: "Vainglorious", type: "Spell", tags: [], rarity: "Legendary",
    // An exploit in the connection: the trumpet tiptoes, skips twice, lands.
    tune: { tonic: "E", mode: "minor", bpm: 113, prog: PROG.minor, melody: [[0, 0.5], [2, 0.5], [0, 0.5], [2, 0.5], [4, 1], [3, 0.5], [1, 0.5], [0, 1], [-1, 1], [0, 2]] },
  },
  {
    card: "vainglorious-095", family: "workshop", name: "Craft an Item", set: "Vainglorious", type: "Spell", tags: [], rarity: "Mythic",
    // Crafting at the bench (R5835002): a hammered figure, a lift, the finished piece.
    tune: { tonic: "Eb", mode: "lydian", bpm: 122, prog: PROG.lydian, melody: [[0, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [7, 1], [5, 1], [4, 0.5], [2, 0.5], [0, 3]] },
  },
  // #8015
  {
    card: "vainglorious-098", family: "racket", name: "ICE", set: "Vainglorious", type: "Spell", tags: [], rarity: "Legendary",
    // No tag names a family: racket, money for the pack pull.
    tune: { tonic: "A", mode: "mixolydian", bpm: 136, prog: PROG.mixolydian, melody: [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [7, 1], [5, 0.5], [4, 0.5], [2, 1], [4, 0.5], [0, 0.5], [-1, 1], [0, 1]] },
  },
  {
    card: "vainglorious-101", family: "racket", name: "VG Item Shop", set: "Vainglorious", type: "Spell", tags: [], rarity: "Legendary",
    // No tag names a family: racket, a night-market stall.
    tune: { tonic: "G", mode: "dorian", bpm: 128, prog: PROG.dorian, melody: [[0, 0.5], [0, 0.5], [2, 0.5], [0, 0.5], [3, 1], [4, 0.5], [3, 0.5], [2, 1], [0, 0.5], [2, 0.5], [-1, 0.5], [0, 1.5]] },
  },
  {
    card: "vainglorious-102", family: "workshop", name: "Jamazon Jrime", set: "Vainglorious", type: "Spell", tags: [], rarity: "Legendary",
    // No tag names a family: workshop, a parcel delivered.
    tune: { tonic: "E", mode: "lydian", bpm: 120, prog: PROG.lydian, melody: [[0, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [6, 1], [4, 0.5], [2, 0.5], [4, 1], [7, 0.5], [4, 0.5], [2, 1], [0, 1]] },
  },
  {
    card: "vainglorious-158", family: "cosmos", name: "Legendary Trace", set: "Vainglorious", type: "Spell", tags: ["Trace"], rarity: "Legendary",
    // Trace names no family: cosmos, a voice out of the dark.
    tune: { tonic: "Gb", mode: "minor", bpm: 100, prog: PROG.minor, melody: [[4, 1], [3, 0.5], [2, 0.5], [4, 1], [1, 1], [2, 0.5], [1, 0.5], [-1, 1], [0, 2]] },
  },
  {
    card: "vainglorious-159", family: "cosmos", name: "Mythic Trace", set: "Vainglorious", type: "Spell", tags: ["Trace"], rarity: "Mythic",
    // As Legendary Trace, climbing to the octave.
    tune: { tonic: "Gb", mode: "harmonic", bpm: 100, prog: PROG.harmonic, melody: [[0, 1], [2, 0.5], [4, 0.5], [7, 1], [6, 0.5], [4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]] },
  },
  // ---- #8016 Spells ----
  {
    card: "vainglorious-191-1", family: "cosmos", name: "Rupture Cascade", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // A rupture across the enemy board, fired from the dark: the void.
    tune: { tonic: "Eb", mode: "minor", bpm: 110, prog: PROG.minor, melody: [...VOID.edge, ...VOID_AFTER.e] },
  },
  {
    card: "vainglorious-191-2", family: "cosmos", name: "Halcyon Missiles", set: "Vainglorious", type: "Spell", tags: ["Token"], rarity: "Legendary",
    // Missiles striking random enemies: the void firing first.
    tune: { tonic: "A", mode: "harmonic", bpm: 118, prog: PROG.harmonic, melody: [...VOID.fire, ...VOID_AFTER.f] },
  },
  // ---- Vainglorious+ (#9663) ----
  {
    card: "vaingloriousplus-021", family: "heist", name: "Go Big or Go Home", set: "Vainglorious+", type: "Spell", tags: [], rarity: "Mythic",
    // A gambler at the wheel: the heist crew, each phrase betting a step higher.
    tune: { tonic: "Db", mode: "mixolydian", bpm: 126, melody: [[0, 0.5], [1, 0.5], [2, 1], [2, 0.5], [3, 0.5], [4, 1], [5, 0.5], [6, 0.5], [7, 1], [-1, 0.5], [0, 1.5]] },
  },
  {
    card: "vaingloriousplus-022", family: "cosmos", name: "The Otherworld's Champions", set: "Vainglorious+", type: "Spell", tags: ["Otherworldly"], rarity: "Legendary",
    // Three shapes stepping out of another sky.
    tune: { tonic: "E", mode: "lydian", bpm: 106, melody: [[0, 1], [4, 0.5], [3, 0.5], [6, 1], [4, 0.5], [7, 0.5], [6, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]] },
  },
  // ---- Tokens #9997 gave a rarity: the heist family, as DC Glitch ----
  {
    card: "classic-t-glitch", family: "heist", name: "Glitch", set: "Classic", type: "Spell", tags: ["Token"], rarity: "Mythic",
    // A rigged machine: the trumpet sticks on one high note, stutters down in jumps and drops through the floor.
    tune: { tonic: "Gb", mode: "phrygian", bpm: 122, prog: PROG.phrygian, melody: [[7, 0.25], [7, 0.25], [7, 0.25], [3, 0.25], [5, 0.5], [1, 0.5], [6, 0.25], [2, 0.25], [4, 0.5], [-2, 1], [4, 0.25], [-1, 0.25], [4, 0.5], [2, 0.5], [6, 0.5], [0, 2]] },
  },
];
