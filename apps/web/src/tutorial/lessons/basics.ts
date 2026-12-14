// Lesson 1 data (§9.10, R291, R2434001, R2533001); ../scripts/basics.ts is the coach. The first steps, and
// nothing else: mostly vanilla units, at most `deckCopies` of each (R2433001; the AI's own, R2533001), and
// no spell, keyword but Rush, backrow card, Legendary or Mythic, the pool hold on. Deck order fixes this
// seed's deal (`scripts/lesson-deal.ts basics`): reordering it changes the game, so rerun the lesson's
// tests. "-2" wins within 6 turns.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "basics",
  number: 1,
  title: "First steps",
  summary: "Play units, attack, and bring the enemy hero down to 0.",
  discoveries: ["mana", "play-unit", "attack-hero", "trade", "winning"],
  seed: "tg-basics-2",
  humanSeat: "p1",
  poolHold: true,
  humanDeck: [
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-008", // Clobberer
    "traininggrounds-022", // Right-Hand Felinor
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-023", // Quadrupling Felinors
    "traininggrounds-005", // Midlane Menace
    "traininggrounds-008", // Clobberer
    "traininggrounds-033", // Guerilla Felinor
    "traininggrounds-002", // Personal Trainer
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
  ],
  aiDeck: [
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-008", // Clobberer
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-044", // Legacy: Duplicating Felinors
    "traininggrounds-001", // Spikey Steven
    "traininggrounds-008", // Clobberer
    "traininggrounds-043", // Legacy: Mr. Vanilla
    "traininggrounds-004", // Boulder Fist Ogre
    "traininggrounds-022", // Right-Hand Felinor
  ],
  retryTip: "Play a unit every turn, trade only when your unit survives the hit, and send everything else at the enemy hero.",
};
