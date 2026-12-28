// Lesson 3 data (§9.10, R291, R2434001, R2533001); ../scripts/casting.ts is the coach: units the first two
// lessons taught and spells, no Aura, Death, backrow card, Legendary or Mythic, the pool hold on. Deck order
// fixes this seed's deal (`scripts/lesson-deal.ts casting`). "-9" wins within 9 turns and shows every moment;
// #9738 moved it, since the opponent now counts the fatigue its 12 cards run into and plays the late turns differently.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "casting",
  number: 3,
  title: "Spells",
  summary: "Cards that act once and are gone: damage, removal, healing and more.",
  discoveries: ["spell", "removal"],
  seed: "tg-casting-9",
  humanSeat: "p1",
  poolHold: true,
  humanDeck: [
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-007", // Chosen by the Moon
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-011", // Thwomp
    "traininggrounds-046", // Legacy: Hit Job
    "traininggrounds-026", // Path of Exile
    "traininggrounds-058", // Legacy: True Strike
    "traininggrounds-010", // Fan of Knives
    "traininggrounds-012", // Fortify
    "traininggrounds-042", // Legacy: Stockpile
    "traininggrounds-059", // Legacy: Fig of Life
    "traininggrounds-034", // Dino-size
    "traininggrounds-015", // In a hurry
  ],
  aiDeck: [
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-005", // Midlane Menace
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-033", // Guerilla Felinor
    "traininggrounds-011", // Thwomp
    "traininggrounds-058", // Legacy: True Strike
    "traininggrounds-010", // Fan of Knives
    "traininggrounds-015", // In a hurry
    "traininggrounds-042", // Legacy: Stockpile
  ],
  retryTip: "Save a removal Spell for a Unit you can't beat in a fight, and keep your Units attacking.",
};
