// The human family's card intros (R1352, R5827000, R5831000).
// ../README.md says who owns this file.
import { GM, MOTIF_CELL, line } from "../../compose.mjs";
import { THEME_MOTIF } from "../gestures.mjs";

export const CARDS = [
  // ---- Core ----
  {
    card: "core-052", family: "human", sub: "jester", name: "Silly Silas", set: "Core", type: "Unit", tags: ["Human"], rarity: "Legendary",
    // A comic turn: bassoon over an oom-pah tuba, a trill and a pratfall to the low fifth before it lands.
    tune: {
      palette: { lead: GM.bassoon, second: GM.pizz, bass: GM.tuba, color: GM.xylophone, style: "carnival", center: 58 },
      tonic: "F", mode: "major", bpm: 126, prog: ["I", ["V", "I"]],
      melody: [...MOTIF_CELL, [4, 0.25], [3, 0.25], [4, 0.25], [3, 0.25], [2, 0.5], [-3, 0.5], [0, 2]],
    },
  },
  {
    card: "core-092", family: "human", sub: "rogue", name: "Felinor Fiender", set: "Core", type: "Unit", tags: ["Human"], rarity: "Legendary",
    // A prowl in pizzicato, a clarinet stacked a third above it (Stack).
    tune: {
      palette: { lead: GM.pizz, second: GM.strings, bass: GM.pizz, color: GM.glock, style: "pizz", center: 67, extra: GM.clarinet },
      tonic: "D", mode: "dorian", bpm: 116, prog: ["i", ["IV", "i"]],
      melody: [...THEME_MOTIF, [3, 0.75], [2, 0.25], [1, 0.5], [-1, 0.5], [0, 2]],
      extra: (sec, s) => line(sec, { ch: 7, notes: s.melody.map(([d, b]) => [d + 2, b]), octave: s.leadOctave, vel: 58 }),
    },
  },
  // ---- Stinkyscape (R1883000): derived, its families the set's own where its tags name one ----
  { card: "stinkyscape-006", family: "human", sub: "knight", name: "Tylannt", set: "Stinkyscape", type: "Unit", tags: ["Acclaimed",  "Human"], rarity: "Mythic" },
  { card: "stinkyscape-026", family: "human", sub: "peasant", name: "ZolarKeth", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-037", family: "human", sub: "rogue", name: "Kwzka", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-088", family: "human", sub: "jester", name: "Siva 2", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-109", family: "human", sub: "rogue", name: "xxFreshJack", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  // iKwzki, a cracked gamer at the top of the ladder: the knight's heraldic brass over timpani, a champion's fanfare, calm and cocky (the rogue is FreshJack's).
  { card: "stinkyscape-110", family: "human", sub: "knight", name: "iKwzki", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  { card: "stinkyscape-111", family: "human", sub: "rogue", name: "Shockwave447", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Mythic" },
  { card: "stinkyscape-115", family: "human", sub: "rogue", name: "Scornboi", set: "Stinkyscape", type: "Unit", tags: ["Human",  "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscape-137", family: "human", sub: "knight", name: "Starfleet Commander", set: "Stinkyscape", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "stinkyscape-147", family: "human", sub: "scholar", name: "IN33DH3", set: "Stinkyscape", type: "Unit", tags: ["Catalyst",  "Human"], rarity: "Legendary" },
  { card: "stinkyscape-147-1", family: "human", sub: "scholar", name: "IN33DH3 Prime", set: "Stinkyscape", type: "Unit", tags: ["Prime",  "Human",  "Token"], rarity: "Legendary" },
  // ---- Training Grounds (R2202001): derived, held with the set (R1420) ----
  { card: "traininggrounds-038", family: "human", sub: "peasant", name: "Tutorial Master", set: "Training Grounds", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  // ---- Stinkyscape+ (R3572000) ----
  { card: "stinkyscapeplus-005", family: "human", sub: "jester", name: "Dingleberry Droat", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscapeplus-033", family: "human", sub: "knight", name: "True Conservative", set: "Stinkyscape+", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  // Issue #5691: patched Epic to Legendary, its Shawarma Law printed so with it.
  { card: "stinkyscapeplus-061", family: "human", sub: "jester", name: "Jayaad", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Legendary" },
  { card: "stinkyscapeplus-075", family: "human", sub: "scholar", name: "J-lease S-Space EX-plorer", set: "Stinkyscape+", type: "Unit", tags: ["Human", "Swarm"], rarity: "Legendary" },
  // ---- Felinors vs Humans (R5222001): derived, owed by the release that ships the set (R1420) ----
  { card: "felinorsvshumans-002", family: "human", sub: "scholar", name: "M.O.T.H.E.R", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-040", family: "human", sub: "peasant", name: "Travel Master Drungar", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-060", family: "human", sub: "peasant", name: "Toolmaster Luna", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-074", family: "human", sub: "jester", name: "Yile, Acceleration Supremist", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Catalyst", "Acclaimed"], rarity: "Mythic" },
  { card: "felinorsvshumans-074-1", family: "human", sub: "jester", name: "Yile, Acceleration Supremist Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Prime", "Acclaimed", "Token"], rarity: "Mythic" },
  { card: "felinorsvshumans-075", family: "human", sub: "rogue", name: "Illinois Jones", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-078", family: "human", sub: "knight", name: "Human Harbinger", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Catalyst"], rarity: "Legendary" },
  { card: "felinorsvshumans-078-1", family: "human", sub: "knight", name: "Human Harbinger Prime", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Prime", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-079", family: "human", sub: "scholar", name: "Post Human Aesthetist", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Mythic" },
  { card: "felinorsvshumans-100-2", family: "human", sub: "scholar", name: "Human Golem", set: "Felinors vs Humans", type: "Unit", tags: ["Human", "Golem", "Token"], rarity: "Legendary" },
  { card: "felinorsvshumans-109", family: "human", sub: "peasant", name: "Keymaster Kalabaster", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  { card: "felinorsvshumans-110", family: "human", sub: "knight", name: "Lord Jakrov", set: "Felinors vs Humans", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  // ---- Rows #5834 filed under this family: Units no tag gave a family, themed by hand (R5834000) ----
  // Tagged Human: a trickster who conjures two Units and hides which one is Fragile, the jester's oom-pah.
  { card: "felinorsvshumans-046", family: "human", sub: "jester", name: "Manifestor", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  // Tagged Human: a sage who copies every Spell cast into its deck, the scholar's chamber strings.
  { card: "felinorsvshumans-099", family: "human", sub: "scholar", name: "Jlorewalker Cho", set: "Felinors vs Humans", type: "Unit", tags: [], rarity: "Legendary" },
  // ---- Vainglorious (#8012): derived ----
  // Tagged Human, a bard of Notes: the scholar's chamber strings.
  { card: "vainglorious-054", family: "human", sub: "scholar", name: "Viola", set: "Vainglorious", type: "Unit", tags: ["Human", "Heroic"], rarity: "Legendary" },
  // Tagged Human, as Felinors vs Humans' Yile: the jester's oom-pah, kept for the chain.
  { card: "vainglorious-080", family: "human", sub: "jester", name: "Yile, Mechanical Anomaly", set: "Vainglorious", type: "Unit", tags: ["Human", "Acclaimed", "Catalyst"], rarity: "Mythic" },
  { card: "vainglorious-080-1", family: "human", sub: "jester", name: "Yile, Mechanical Anomaly Prime", set: "Vainglorious", type: "Unit", tags: ["Human", "Acclaimed", "Prime", "Token"], rarity: "Mythic" },
  { card: "vainglorious-080-2", family: "human", sub: "jester", name: "Yile, Mechanical Anomaly Prime Prime", set: "Vainglorious", type: "Unit", tags: ["Human", "Acclaimed", "Prime", "Token"], rarity: "Mythic" },
  // ---- #8016 ----
  // A jumping skirmisher: the rogue's tango.
  { card: "vainglorious-162", family: "human", sub: "rogue", name: "Joule", set: "Vainglorious", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  // ---- Vainglorious (#8011): derived ----
  // Tagged Human, a stargazer who calls stars down on the field: the scholar's chamber strings.
  { card: "vainglorious-018", family: "human", sub: "scholar", name: "Celeste", set: "Vainglorious", type: "Unit", tags: ["Human"], rarity: "Legendary" },
  // Tagged Human, an Acclaimed lure who baits the enemy with a Grumpjaw: the rogue's sneak, as Kwzka's.
  { card: "vainglorious-036", family: "human", sub: "rogue", name: "Tanyay", set: "Vainglorious", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Legendary" },
  // #8015
  // Tagged Human: peasant sub-style.
  { card: "vainglorious-133", family: "human", sub: "peasant", name: "Disenchant Button", set: "Vainglorious", type: "Spell", tags: ["Human"], rarity: "Legendary" },
  // ---- Vainglorious+ (#9663) ----
  {
    // A racer who waves before he goes: a rogue, quick and pleased with himself.
    card: "vaingloriousplus-005", family: "human", sub: "rogue", name: "Mr. Vamos", set: "Vainglorious+", type: "Unit", tags: ["Human"], rarity: "Legendary",
    tune: { tonic: "E", mode: "mixolydian", bpm: 126 },
  },
  {
    // A calm hunter of slow poisons: a scholar, unhurried and in the minor.
    card: "vaingloriousplus-011", family: "human", sub: "scholar", name: "Jafka", set: "Vainglorious+", type: "Unit", tags: ["Human", "Heroic"], rarity: "Legendary",
    tune: { tonic: "Ab", mode: "minor", bpm: 98 },
  },
  {
    // An explorer back on old ground: a scholar with a map, setting out.
    card: "vaingloriousplus-014", family: "human", sub: "scholar", name: "J-lease V-Vain EX-plorer", set: "Vainglorious+", type: "Unit", tags: ["Human"], rarity: "Legendary",
    tune: { tonic: "F", mode: "dorian", bpm: 108 },
  },
];
