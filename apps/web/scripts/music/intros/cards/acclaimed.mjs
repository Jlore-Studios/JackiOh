// The acclaimed family's card intros (R1352, R5827000).
// ../README.md says who owns this file.

export const CARDS = [
  // ---- Classic ----
  {
    card: "classic-080", family: "acclaimed", name: "BOOM! Big Max", set: "Classic", type: "Unit", tags: ["Acclaimed"], rarity: "Legendary",
    tune: { tonic: "D", mode: "major", bpm: 120 },
  },
  // ---- Stinkyscape++ (#5689): a Spell no tag gave a family, themed by hand ----
  // A keynote whose three speakers, the Catalyst cards, take the stage at once: the acclaimed family's red carpet and applause.
  { card: "stinkyscapeplusplus-008", family: "acclaimed", name: "Catalyst Conference", set: "Stinkyscape++", type: "Spell", tags: [], rarity: "Legendary" },
  // ---- Vainglorious (#8012): derived ----
  { card: "vainglorious-069", family: "acclaimed", name: "Yates", set: "Vainglorious", type: "Unit", tags: ["Heroic", "Acclaimed"], rarity: "Mythic" },
  // ---- #8016 ----
  // Miho's disciple brings the star on stage: the red carpet.
  { card: "vainglorious-179", family: "acclaimed", name: "Miho Main", set: "Vainglorious", type: "Unit", tags: ["Human", "Acclaimed", "Disciple"], rarity: "Legendary" },
  // Tagged Acclaimed; Heroic names no family: the acclaimed family's red carpet.
  { card: "vainglorious-038", family: "acclaimed", name: "Miho", set: "Vainglorious", type: "Unit", tags: ["Heroic", "Acclaimed"], rarity: "Mythic" },
  // ---- Vainglorious+ (#9663) ----
  {
    // A coach who has already read the game: the tune climbs to the answer and lands on it.
    card: "vaingloriousplus-002", family: "acclaimed", name: "Bo Knows Vainglorious", set: "Vainglorious+", type: "Unit", tags: ["Human", "Acclaimed"], rarity: "Mythic",
    tune: { tonic: "D", mode: "major", bpm: 104 },
  },
];
