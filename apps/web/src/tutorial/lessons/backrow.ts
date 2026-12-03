// Lesson 4 data (SPEC §9.10, R291, R2434001, R2533001); ../lessons.ts defines its fields and
// ../scripts/backrow.ts is the coach: units the first lessons taught, spells, Field Spells and Traps,
// no Legendary or Mythic, the pool hold on. Deck order fixes this seed's deal
// (`scripts/lesson-deal.ts backrow`). Seed "-47" until #3128, whose costs left the AI's Trap unsprung
// there; "-25" until #3837, whose changes (Corpse Recycler's token its controller's among them) left the
// AI's backrow unfound there; "-23" until the Stinkyscape++ release (#5677), whose cards join the random
// pools (only Legendary and Mythic cards are held out, R2201001) and on which the coach's line took 11
// turns there; on "-25" again every moment shows, and the coach's line wins within 10.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "backrow",
  number: 4,
  title: "Field spells and traps",
  summary: "Cards that wait face-down in the backrow, and cards that keep working there.",
  discoveries: ["trap", "enemy-backrow", "field-spell", "field-trap"],
  seed: "tg-backrow-25",
  humanSeat: "p1",
  poolHold: true,
  humanDeck: [
    "traininggrounds-001", // Spikey Steven, Common
    "traininggrounds-043", // Legacy: Mr. Vanilla, Common
    "traininggrounds-008", // Clobberer, Common
    "traininggrounds-004", // Boulder Fist Ogre, Common
    "traininggrounds-006", // Chosen by the Sun, Common
    "traininggrounds-007", // Chosen by the Moon, Common
    "traininggrounds-047", // Legacy: Midrange Menace, Common
    "traininggrounds-002", // Personal Trainer, Common
    "traininggrounds-044", // Legacy: Duplicating Felinors, Rare
    "traininggrounds-022", // Right-Hand Felinor, Rare
    "traininggrounds-014", // Explosive Trap, Common
    "traininggrounds-013", // Explosive Runes, Common
    "traininggrounds-024", // Goliath Situation, Rare
    "traininggrounds-060", // Legacy: Rush Token Farm, Common
    "traininggrounds-019", // Extra Rations, Rare
    "traininggrounds-035", // Corpse Recycler, Epic
    "traininggrounds-012", // Fortify, Common
    "traininggrounds-020", // Recruitment Posters, Rare
    "traininggrounds-001", // Spikey Steven, Common
    "traininggrounds-046", // Legacy: Hit Job, Common
  ],
  aiDeck: [
    "traininggrounds-043", // Legacy: Mr. Vanilla, Common
    "traininggrounds-044", // Legacy: Duplicating Felinors, Rare
    "traininggrounds-047", // Legacy: Midrange Menace, Common
    "traininggrounds-006", // Chosen by the Sun, Common
    "traininggrounds-005", // Midlane Menace, Common
    "traininggrounds-033", // Guerilla Felinor, Epic
    "traininggrounds-001", // Spikey Steven, Common
    "traininggrounds-022", // Right-Hand Felinor, Rare
    "traininggrounds-014", // Explosive Trap, Common
    "traininggrounds-024", // Goliath Situation, Rare
    "traininggrounds-019", // Extra Rations, Rare
    "traininggrounds-060", // Legacy: Rush Token Farm, Common
  ],
  retryTip: "Set a Trap before you end your turn, and keep a Field Spell working for you every turn.",
};
