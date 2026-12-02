// Lesson 5 data (SPEC §9.10, R291, R2205003, R2434001, R2533001); ../scripts/finale.ts is the coach. The
// final exam: the first lesson to deal Legendary and Mythic cards, all four of Training Grounds' to the
// player, and the only one with no pool hold, so random cards may be any card of every shipped set (TG
// #40 draws from all of them). The AI's deck holds none Legendary or Mythic (R2533001). Deck order
// fixes this seed's deal (`scripts/lesson-deal.ts finale`). Since #2521, whose cards change what
// Goetzmann Game Design's random effects find, "-59" was the seed that won within the lesson's 11 turns;
// since #3128's costs, whose deals and AI's plays moved, "-133" was; since the Stinkyscape+ release (#3596),
// whose cards join those random effects' pools and whose Fruit pools keep to the five Grapes (R382), "-159"
// was; since #3837's costs and stats (Legacy: Speciesist and Legacy: Jlockeed Shredder-10 among them), on
// which Call to Chaos went unplayed there, "-175" was; since #4034, which adds Legacy: Big Felinor
// and Legacy: The Rock to the human deck so Tribes and Tribute can be met in lessons, "-47" was; since
// #4353's costs and keyword rules (Legacy: Speciesist (3) 7/1 in the AI's deck), on which Call to Chaos
// went unplayed there, "-22" was; since #4783's balance (Stinkyscape+ Balance Changes VIII), whose cards
// move what Goetzmann Game Design's random effects find and on which Call to Chaos went unplayed there,
// "-37" was; since the Felinors vs Humans release (#5222), whose cards join those random effects' pools and
// on which Call to Chaos went unplayed there, "-38" was; since Felinors vs Humans Balance Changes III (#5691),
// whose Seance costs (1) and whose rarity raises move those pools, and on which the copy moment expired
// there, "-41" is, every Legendary and Mythic played.

import type { TutorialLesson } from "../lessons.ts";

export const lesson: TutorialLesson = {
  id: "finale",
  number: 5,
  title: "The final exam",
  summary: "Legendary and Mythic cards, random effects, Quickdraw and copies: everything at once.",
  discoveries: ["quickdraw", "legendary", "random", "copying"],
  seed: "tg-finale-41",
  humanSeat: "p1",
  poolHold: false,
  humanDeck: [
    "traininggrounds-004", // Boulder Fist Ogre, Common
    "traininggrounds-040", // Goetzmann Game Design, Mythic
    "traininggrounds-037", // Seance, Legendary
    "traininggrounds-010", // Fan of Knives, Common
    "traininggrounds-034", // Dino-size, Epic
    "traininggrounds-001", // Spikey Steven, Common
    "traininggrounds-052", // Legacy: Snom Bunny Mind Control, Rare
    "traininggrounds-056", // Legacy: Corpse Eater, Epic
    "traininggrounds-048", // Legacy: Jlockeed Shredder-10, Common
    "traininggrounds-055", // Legacy: Reminisce, Rare
    "traininggrounds-039", // Call to Chaos (Training-Grounds Edition), Legendary
    "traininggrounds-006", // Chosen by the Sun, Common
    "traininggrounds-018", // Knife Juggler, Rare
    "traininggrounds-045", // Legacy: Jlockeed's Weapons, Common
    "traininggrounds-038", // Tutorial Master, Legendary
    "traininggrounds-051", // Legacy: Big Felinor, Rare
    "traininggrounds-054", // Legacy: The Rock, Common
    "traininggrounds-011", // Thwomp, Common
    "traininggrounds-009", // Ravager, Common
    "traininggrounds-057", // Legacy: Recycling Initiative, Epic
  ],
  aiDeck: [
    "traininggrounds-003", // Group leader, Common
    "traininggrounds-021", // Flame Tongue Totem, Rare
    "traininggrounds-032", // Selfless Protector, Epic
    "traininggrounds-041", // Legacy: Speciesist, Common
    "traininggrounds-048", // Legacy: Jlockeed Shredder-10, Common
    "traininggrounds-044", // Legacy: Duplicating Felinors, Rare
    "traininggrounds-002", // Personal Trainer, Common
    "traininggrounds-006", // Chosen by the Sun, Common
    "traininggrounds-011", // Thwomp, Common
    "traininggrounds-046", // Legacy: Hit Job, Common
    "traininggrounds-014", // Explosive Trap, Common
    "traininggrounds-024", // Goliath Situation, Rare
  ],
  retryTip: "Play your Legendary cards when they can do the most, and keep a unit back to copy or to make bigger.",
};
