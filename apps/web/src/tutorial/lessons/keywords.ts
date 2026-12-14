// Lesson 2 data (§9.10, R291, R2434001, R2533001); ../scripts/keywords.ts is the coach: units, many with a
// Cry or a keyword, and no spell, Aura, Death, backrow card, Legendary or Mythic, the pool hold on. Deck
// order fixes this seed's deal (`scripts/lesson-deal.ts keywords`): reordering it changes the game.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "keywords",
  number: 2,
  title: "Cries and keywords",
  summary: "Units that act as they arrive, and the keywords they fight with.",
  discoveries: ["cry", "taunt", "armor", "divine-shield", "rush", "pierce"],
  seed: "core-keywords-3",
  humanSeat: "p1",
  poolHold: true,
  humanDeck: [
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-005", // Midlane Menace
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-023", // Quadrupling Felinors
    "traininggrounds-017", // Flaming Felinor
    "traininggrounds-041", // Legacy: Speciesist
    "traininggrounds-033", // Guerilla Felinor
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-007", // Chosen by the Moon
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-009", // Ravager
    "traininggrounds-047", // Legacy: Midrange Menace
    "traininggrounds-018", // Knife Juggler
    "traininggrounds-016", // Celestial Caller
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
    "traininggrounds-056", // Legacy: Corpse Eater
    "traininggrounds-048", // Legacy: Jlockeed Shredder-10
  ],
  aiDeck: [
    "traininggrounds-006", // Chosen by the Sun
    "traininggrounds-047", // Legacy: Midrange Menace
    "traininggrounds-018", // Knife Juggler
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-005", // Midlane Menace
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-023", // Quadrupling Felinors
    "traininggrounds-033", // Guerilla Felinor
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-001", // Spikey Steven
  ],
  retryTip: "Read the keywords: break a Divine Shield with a small hit, and attack the Taunt units first.",
};
