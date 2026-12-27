// The cn family's card intros (R1352, R5827000, R5833001).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Meditative ----
  { card: "meditative-039-4", family: "cn", name: "Red Jade", set: "Meditative", type: "Spell", tags: ["CN", "Token"], rarity: "Mythic" },
  { card: "meditative-039-5", family: "cn", name: "Jade Beauty", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Mythic" },
  {
    card: "meditative-040", family: "cn", name: "Feng Shui", set: "Meditative", type: "Field Spell", tags: ["CN"], rarity: "Legendary",
    // The five elements: the motif and its answer on the pentatonic's five tones, one per element (水, 木, 火, 金, 土).
    tune: {
      tonic: "G", bpm: 104, prog: ["I", ["V", "I"]],
      melody: [[0, 0.5], [1, 0.5], [4, 1.5], [2, 0.5], [1, 0.5], [0, 0.5], [5, 0.5], [4, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    },
  },
  {
    card: "meditative-042", family: "cn", name: "CN Flea Market", set: "Meditative", type: "Spell", tags: ["CN"], rarity: "Legendary",
    // A night market at its own quick tempo.
    tune: { bpm: 124 },
  },
  { card: "meditative-045", family: "cn", name: "Knowledge Breaker", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Catalyst"], rarity: "Legendary" },
  { card: "meditative-045-1", family: "cn", name: "Knowledge Breaker Prime", set: "Meditative", type: "Unit", tags: ["CN", "KY", "Prime", "Token"], rarity: "Legendary" },
  {
    card: "meditative-047", family: "cn", name: "饕餮", set: "Meditative", type: "Unit", tags: ["CN"], rarity: "Legendary",
    // The glutton of the old bronzes wakes, in C at its own slow tempo.
    tune: { tonic: "C", bpm: 100 },
  },
  {
    card: "meditative-049", family: "cn", name: "YileGPT", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed"], rarity: "Mythic",
    // Its theme's leash, in E at its own tempo.
    tune: { tonic: "E", bpm: 120 },
  },
  {
    card: "meditative-049-1", family: "cn", name: "YileGPT Prime", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // Off the leash, faster, in E.
    tune: { tonic: "E", bpm: 140 },
  },
  { card: "meditative-049-2", family: "cn", name: "Yile's Virus", set: "Meditative", type: "Unit", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic" },
  {
    card: "meditative-049-3", family: "cn", name: "AI Girlfriend", set: "Meditative", type: "Field Spell", tags: ["CN", "Acclaimed", "Token"], rarity: "Mythic",
    // A soft voice at its own slow tempo.
    tune: { bpm: 100 },
  },
  { card: "meditative-071-1", family: "cn", name: "The Cane", set: "Meditative", type: "Field Spell", tags: ["CN", "Token"], rarity: "Mythic" },
  { card: "meditative-087", family: "cn", name: "Tatches the Totem", set: "Meditative", type: "Unit", tags: ["Human", "Felinor", "KY", "CN", "Jlockeed"], rarity: "Legendary" },
  { card: "meditative-095-1", family: "cn", name: "CN Golem", set: "Meditative", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  // ---- Stinkyscape++ (#5689): derived ----
  { card: "stinkyscapeplusplus-042", family: "cn", name: "5 Year Plan", set: "Stinkyscape++", type: "Spell", tags: ["CN", "Quickdraw"], rarity: "Legendary" },
  // ---- Vainglorious (#8011): derived ----
  // Tagged CN: a League of Losers lineup, the CN tag deciding over the anthem family's esports band.
  { card: "vainglorious-004", family: "cn", name: "Mobile Losers", set: "Vainglorious", type: "Spell", tags: ["CN"], rarity: "Legendary" },
  { card: "vainglorious-004-1", family: "cn", name: "Top Mobile Loser", set: "Vainglorious", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  { card: "vainglorious-004-2", family: "cn", name: "Jungle Mobile Loser", set: "Vainglorious", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  { card: "vainglorious-004-3", family: "cn", name: "Mid Mobile Loser", set: "Vainglorious", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  { card: "vainglorious-004-4", family: "cn", name: "Support Mobile Loser", set: "Vainglorious", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  { card: "vainglorious-004-5", family: "cn", name: "Bot Mobile Loser", set: "Vainglorious", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary" },
  // ---- Vainglorious+ (#9663) ----
  {
    // The sixth of the Mobile Losers' lineup, playing the river.
    card: "vaingloriousplus-004-2", family: "cn", name: "River Mobile Loser", set: "Vainglorious+", type: "Unit", tags: ["CN", "Token"], rarity: "Legendary",
    tune: { tonic: "E", mode: "major", bpm: 111 },
  },
];
