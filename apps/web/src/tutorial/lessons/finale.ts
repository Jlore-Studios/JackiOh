// Lesson 5 data (§9.10, R291, R2205003, R2434001, R2533001); ../scripts/finale.ts is the coach. The final
// exam: the first lesson to deal Legendary and Mythic cards, all four of Training Grounds' to the player, and
// the only one with no pool hold, so random cards may be any card of every shipped set. The AI's deck holds
// no Legendary or Mythic (R2533001). Deck order fixes the seed's deal (`scripts/lesson-deal.ts finale`); a
// change that moves those random effects' pools (Fruit pools keep to the five Grapes, R382) moves the seed.
// "-20" is the seed that wins within the lesson's turns, every Legendary and Mythic played; #9663 moved it, since
// Vainglorious+ joins what the random effects draw. #10053 moves it to "-28", since the audit's three rewordings
// add their old faces to what Goetzmann Game Design draws (a pending change deals the pools its ship will), and
// "-20"'s line no longer plays every Legendary and Mythic.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "finale",
  number: 5,
  title: "The final exam",
  summary: "Legendary and Mythic cards, random effects, Quickdraw and copies: everything at once.",
  discoveries: ["quickdraw", "legendary", "random", "copying"],
  seed: "tg-finale-28",
  humanSeat: "p1",
  poolHold: false,
  humanDeck: [
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-040", // Goetzmann Game Design, Mythic
    "traininggrounds-037", // Seance, Legendary
    "traininggrounds-010", // Fan of Knives
    "traininggrounds-034", // Dino-size
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-052", // Legacy: Snom Bunny Mind Control
    "traininggrounds-056", // Legacy: Corpse Eater
    "traininggrounds-048", // Legacy: Jlockeed Shredder-10
    "traininggrounds-055", // Legacy: Reminisce
    "traininggrounds-039", // Call to Chaos (Training-Grounds Edition), Legendary
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-018", // Knife Juggler
    "traininggrounds-045", // Legacy: Jlockeed's Weapons
    "traininggrounds-038", // Tutorial Master, Legendary
    "traininggrounds-051", // Legacy: Big Felinor
    "traininggrounds-054", // Legacy: The Rock
    "traininggrounds-011", // Thwomp
    "traininggrounds-009", // Ravager
    "traininggrounds-057", // Legacy: Recycling Initiative
  ],
  aiDeck: [
    "traininggrounds-003", // Group leader
    "traininggrounds-021", // Flame Tongue Totem
    "traininggrounds-032", // Selfless Protector
    "traininggrounds-041", // Legacy: Speciesist
    "traininggrounds-048", // Legacy: Jlockeed Shredder-10
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-011", // Thwomp
    "traininggrounds-046", // Legacy: Hit Job
    "traininggrounds-014", // Explosive Runes
    "traininggrounds-024", // Goliath Situation
  ],
  retryTip: "Play your Legendary cards when they can do the most, and keep a Unit back to copy or to make bigger.",
};
