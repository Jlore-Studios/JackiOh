// The Field Spells' card intros (R1352, R5827000, R5835004, R5835005).
// ../README.md says who owns this file. Each row files a Field Spell under the family of the place it
// makes: sanctum for a refuge, racket for a scheme or a shop (issue #5835).

/** Each mode's cadence over two bars: the tonic, then the dominant (or its mode's own) home. */
const PROG = {
  major: ["I", ["V", "I"]],
  dorian: ["i", ["IV", "i"]],
  lydian: ["I", ["II", "I"]],
  mixolydian: ["I", ["VII", "I"]],
  minor: ["i", ["V+", "i"]],
  phrygian: ["i", ["II", "i"]],
  harmonic: ["i", ["V", "i"]],
};

/** The sanctum family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const REFUGE = {
  grades: [[0, 0.5], [1, 0.5], [2, 0.5], [3, 0.5], [4, 0.5], [5, 0.5], [6, 0.5], [7, 0.5]],
  pocket: [[4, 1.5], [2, 0.5], [0, 1], [2, 1]],
  wind: [[0, 1], [2, 1], [4, 2]],
  inward: [[2, 2], [1, 1], [2, 1]],
  twice: [[0, 1], [2, 1], [0, 1], [2, 1]],
  wells: [[4, 1], [2, 1], [0, 2]],
  tree: [[0, 1], [2, 0.5], [4, 0.5], [5, 1], [7, 1]],
  whisper: [[4, 0.5], [5, 0.5], [4, 1], [2, 0.5], [4, 0.5], [2, 1]],
  unfinished: [[0, 2], [2, 1], [4, 1]],
  mastery: [[0, 0.5], [2, 0.5], [4, 1], [2, 0.5], [4, 0.5], [7, 1]],
  snowfall: [[7, 2], [5, 1], [4, 1]],
};
const REFUGE_AFTER = {
  a: [[2, 1], [1, 1], [0, 2]],
  b: [[4, 1], [2, 1], [1, 1], [0, 1]],
  c: [[5, 1], [4, 1], [2, 0.5], [1, 0.5], [0, 1]],
  d: [[2, 2], [4, 0.5], [2, 0.5], [0, 1]],
  e: [[4, 1], [5, 0.5], [4, 0.5], [2, 1], [0, 1]],
  f: [[7, 1], [4, 1], [2, 1], [0, 1]],
  g: [[1, 1], [2, 0.5], [1, 0.5], [0, 2]],
  h: [[9, 1], [7, 1], [4, 1], [7, 1]],
};

/** The racket family's openings and closings: a bar of 4/4 each, the closing one landing on the tonic. */
const HUSTLE = {
  hum: [[0, 0.25], [0, 0.25], [0, 0.5], [0, 0.25], [0, 0.25], [0, 0.5], [2, 1], [0, 1]],
  vault: [[0, 0.5], [4, 0.5], [0, 0.5], [4, 0.5], [2, 1], [4, 1]],
  entry: [[0, 1], [2, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [5, 1]],
  coin: [[7, 0.25], [7, 0.25], [4, 0.5], [2, 1], [0, 0.5], [2, 0.5], [0, 1]],
  empty: [[4, 0.5], [2, 0.5], [0, 0.5], [-1, 0.5], [-3, 1], [0, 1]],
  count: [[0, 0.5], [1, 0.5], [2, 0.5], [1, 0.5], [2, 0.5], [3, 0.5], [2, 1]],
  worry: [[4, 0.75], [2, 0.25], [4, 0.75], [2, 0.25], [4, 1], [2, 1]],
  waste: [[7, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [0, 0.5], [-1, 0.5], [0, 1]],
  wobble: [[0, 0.5], [2, 0.5], [0, 0.5], [-2, 0.5], [0, 1], [2, 1]],
  article: [[0, 0.5], [0, 0.5], [4, 1], [0, 0.5], [2, 0.5], [4, 1]],
  bite: [[0, 0.25], [2, 0.25], [4, 0.5], [0, 0.25], [2, 0.25], [4, 0.5], [5, 1], [4, 1]],
  hammer: [[0, 0.5], [0, 0.5], [2, 0.5], [0, 0.5], [4, 1], [2, 1]],
  shovel: [[0, 1], [-2, 0.5], [0, 0.5], [-3, 1], [-2, 1]],
  cane: [[4, 0.5], [3, 0.5], [2, 0.5], [4, 0.5], [3, 0.5], [1, 0.5], [2, 0.5], [0, 0.5]],
  interrupt: [[0, 1], [2, 0.5], [4, 0.25], [2, 0.25], [0, 0.5], [4, 0.5], [7, 1]],
  ladder: [[0, 0.5], [1, 0.5], [2, 0.5], [1, 0.5], [3, 0.5], [2, 0.5], [4, 1]],
  stack: [[0, 0.5], [0, 0.5], [0, 0.5], [0, 0.5], [0, 0.5], [4, 1.5]],
  boost: [[0, 1], [4, 0.5], [2, 0.5], [7, 1], [5, 1]],
  lobby: [[2, 0.5], [2, 0.5], [2, 0.5], [2, 0.5], [4, 0.5], [5, 0.5], [7, 1]],
};
const HUSTLE_AFTER = {
  a: [[2, 0.5], [1, 0.5], [-1, 0.5], [0, 0.5], [0, 2]],
  b: [[4, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [0, 2]],
  c: [[7, 0.5], [4, 0.5], [2, 0.5], [0, 0.5], [-1, 0.5], [0, 1.5]],
  d: [[2, 1], [4, 0.5], [2, 0.5], [0, 2]],
  e: [[5, 0.5], [4, 0.5], [2, 0.5], [4, 0.5], [0, 2]],
  f: [[2, 0.25], [0, 0.25], [-1, 0.5], [0, 0.5], [2, 0.5], [0, 2]],
  g: [[4, 1], [2, 0.5], [0, 0.5], [-1, 1], [0, 1]],
  h: [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [0, 2]],
};

export const CARDS = [
  {
    card: "core-093", family: "sanctum", name: "Combo-Index", set: "Core", type: "Field Spell", tags: [], rarity: "Legendary",
    // The grades climb from E to S: the flute walks the whole scale up to the octave, and the choir answers it.
    tune: { tonic: "E", mode: "major", bpm: 108, prog: PROG.major, melody: [...REFUGE.grades, ...REFUGE_AFTER.h] },
  },
  {
    card: "classic-007", family: "sanctum", name: "InfiniScepter", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary",
    // A spell kept in a pocket: the flute holds its note, tucks it away and takes it out again.
    tune: { tonic: "C", mode: "dorian", bpm: 104, prog: PROG.dorian, melody: [...REFUGE.pocket, ...REFUGE_AFTER.a] },
  },
  {
    card: "classic-028", family: "sanctum", name: "Second Wind", set: "Classic", type: "Field Spell", tags: [], rarity: "Legendary",
    // The old things looking good again: a plain rising line that comes home by step.
    tune: { tonic: "Bb", mode: "major", bpm: 100, prog: PROG.major, melody: [...REFUGE.wind, ...REFUGE_AFTER.b] },
  },
  {
    card: "classicplus-078", family: "racket", name: "Claude's Datacenter", set: "Classic+", type: "Field Spell", tags: [], rarity: "Legendary",
    // The servers hum: one note repeated like fans, the band stepping in time.
    tune: { tonic: "C", mode: "dorian", bpm: 126, prog: PROG.dorian, melody: [...HUSTLE.hum, ...HUSTLE_AFTER.b] },
  },
  {
    card: "meditative-007", family: "sanctum", name: "Introspection", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // Introspection: the flute turns inward on itself and comes back to rest.
    tune: { tonic: "D", mode: "dorian", bpm: 102, prog: PROG.dorian, melody: [...REFUGE.inward, ...REFUGE_AFTER.d] },
  },
  {
    card: "meditative-011", family: "sanctum", name: "Double Header", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // Two games for one ticket: the same two notes, twice, and the stub kept.
    tune: { tonic: "F", mode: "major", bpm: 106, prog: PROG.major, melody: [...REFUGE.twice, ...REFUGE_AFTER.e] },
  },
  {
    card: "meditative-026", family: "sanctum", name: "Alternate Fate", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // The wells run dry, then appear: a falling line that stops on the tonic and holds.
    tune: { tonic: "A", mode: "lydian", bpm: 98, prog: PROG.lydian, melody: [...REFUGE.wells, ...REFUGE_AFTER.g] },
  },
  {
    card: "meditative-063", family: "racket", name: "Skull of J'Nari", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // A skull that keeps interrupting: the line breaks off, starts again, talks over itself.
    tune: { tonic: "C", mode: "mixolydian", bpm: 128, prog: PROG.mixolydian, melody: [...HUSTLE.interrupt, ...HUSTLE_AFTER.c] },
  },
  {
    card: "meditative-071", family: "racket", name: "Pareto Optimality", set: "Meditative", type: "Field Spell", tags: [], rarity: "Mythic",
    // The Cane's crack before the cadence: a study in four notes against five.
    tune: { tonic: "F", mode: "minor", bpm: 144, prog: PROG.minor, melody: [...HUSTLE.cane, ...HUSTLE_AFTER.h] },
  },
  {
    card: "meditative-075", family: "sanctum", name: "Ever Growing Tree", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // The tree grows by taking in what it meets: the line adds a step and then another, up to the octave.
    tune: { tonic: "G", mode: "lydian", bpm: 104, prog: PROG.lydian, melody: [...REFUGE.tree, ...REFUGE_AFTER.f] },
  },
  {
    card: "meditative-080", family: "sanctum", name: "Aluneth", set: "Meditative", type: "Field Spell", tags: [], rarity: "Legendary",
    // The books whisper back: the flute murmurs on two close notes, then answers itself.
    tune: { tonic: "Eb", mode: "dorian", bpm: 100, prog: PROG.dorian, melody: [...REFUGE.whisper, ...REFUGE_AFTER.c] },
  },
  {
    card: "stinkyscape-007", family: "racket", name: "The Greatest Heist", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary",
    // Empty the vault: the clarinet pours down the scale and out the door.
    tune: { tonic: "Ab", mode: "dorian", bpm: 134, prog: PROG.dorian, melody: [...HUSTLE.empty, ...HUSTLE_AFTER.c] },
  },
  {
    card: "stinkyscape-018-1", family: "racket", name: "MELCHIOR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // She counts the board: stepwise numbers, one after another.
    tune: { tonic: "E", mode: "mixolydian", bpm: 120, prog: PROG.mixolydian, melody: [...HUSTLE.count, ...HUSTLE_AFTER.e] },
  },
  {
    card: "stinkyscape-018-2", family: "racket", name: "BALTHASAR", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // She worries aloud: a note, a nervous step back, a note again.
    tune: { tonic: "G", mode: "dorian", bpm: 118, prog: PROG.dorian, melody: [...HUSTLE.worry, ...HUSTLE_AFTER.g] },
  },
  {
    card: "stinkyscape-018-3", family: "racket", name: "CASPER", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // She hates waste: everything spent, down to the last note.
    tune: { tonic: "B", mode: "minor", bpm: 128, prog: PROG.minor, melody: [...HUSTLE.waste, ...HUSTLE_AFTER.f] },
  },
  {
    card: "stinkyscape-039", family: "racket", name: "The Narcor Project", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary",
    // The vault: two notes back and forth like a pacing guard.
    tune: { tonic: "F", mode: "minor", bpm: 124, prog: PROG.minor, melody: [...HUSTLE.vault, ...HUSTLE_AFTER.f] },
  },
  {
    card: "stinkyscape-112", family: "racket", name: "Job Application", set: "Stinkyscape", type: "Field Spell", tags: ["Quest"], rarity: "Legendary",
    // An entry-level job: the clarinet climbs hopefully a rung at a time and the tuba tells it to sit down.
    tune: { tonic: "Bb", mode: "mixolydian", bpm: 130, prog: PROG.mixolydian, melody: [...HUSTLE.entry, ...HUSTLE_AFTER.d] },
  },
  {
    card: "stinkyscape-147-2", family: "racket", name: "Wardrum Blob", set: "Stinkyscape", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // It hums and wobbles and plays a little better than you.
    tune: { tonic: "A", mode: "dorian", bpm: 122, prog: PROG.dorian, melody: [...HUSTLE.wobble, ...HUSTLE_AFTER.h] },
  },
  {
    card: "stinkyscape-152", family: "sanctum", name: "Sanctum", set: "Stinkyscape", type: "Field Spell", tags: [], rarity: "Legendary",
    // Nothing in here is ever finished: a long tonic left open, then a gentle close that never quite closes.
    tune: { tonic: "B", mode: "major", bpm: 102, prog: PROG.major, melody: [...REFUGE.unfinished, ...REFUGE_AFTER.b] },
  },
  {
    card: "stinkyscapeplus-061-1", family: "racket", name: "Shawarma Law", set: "Stinkyscape+", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // Article one, no one leaves hungry: a stamped rhythm, the accordion setting the table.
    tune: { tonic: "Eb", mode: "mixolydian", bpm: 136, prog: PROG.mixolydian, melody: [...HUSTLE.article, ...HUSTLE_AFTER.d] },
  },
  {
    card: "felinorsvshumans-050", family: "racket", name: "Field Kit", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary",
    // The kit that bites: quick notes snap at the heels of each phrase.
    tune: { tonic: "F", mode: "mixolydian", bpm: 140, prog: PROG.mixolydian, melody: [...HUSTLE.bite, ...HUSTLE_AFTER.b] },
  },
  {
    card: "felinorsvshumans-060-1", family: "racket", name: "Tools of Creation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // A hammer, a chisel and an idea: three strikes and the tune is shaped.
    tune: { tonic: "D", mode: "dorian", bpm: 130, prog: PROG.dorian, melody: [...HUSTLE.hammer, ...HUSTLE_AFTER.a] },
  },
  {
    card: "felinorsvshumans-060-2", family: "racket", name: "Tools of Cremation", set: "Felinors vs Humans", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // A shovel, a torch, an urn: the tune dug down, burned, put away.
    tune: { tonic: "Gb", mode: "minor", bpm: 132, prog: PROG.minor, melody: [...HUSTLE.shovel, ...HUSTLE_AFTER.g] },
  },
  {
    card: "felinorsvshumans-115", family: "racket", name: "Chaos Vending Machine", set: "Felinors vs Humans", type: "Field Spell", tags: [], rarity: "Legendary",
    // Insert coin: two high notes drop in and the machine jerks into motion.
    tune: { tonic: "D", mode: "mixolydian", bpm: 138, prog: PROG.mixolydian, melody: [...HUSTLE.coin, ...HUSTLE_AFTER.a] },
  },
  // ---- Vainglorious (#8014) ----
  {
    card: "vainglorious-081-1", family: "sanctum", name: "Mimicked Frost Lich", set: "Vainglorious", type: "Field Spell", tags: ["Other-Origins", "Token"], rarity: "Mythic",
    // A lich's frozen keep: the flute climbs in thirds and settles back.
    tune: { tonic: "G", mode: "lydian", bpm: 100, prog: PROG.lydian, melody: [[0, 1], [2, 1], [4, 1], [6, 1], [4, 2], [2, 1], [0, 1]] },
  },
  {
    card: "vainglorious-081-3", family: "snare", name: "Mimicked Shadowreaper", set: "Vainglorious", type: "Field Spell", tags: ["Other-Origins", "Token"], rarity: "Mythic",
    // A reaper out of the shadows: two stabs and a fall.
    tune: { tonic: "Db", mode: "harmonic", bpm: 108, prog: PROG.harmonic, melody: [[0, 0.5], [1, 0.5], [0, 0.5], [1, 0.5], [4, 1], [2, 1], [1, 1], [0, 1], [-1, 1], [0, 1]] },
  },
  {
    card: "vainglorious-081-4", family: "cosmos", name: "Mimicked The Hollow", set: "Vainglorious", type: "Field Spell", tags: ["Other-Origins", "Token"], rarity: "Mythic",
    // An empty place: the voice sinks below the tonic into the void.
    tune: { tonic: "A", mode: "phrygian", bpm: 100, prog: PROG.phrygian, melody: [[0, 2], [-1, 1], [0, 1], [-2, 2], [-1, 1], [0, 1]] },
  },
  {
    card: "vainglorious-081-5", family: "snare", name: "Mimicked Bloodreaver", set: "Vainglorious", type: "Field Spell", tags: ["Other-Origins", "Token"], rarity: "Mythic",
    // Raises the dead: three beats on the tonic, a rise, a drop.
    tune: { tonic: "G", mode: "harmonic", bpm: 118, prog: PROG.harmonic, melody: [[0, 1], [0, 1], [0, 1], [3, 0.5], [4, 0.5], [3, 1], [1, 1], [0, 2]] },
  },
  {
    card: "vainglorious-209", family: "racket", name: "Skill Based Match Making", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Legendary",
    // A rigged ladder: the line climbs a rung, slips one, climbs again.
    tune: { tonic: "Bb", mode: "dorian", bpm: 130, prog: PROG.dorian, melody: [...HUSTLE.ladder, ...HUSTLE_AFTER.f] },
  },
  {
    card: "vainglorious-210", family: "sanctum", name: "Unit Mastery", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Legendary",
    // Each rank earned and kept: the flute climbs and holds the top.
    tune: { tonic: "A", mode: "lydian", bpm: 108, prog: PROG.lydian, melody: [...REFUGE.mastery, ...REFUGE_AFTER.c] },
  },
  {
    card: "vainglorious-211", family: "racket", name: "Unbalanced 5-Stack", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Legendary",
    // Five in the queue as one: five hits on one note, then the leap.
    tune: { tonic: "G", mode: "minor", bpm: 140, prog: PROG.minor, melody: [...HUSTLE.stack, ...HUSTLE_AFTER.e] },
  },
  {
    card: "vainglorious-212", family: "racket", name: "Boosting Session", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Legendary",
    // A bought climb: the tune carried up in leaps it never earned.
    tune: { tonic: "Ab", mode: "mixolydian", bpm: 136, prog: PROG.mixolydian, melody: [...HUSTLE.boost, ...HUSTLE_AFTER.d] },
  },
  {
    card: "vainglorious-213", family: "racket", name: "Ranked Lobby", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Mythic",
    // The queue: one note waiting, then the match pops.
    tune: { tonic: "Gb", mode: "minor", bpm: 122, prog: PROG.minor, melody: [...HUSTLE.lobby, ...HUSTLE_AFTER.h] },
  },
  {
    card: "vainglorious-215-7", family: "sanctum", name: "Fimbulwinter", set: "Vainglorious", type: "Field Spell", tags: ["Token"], rarity: "Legendary",
    // The great winter settles: a high note falling slow, like snow.
    tune: { tonic: "E", mode: "dorian", bpm: 100, prog: PROG.dorian, melody: [...REFUGE.snowfall, ...REFUGE_AFTER.a] },
  },
  // #8015
  {
    card: "vainglorious-097-2", family: "racket", name: "Mimicked Deathstalker", set: "Vainglorious", type: "Field Spell", tags: ["Token", "Other-Origins"], rarity: "Mythic",
    // Token names no family: racket, two Humans fused into one card.
    tune: { tonic: "C", mode: "major", bpm: 132, prog: PROG.major, melody: [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [4, 1], [7, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [0, 0.5], [2, 0.5], [0, 2]] },
  },
  // ---- #8016 Field Spell ----
  {
    card: "vainglorious-196", family: "racket", name: "Certified Throwcon", set: "Vainglorious", type: "Field Spell", tags: [], rarity: "Legendary",
    // A contraption shop playing Units as Scout Traps: the machine shop.
    tune: { tonic: "G", mode: "mixolydian", bpm: 134, prog: PROG.mixolydian, melody: [...HUSTLE.vault, ...HUSTLE_AFTER.c] },
  },
];
