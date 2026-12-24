// Lesson 4 data (§9.10, R291, R2434001, R2533001); ../scripts/backrow.ts is the coach: units the first
// lessons taught, spells, Field Spells and Traps, no Legendary or Mythic, the pool hold on (only Legendary
// and Mythic cards are held out, R2201001). Deck order fixes this seed's deal (`scripts/lesson-deal.ts
// backrow`). On "-25" every moment shows and the coach's line wins within 10 turns.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "backrow",
  number: 4,
  title: "Field Spells and Traps",
  summary: "Cards that wait face-down in the backrow, and cards that keep working there.",
  discoveries: ["trap", "enemy-backrow", "field-spell", "field-trap"],
  seed: "tg-backrow-25",
  humanSeat: "p1",
  poolHold: true,
  humanDeck: [
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-007", // Chosen by the Moon
    "traininggrounds-047", // Legacy: Midrange Menace
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-014", // Explosive Runes
    "traininggrounds-013", // Explosive Trap
    "traininggrounds-024", // Goliath Situation
    "traininggrounds-060", // Legacy: Rush Token Farm
    "traininggrounds-019", // Extra Rations
    "traininggrounds-035", // Corpse Recycler
    "traininggrounds-012", // Fortify
    "traininggrounds-020", // Recruitment Posters
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-046", // Legacy: Hit Job
  ],
  aiDeck: [
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-047", // Legacy: Midrange Menace
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-005", // Midlane Menace
    "traininggrounds-033", // Guerilla Felinor
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-014", // Explosive Runes
    "traininggrounds-024", // Goliath Situation
    "traininggrounds-019", // Extra Rations
    "traininggrounds-060", // Legacy: Rush Token Farm
  ],
  retryTip: "Set a Trap before you end your turn, and keep a Field Spell working for you every turn.",
};
