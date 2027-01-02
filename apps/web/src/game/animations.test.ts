// BUILD M5-T4 acceptance: every `GameEvent["type"]` has a row (fail on a missing one); with
// `prefers-reduced-motion` every duration is 0 and a full game's event queue drains synchronously.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { GAME_EVENT_TYPES, type GameEvent, type GameEventType, type PlayerId, type PlayerView, type Zone } from "@jackioh/shared";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  ANIMATIONS,
  BURST_BUDGET_MS,
  CAST_BUDGET_MS,
  CAST_ENTRY_MS,
  MIN_ENTRY_MS,
  type AnimationEntry,
  animTestid,
  createAnimationQueue,
  durationFor,
  firesAgain,
  HIDDEN_ID,
  locateInstance,
  newEventsSince,
  planEntries,
  prefersReducedMotion,
  riffleEntries,
  sameOccurrence,
  targetFor,
} from "./animations";
import {
  CAUSE_BEAT_MS,
  CAUSE_EFFECTS_MIN_MS,
  CAUSE_EFFECTS_MS,
  CAUSE_FLOOR_MS,
  CAUSE_NEST_STEP,
  CAUSE_SCALE_MIN,
  CHAIN_BEAT_STEP_MS,
  CHAIN_EFFECTS_STEP_MS,
  CHAIN_LONG_CAUSES,
  CHAIN_LONG_EFFECTS,
  CHAIN_MERGE_MIN,
  MERGED_ENTRY_MS,
} from "./causes.ts";
import { SHOWCASE_FADE_MS } from "./showcase/constants.ts";
import { READABLE_MS } from "../perf/legibility.ts";
import { FX_LUNGE_CONTACT_AT } from "../fx/constants.ts";
import { testid } from "./contract";
import { baseView, fullBoardView } from "../test/fixtures";
import { setReducedMotion } from "../test/setup";
import { must } from "../test/stubServer";

afterEach(() => {
  setReducedMotion(false);
});

/* The BUILD M5-T4 duration column, copied literally. A drift in either direction fails. */

const BUILD_DURATIONS: Record<GameEventType, number> = {
  cardPlayed: 400,
  cardResolved: 150,
  summoned: 250,
  // R10182000 (#10182): rise and hang, strike, contact and the way home.
  attackDeclared: 700,
  damage: 300,
  healed: 300,
  destroyed: 350,
  exiled: 350,
  bounced: 350,
  drawn: 250,
  radiantSet: 400,
  positionSwitched: 250,
  controlChanged: 450,
  trapFired: 700,
  promptOpened: 150,
  manaChanged: 150,
  turnStarted: 600,
  divineShieldLost: 250,
  fused: 500,
  rotated: 500,
  // BUILD's Duration column is "—" for `gameOver`: the overlay is terminal, so 0.
  gameOver: 0,
  healthLost: 300,
  enteredGraveyard: 150,
  burned: 700,
  fatigue: 600,
  libraryOverflow: 500,
  discarded: 300,
  addedToHand: 250,
  shuffledIn: 300,
  buffed: 250,
  keywordGranted: 200,
  counterChanged: 200,
  transformed: 400,
  swapped: 500,
  locked: 250,
  attackCancelled: 350,
  turnEnded: 150,
  turnAutoEnded: 600,
  promptAnswered: 150,
  drawOffered: 150,
  drawAnswered: 300,
  emoted: 0,
  costChanged: 200,
  modifierChanged: 200,
  cardAnnounced: 300,
  countered: 450,
  stolen: 450,
  unlocked: 250,
  activated: 300,
  animated: 350,
  deanimated: 300,
  crumbled: 400,
  degraded: 300,
  upgraded: 300,
  numberChanged: 300,
  redirected: 350,
  healthSet: 400,
  questProgressed: 200,
  questCompleted: 500,
  rolledBack: 600,
  chaosRolled: 900,
  flickered: 300,
  drawLimited: 300,
  turnCutShort: 600,
  loopCapped: 600,
  marked: 400,
  glitched: 600,
  fengShui: 600,
  translated: 400,
  // R800: a discard a discard guard stopped shakes the hand once.
  discardPrevented: 300,
  damageAbsorbed: 300,
  // R5045000: a pool's card pulses as it soaks a hit.
  damageNullified: 400,
  // R3857000: a hero's kept Armor gain ticks its Armor badge.
  armorGained: 300,
  // R5183000: a wear of a hero's Armor ticks its Armor badge.
  armorWorn: 300,
  // Meditative #39.2, R961.
  jadeChanged: 200,
  secretChosen: 300,
  secretRevealed: 400,
  predicted: 400,
  deradianted: 400,
  manaSpent: 150,
  // C+ #62 KY's Papaya, R831003.
  curveDrawn: 700,
  // Stinkyscape+ E7, R3554005.
  lineDrawn: 700,
  autopilotEngaged: 600,
  // Stinkyscape's Dormant (R1839002).
  awakened: 400,
  // Stinkyscape+ Evolve (R3536005).
  evolved: 400,
  // Issue #1838 (Tradable, R1838001).
  traded: 300,
  disenchanted: 300,
  marketCreditsChanged: 200,
  marketBought: 250,
  marketSold: 250,
  // Stinkyscape's Starship (R1852000, R1852003).
  starshipFused: 400,
  starshipLaunched: 600,
  // Issue #1843 (R1843000, R1843002).
  voteCast: 400,
  votedOut: 1200,
  fled: 900,
  // #1847 (Stinkyscape #148's starscape map, R1847001).
  starscapeTravelled: 200,
  // #1850 (R1850003).
  held: 350,
  // Issue #1855 (R1855000).
  boardReplaced: 500,
  // Issue #2652 (R2652001).
  rolled: 1200,
  // Issue #2783 (R2783000): a marker, resolved at once.
  hookResolving: 0,
  // R5865403, R10019000: a Heroic ability's pop-up; R5865402: a marker, resolved at once.
  heroicOption: 1800,
  optionTaken: 900,
  unlucky: 0,
  critRolled: 0,
  outcomeRolled: 0,
  unitMoved: 400,
  bought: 400,
  pileTaken: 250,
  valorChanged: 200,
  prophetChanged: 200,
  buysChanged: 0,
  gloryReached: 300,
  pileLocked: 200,
  libraryRecycled: 300,
  handCleared: 250,
  resourceGained: 0,
};

/* One event of every type, so the table can be exercised end to end. */

const SAMPLES: { [K in GameEventType]: Extract<GameEvent, { type: K }> } = {
  cardPlayed: { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
  cardResolved: { type: "cardResolved", player: "p1", instanceId: "c1", defId: "core-002", permanent: true, costPaid: 1 },
  summoned: { type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 2 },
  damage: { type: "damage", sourceId: "u1", targetId: "hero-p2", amount: 4, combat: true },
  healthLost: { type: "healthLost", player: "p1", amount: 3 },
  healed: { type: "healed", targetId: "hero-p1", amount: 2 },
  divineShieldLost: { type: "divineShieldLost", instanceId: "u6" },
  destroyed: {
    type: "destroyed",
    instanceId: "u1",
    defId: "core-004",
    owner: "p1",
    controller: "p1",
    attack: 2,
    maxHealth: 3,
    killerId: "u6",
  },
  enteredGraveyard: { type: "enteredGraveyard", instanceId: "u1", defId: "core-004", owner: "p1" },
  exiled: { type: "exiled", instanceId: "u2", defId: "core-011", owner: "p1" },
  bounced: { type: "bounced", instanceId: "u3", defId: "core-017", owner: "p1" },
  burned: { type: "burned", instanceId: "cX", defId: "core-041", owner: "p2" },
  fatigue: { type: "fatigue", player: "p1", count: 2, amount: 2 },
  libraryOverflow: { type: "libraryOverflow", player: "p2", instanceId: "cV", defId: "core-090-1", outcome: "notCreated" },
  discarded: { type: "discarded", instanceId: "c11", defId: "core-002", owner: "p1" },
  drawn: { type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" },
  addedToHand: { type: "addedToHand", player: "p2", instanceId: "cZ", defId: "core-060" },
  shuffledIn: { type: "shuffledIn", player: "p1", instanceId: "cW", defId: "core-070", position: 3 },
  buffed: { type: "buffed", instanceId: "u2", attack: 1, health: 1 },
  keywordGranted: { type: "keywordGranted", instanceId: "u2", keyword: { kind: "Taunt" } },
  counterChanged: { type: "counterChanged", instanceId: "u2", counter: "plague", value: 3 },
  costChanged: { type: "costChanged", instanceId: "c11", cost: 0 },
  modifierChanged: { type: "modifierChanged", player: "p2", modifierId: "m4", added: true },
  radiantSet: {
    type: "radiantSet",
    instanceId: "u3",
    defId: "core-017",
    zone: { z: "field", player: "p1", row: "units", lane: 2 },
  },
  deradianted: {
    type: "deradianted",
    instanceId: "u3",
    defId: "core-017",
    zone: { z: "field", player: "p1", row: "units", lane: 2 },
  },
  transformed: {
    type: "transformed",
    instanceId: "u3",
    fromDefId: "core-017",
    toDefId: "token-sheep",
    newInstanceId: "c90",
  },
  fused: { type: "fused", instanceIds: ["u1", "u2"], resultInstanceId: "c91", defId: "core-088" },
  positionSwitched: { type: "positionSwitched", instanceId: "u3", position: "DEF" },
  controlChanged: { type: "controlChanged", instanceId: "u6", controller: "p1", row: "units", lane: 4 },
  rotated: { type: "rotated", direction: "left" },
  swapped: { type: "swapped", what: "health" },
  locked: { type: "locked", player: "p2", row: "backrow", lane: 1 },
  trapFired: { type: "trapFired", instanceId: "b5", defId: "core-084", controller: "p1", row: "backrow", lane: 3 },
  attackDeclared: { type: "attackDeclared", attackerId: "u1", targetId: "u6", forced: false },
  attackCancelled: { type: "attackCancelled", attackerId: "u1", targetId: "u6", byInstanceId: "b5" },
  manaChanged: { type: "manaChanged", player: "p1", current: 2, max: 4 },
  manaSpent: { type: "manaSpent", player: "p1", amount: 2, for: "play" },
  turnStarted: { type: "turnStarted", player: "p1", turn: 3 },
  turnEnded: { type: "turnEnded", player: "p1", turn: 3, unspentMana: 2 },
  turnAutoEnded: { type: "turnAutoEnded", player: "p1", turn: 3 },
  promptOpened: { type: "promptOpened", player: "p1", choiceId: "ch1", kind: "discover" },
  promptAnswered: { type: "promptAnswered", player: "p1", choiceId: "ch1" },
  drawOffered: { type: "drawOffered", player: "p2" },
  drawAnswered: { type: "drawAnswered", player: "p1", accept: false },
  emoted: { type: "emoted", player: "p1", emote: "greetings" },
  gameOver: { type: "gameOver", winner: "p1", reason: "hero-death" },
  // docs/classic-sets.md B3, B5.
  cardAnnounced: { type: "cardAnnounced", player: "p1", instanceId: "c1", defId: "core-035", cardType: "Spell", costPaid: 1, targets: ["hero-p2"] },
  countered: { type: "countered", player: "p1", instanceId: "c1", defId: "core-035", byInstanceId: "b5", to: "graveyard" },
  stolen: { type: "stolen", instanceId: "c1", defId: "core-035", from: "p2", to: "p1", zone: "hand" },
  unlocked: { type: "unlocked", player: "p2", row: "backrow", lane: 1 },
  activated: { type: "activated", player: "p1", instanceId: "u1", defId: "core-004", ability: "activate" },
  animated: { type: "animated", player: "p1", instanceId: "b5", defId: "core-084", backrowLane: 3, unitLane: 3 },
  deanimated: { type: "deanimated", player: "p1", instanceId: "b5", defId: "core-084", unitLane: 3, backrowLane: 3 },
  crumbled: { type: "crumbled", instanceId: "u2", defId: "core-004", owner: "p1", zone: "field" },
  degraded: { type: "degraded", instanceId: "u2", defId: "core-004", change: { kind: "cost", delta: 1 } },
  upgraded: { type: "upgraded", instanceId: "u2", defId: "core-004", change: { kind: "stats", attack: 2, health: 2 } },
  numberChanged: { type: "numberChanged", instanceId: "u2", defId: "core-004", key: "attack", value: 3 },
  redirected: { type: "redirected", what: "damage", fromId: "hero-p1", toId: "hero-p2", byInstanceId: "b5" },
  healthSet: { type: "healthSet", player: "p2", health: 13, sourceId: "c1" },
  questProgressed: { type: "questProgressed", player: "p1", instanceId: "b5", quest: "1", progress: 1, goal: 2 },
  questCompleted: { type: "questCompleted", player: "p1", instanceId: "b5", quest: "1" },
  rolledBack: { type: "rolledBack", player: "p1", turnsAgo: 2, sides: ["p1", "p2"] },
  chaosRolled: { type: "chaosRolled", player: "p1", instanceId: "c1", defId: "core-035", effects: ["Destroy all enemy permanents"] },
  flickered: { type: "flickered", player: "p1", instanceId: "u2", defId: "core-004", row: "units", lane: 2 },
  drawLimited: { type: "drawLimited", player: "p2" },
  turnCutShort: { type: "turnCutShort", player: "p2", byInstanceId: "b5" },
  loopCapped: { type: "loopCapped", player: "p2" },
  marked: { type: "marked", instanceId: "u6", mark: "steal", color: "purple", added: true },
  glitched: { type: "glitched", player: "p1", outcome: "swap" },
  fengShui: { type: "fengShui", instanceId: "c1", sourceId: "c2", player: "p1", outcome: "positive" },
  translated: { type: "translated", instanceId: "u6" },
  discardPrevented: { type: "discardPrevented", player: "p2", count: 1 },
  damageAbsorbed: { type: "damageAbsorbed", sourceId: "u1", targetId: "u6", absorbed: 2, combat: true },
  damageNullified: { type: "damageNullified", instanceId: "u7", sourceId: "u1", targetId: "u6", amount: 2, combat: true },
  armorGained: { type: "armorGained", player: "p2", amount: 2, armor: 2 },
  armorWorn: { type: "armorWorn", player: "p2", armor: 1 },
  jadeChanged: { type: "jadeChanged", player: "p1", value: 3 },
  secretChosen: { type: "secretChosen", player: "p1", secretId: "secret-1" },
  secretRevealed: { type: "secretRevealed", player: "p1", secretId: "secret-1", choice: "greed" },
  predicted: { type: "predicted", player: "p2", secretId: "secret-1", guess: "attack", outcome: "won" },
  curveDrawn: { type: "curveDrawn", player: "p1", cells: [{ player: "p1", row: "backrow", lane: 1 }, { player: "p2", row: "units", lane: 3 }] },
  lineDrawn: { type: "lineDrawn", player: "p1", cells: [{ player: "p1", row: "units", lane: 1 }, { player: "p2", row: "units", lane: 3 }, { player: "p2", row: "backrow", lane: 5 }] },
  autopilotEngaged: { type: "autopilotEngaged", player: "p1", turn: 9 },
  awakened: { type: "awakened", player: "p1", instanceId: "u1", defId: "core-008" },
  evolved: { type: "evolved", player: "p1", instanceId: "u1", defId: "core-008" },
  traded: { type: "traded", player: "p1" },
  // R7760020: the card has left the hand when the event plays, so its graveyard pile stands in.
  disenchanted: { type: "disenchanted", player: "p1", instanceId: "gone", defId: "core-002" },
  // Issue #1840 (Credits, R1840005); its Resources are hand cards since #2250 (R2250000).
  marketCreditsChanged: { type: "marketCreditsChanged", player: "p1", value: 2 },
  // Issue #1853 (the Marketplace, R1853003).
  marketBought: { type: "marketBought", player: "p1", instanceId: "m1", defId: "core-008", credits: 40 },
  marketSold: { type: "marketSold", player: "p1", instanceId: "r9", defId: "fx-res-rare", credits: 2 },
  starshipFused: { type: "starshipFused", player: "p1", instanceId: "u1", pieceId: "u2", defId: "core-008", pieces: 2 },
  starshipLaunched: { type: "starshipLaunched", player: "p1", instanceId: "u1", defId: "core-008", name: "Ember of Departure", pieces: ["core-008", "core-011"] },
  voteCast: { type: "voteCast", player: "p2", instanceId: "c7", defId: "core-073", votes: 2, needed: 3 },
  votedOut: {
    type: "votedOut",
    player: "p2",
    ballots: [
      { instanceId: "c7", defId: "core-073" },
      { instanceId: "c8", defId: "core-074" },
      { instanceId: "c9", defId: "core-075" },
    ],
  },
  fled: { type: "fled", player: "p1", opponent: "draw" },
  starscapeTravelled: { type: "starscapeTravelled", player: "p1", node: 3, reward: "heal" },
  held: { type: "held", player: "p2", instanceId: "u6", defId: "core-004", holderId: "b5" },
  boardReplaced: { type: "boardReplaced", player: "p1" },
  rolled: { type: "rolled", player: "p1", instanceId: "c4", defId: "core-004", kind: "coin", sides: 2, rolls: [{ faces: [1], kept: 0 }, { faces: [2, 1], kept: 1 }] },
  hookResolving: { type: "hookResolving", sourceId: "c1", defId: "core-001", controller: "p1", hook: "cry" },
  heroicOption: { type: "heroicOption", player: "p1", instanceId: "c1", defId: "core-001", option: "one" },
  optionTaken: { type: "optionTaken", player: "p1", instanceId: "c1", defId: "vainglorious-190", option: "Payday Loan" },
  unlucky: { type: "unlucky", player: "p1", instanceId: "c4", defId: "core-004", count: 1 },
  critRolled: { type: "critRolled", player: "p1", instanceId: "c4", defId: "core-004", crit: false },
  outcomeRolled: { type: "outcomeRolled", player: "p1", instanceId: "c4", defId: "core-004", landed: "hit", outcomes: [] },
  unitMoved: { type: "unitMoved", instanceId: "u3", player: "p1", row: "units", fromLane: 1, toLane: 2 },
  bought: { type: "bought", player: "p1", pile: "jlorejlards-001", instanceId: "m1", defId: "jlorejlards-001", radiant: false, price: 0 },
  pileTaken: { type: "pileTaken", player: "p1", pile: "jlorejlards-002", defId: "jlorejlards-002", copies: 2 },
  valorChanged: { type: "valorChanged", player: "p1", amount: 2, total: 5 },
  prophetChanged: { type: "prophetChanged", player: "p1", amount: 1, total: 3 },
  buysChanged: { type: "buysChanged", player: "p1", buys: 2 },
  gloryReached: { type: "gloryReached", player: "p1", threshold: 10 },
  pileLocked: { type: "pileLocked", pile: "jlorejlards-001", through: 4 },
  libraryRecycled: { type: "libraryRecycled", player: "p1", count: 12 },
  handCleared: { type: "handCleared", player: "p1", instanceIds: ["h1", "h2"] },
  resourceGained: { type: "resourceGained", player: "p1", resource: "credits", amount: 7 },
};

const ALL_SAMPLES: GameEvent[] = GAME_EVENT_TYPES.map((t) => SAMPLES[t]);

/**
 * Where each row's `target` puts its `SAMPLES` event on `fullBoardView()`, whose viewer is p1: its units are u1 to
 * u5 against u6 to u10 and its hand c11 to c14, and c1, b5 and c7 are rendered nowhere, so those rows fall back to
 * their pile or region.
 */
const SAMPLE_TARGETS: Record<GameEventType, string> = {
  cardPlayed: testid.handCard("c1"),
  cardResolved: animTestid.graveyard("you"),
  summoned: testid.zone("you", "units", 2),
  damage: testid.hero("opponent"),
  healthLost: testid.hero("you"),
  healed: testid.hero("you"),
  divineShieldLost: testid.card("u6"),
  destroyed: testid.card("u1"),
  enteredGraveyard: animTestid.graveyard("you"),
  exiled: testid.card("u2"),
  bounced: testid.card("u3"),
  burned: animTestid.hand("opponent"),
  fatigue: animTestid.library("you"),
  libraryOverflow: animTestid.library("opponent"),
  discarded: testid.handCard("c11"),
  drawn: animTestid.library("you"),
  addedToHand: animTestid.hand("opponent"),
  shuffledIn: animTestid.library("you"),
  buffed: testid.card("u2"),
  keywordGranted: testid.card("u2"),
  counterChanged: testid.card("u2"),
  costChanged: testid.handCard("c11"),
  modifierChanged: animTestid.modifiers("opponent"),
  radiantSet: testid.card("u3"),
  deradianted: testid.card("u3"),
  transformed: testid.card("u3"),
  fused: testid.card("u1"),
  positionSwitched: testid.card("u3"),
  controlChanged: testid.zone("you", "units", 4),
  rotated: testid.board,
  swapped: testid.board,
  locked: testid.zone("opponent", "backrow", 1),
  trapFired: testid.zone("you", "backrow", 3),
  attackDeclared: testid.card("u1"),
  attackCancelled: testid.card("u1"),
  manaChanged: animTestid.mana("you"),
  manaSpent: animTestid.mana("you"),
  turnStarted: testid.banner,
  turnEnded: testid.endTurn,
  turnAutoEnded: testid.banner,
  promptOpened: animTestid.prompt,
  promptAnswered: animTestid.prompt,
  drawOffered: animTestid.drawToast,
  drawAnswered: animTestid.drawToast,
  emoted: testid.hero("you"),
  gameOver: testid.result,
  cardAnnounced: animTestid.hand("you"),
  countered: animTestid.graveyard("you"),
  stolen: animTestid.hand("you"),
  unlocked: testid.zone("opponent", "backrow", 1),
  activated: testid.card("u1"),
  animated: testid.zone("you", "units", 3),
  deanimated: testid.zone("you", "backrow", 3),
  crumbled: testid.card("u2"),
  degraded: testid.card("u2"),
  upgraded: testid.card("u2"),
  numberChanged: testid.card("u2"),
  redirected: testid.hero("opponent"),
  healthSet: testid.hero("opponent"),
  questProgressed: animTestid.backrow("you"),
  questCompleted: animTestid.backrow("you"),
  rolledBack: testid.board,
  chaosRolled: testid.banner,
  flickered: testid.zone("you", "units", 2),
  drawLimited: animTestid.library("opponent"),
  turnCutShort: testid.banner,
  loopCapped: testid.banner,
  marked: testid.card("u6"),
  glitched: testid.banner,
  fengShui: testid.banner,
  translated: testid.card("u6"),
  discardPrevented: animTestid.hand("opponent"),
  damageAbsorbed: testid.card("u6"),
  damageNullified: testid.card("u7"),
  armorGained: testid.hero("opponent"),
  armorWorn: testid.hero("opponent"),
  jadeChanged: testid.hero("you"),
  secretChosen: testid.hero("you"),
  secretRevealed: testid.hero("you"),
  predicted: testid.hero("opponent"),
  curveDrawn: testid.board,
  lineDrawn: testid.board,
  autopilotEngaged: testid.banner,
  awakened: testid.card("u1"),
  evolved: testid.card("u1"),
  traded: animTestid.library("you"),
  disenchanted: animTestid.graveyard("you"),
  marketCreditsChanged: testid.hero("you"),
  marketBought: animTestid.hand("you"),
  marketSold: animTestid.hand("you"),
  starshipFused: testid.card("u1"),
  starshipLaunched: testid.card("u1"),
  voteCast: animTestid.backrow("opponent"),
  votedOut: testid.banner,
  fled: testid.hero("you"),
  starscapeTravelled: testid.hero("you"),
  held: testid.card("u6"),
  boardReplaced: testid.board,
  rolled: testid.banner,
  hookResolving: testid.hero("you"),
  heroicOption: testid.banner,
  optionTaken: testid.banner,
  unlucky: testid.hero("you"),
  critRolled: testid.hero("you"),
  outcomeRolled: testid.hero("you"),
  unitMoved: testid.card("u3"),
  bought: animTestid.graveyard("you"),
  pileTaken: animTestid.hand("you"),
  valorChanged: "jlards-valor-you",
  prophetChanged: "jlards-prophet-you",
  buysChanged: "jlards-buys-you",
  gloryReached: "jlards-valor-you",
  pileLocked: "jlards-pile-jlorejlards-001",
  libraryRecycled: animTestid.library("you"),
  handCleared: animTestid.hand("you"),
  resourceGained: testid.hero("you"),
};

type AnimationsModule = typeof import("./animations.ts");

/**
 * The module as a page load builds it, inside the test that reads it (`vi.resetModules()`): the table's rows and
 * their `target` arrows, `animTestid` and the hero id's pattern are built as the module loads, and Stryker turns a
 * mutant on only after a test file has loaded its imports, so one built wrong fails only in a module imported
 * afresh (#3490).
 */
async function freshAnimations(): Promise<AnimationsModule> {
  vi.resetModules();
  return import("./animations.ts");
}

function longStream(rounds: number): GameEvent[] {
  const out: GameEvent[] = [];
  for (let i = 0; i < rounds; i += 1) out.push(...ALL_SAMPLES);
  return out;
}

/**
 * The stylesheet as text, so the keyframes the table names are checked to exist. Vitest stubs CSS
 * imports (`test.css` defaults to false, and `?raw` comes back empty), hence `node:fs`.
 */
const animationsCss: string = (() => {
  for (const candidate of ["src/game/animations.css", "apps/web/src/game/animations.css"]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8");
  }
  throw new Error(`animations.css not found from ${process.cwd()}`);
})();

/** A `schedule` spy that records its calls and lets the test run the callbacks by hand. */
function fakeClock() {
  const calls: { ms: number; run: () => void }[] = [];
  const schedule = vi.fn((fn: () => void, ms: number) => {
    calls.push({ ms, run: fn });
  });
  return {
    schedule,
    calls,
    tick(): void {
      const next = calls.shift();
      expect(next, "nothing scheduled").toBeDefined();
      next?.run();
    },
    flush(): void {
      let guard = 0;
      while (calls.length > 0) {
        guard += 1;
        expect(guard, "schedule loop did not terminate").toBeLessThan(100_000);
        const next = calls.shift();
        next?.run();
      }
    },
  };
}

/* The table is total */

describe("ANIMATIONS covers every event type", () => {
  it("has exactly one row per GameEvent[\"type\"]", () => {
    const rows = Object.keys(ANIMATIONS).sort();
    const types = [...GAME_EVENT_TYPES].sort();

    const missing = types.filter((t) => !rows.includes(t));
    expect(missing, `animations.ts has no row for: ${missing.join(", ")}`).toEqual([]);

    const extra = rows.filter((t) => !types.includes(t as GameEventType));
    expect(extra, `animations.ts has rows for unknown event types: ${extra.join(", ")}`).toEqual([]);

    expect(rows).toEqual(types);
    // `GAME_EVENT_TYPES` in @jackioh/shared is the source of truth; the literal is the second
    // pair of eyes on it, so it moves only when a type is deliberately added there (#5865's
    // `heroicOption` and `unlucky`, R5865403 and R5865402, `unitMoved`, R5865990, #7760's
    // `disenchanted`, R7760020, `resourceGained`, R7769005, `critRolled`, R7781009, `optionTaken`,
    // R8389003, and `outcomeRolled`, R8856000, and Jlore Jlards' nine, §19, the latest, R10743000).
    expect(rows).toHaveLength(116);
  });

  it("gives every row an animation name and a testid template", () => {
    for (const type of GAME_EVENT_TYPES) {
      const row = ANIMATIONS[type];
      expect(row.animation, `${type} has no animation name`).toMatch(/^jk-[a-z-]+$/);
      expect(row.testid.length, `${type} has no testid template`).toBeGreaterThan(0);
      expect(typeof row.target, `${type} has no target resolver`).toBe("function");
    }
  });

  it("names a CSS animation that animations.css defines", () => {
    const css = animationsCss;
    for (const type of GAME_EVENT_TYPES) {
      expect(css, `animations.css has no @keyframes ${ANIMATIONS[type].animation}`).toContain(
        `@keyframes ${ANIMATIONS[type].animation}`,
      );
    }
  });

  it("collapses every duration under prefers-reduced-motion in CSS too", () => {
    const css = animationsCss;
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
    expect(css).toContain("animation-duration: 0s !important");
    expect(css).toContain("transition-duration: 0s !important");
    // Every duration scales by --anim-scale (0 under reduced motion, src/index.css).
    expect(css).toContain("var(--anim-scale)");
  });

  it("lunges at least 20px for attackDeclared", () => {
    const css = animationsCss;
    const distance = /--lunge-distance:\s*(\d+)px/.exec(css);
    expect(distance, "animations.css does not declare --lunge-distance").not.toBeNull();
    expect(Number(distance?.[1]), "the lunge must translate >= 20px (BUILD M5-T4)").toBeGreaterThanOrEqual(20);
    expect(css).toContain("@keyframes jk-lunge");
    expect(css).toMatch(/@keyframes jk-lunge[\s\S]*var\(--lunge-distance\)/);
  });
});

/* Durations */

describe("durations", () => {
  it("matches the BUILD M5-T4 table exactly", () => {
    const actual = Object.fromEntries(GAME_EVENT_TYPES.map((t) => [t, ANIMATIONS[t].durationMs]));
    expect(actual).toEqual(BUILD_DURATIONS);
  });

  it("durationFor returns the table value with motion on", () => {
    for (const type of GAME_EVENT_TYPES) {
      expect(durationFor(type, false), type).toBe(BUILD_DURATIONS[type]);
    }
  });

  it("R8519000 the cause beats' numbers, copied literally: the floor still reads once the showcase's fade is out of it", () => {
    expect({ CAUSE_BEAT_MS, CAUSE_FLOOR_MS, CAUSE_EFFECTS_MS, CAUSE_EFFECTS_MIN_MS }).toEqual({ CAUSE_BEAT_MS: 1000, CAUSE_FLOOR_MS: 800, CAUSE_EFFECTS_MS: 1400, CAUSE_EFFECTS_MIN_MS: 240 });
    expect(CAUSE_FLOOR_MS - SHOWCASE_FADE_MS).toBeGreaterThanOrEqual(READABLE_MS);
    expect(CAUSE_EFFECTS_MS, "a cast's effects keep the share #124 gives them").toBe(CAST_BUDGET_MS - CAST_ENTRY_MS);
  });

  it("R8519002 a long chain's numbers, copied literally", () => {
    expect({ CHAIN_LONG_CAUSES, CHAIN_LONG_EFFECTS, CHAIN_BEAT_STEP_MS, CHAIN_EFFECTS_STEP_MS, CHAIN_MERGE_MIN, MERGED_ENTRY_MS, CAUSE_NEST_STEP, CAUSE_SCALE_MIN }).toEqual({
      CHAIN_LONG_CAUSES: 6,
      CHAIN_LONG_EFFECTS: 8,
      CHAIN_BEAT_STEP_MS: 50,
      CHAIN_EFFECTS_STEP_MS: 100,
      CHAIN_MERGE_MIN: 3,
      MERGED_ENTRY_MS: 600,
      CAUSE_NEST_STEP: 0.1,
      CAUSE_SCALE_MIN: 0.7,
    });
  });

  it("durationFor returns 0 for every type under reduced motion", () => {
    for (const type of GAME_EVENT_TYPES) {
      expect(durationFor(type, true), type).toBe(0);
    }
  });

  it("prefersReducedMotion reads the media query", () => {
    expect(prefersReducedMotion()).toBe(false);
    setReducedMotion(true);
    expect(prefersReducedMotion()).toBe(true);
  });

  it("prefersReducedMotion tolerates a host without matchMedia", () => {
    const original = window.matchMedia;
    Object.defineProperty(window, "matchMedia", { writable: true, value: undefined });
    try {
      expect(prefersReducedMotion()).toBe(false);
    } finally {
      Object.defineProperty(window, "matchMedia", { writable: true, value: original });
    }
  });
});

/* Payload-dependent targets */

function handIds(view: PlayerView): string[] {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) throw new Error("the viewer's own hand should be full cards (SPEC §10.8)");
  return hand.map((c) => c.instanceId);
}

function faceUpBackrowIds(view: PlayerView): string[] {
  return view.you.backrow.flatMap((slot) =>
    slot !== null && slot.faceDown === false ? [slot.instanceId] : [],
  );
}

describe("R831003 KY's Papaya's curve", () => {
  it("R831003 curveDrawn draws the curve across the board", () => {
    const row = ANIMATIONS.curveDrawn;
    expect(row.animation).toBe("jk-curve-drawn");
    expect(row.durationMs).toBe(700);
    expect(row.fx).toEqual({ recipe: "curve" });
    expect(targetFor(SAMPLES.curveDrawn, fullBoardView())).toBe(testid.board);
    expect(animationsCss).toContain('[data-animating="curveDrawn"]');
  });
});

describe("R5045000 a damage pool's soak", () => {
  it("R5045000 damageNullified pulses the pool's card for 400 ms under the nullify recipe, else the hit's target", () => {
    const row = ANIMATIONS.damageNullified;
    expect(row.animation).toBe("jk-pool-pulse");
    expect(row.durationMs).toBe(400);
    expect(row.fx).toEqual({ recipe: "nullify" });
    const view = fullBoardView();
    expect(targetFor(SAMPLES.damageNullified, view)).toBe(testid.card("u7"));
    // A pool card the view does not show leaves the hit's target, a unit's or a hero's.
    expect(targetFor({ ...SAMPLES.damageNullified, instanceId: "hidden" }, view)).toBe(testid.card("u6"));
    expect(targetFor({ ...SAMPLES.damageNullified, instanceId: "hidden", targetId: "hero-p1" }, view)).toBe(testid.hero("you"));
    expect(animationsCss).toContain('[data-animating="damageNullified"]');
  });
});

describe("R3857000 a hero's kept Armor gain", () => {
  it("R3857000 armorGained ticks the named hero's badge for 300 ms under the armor recipe", () => {
    const row = ANIMATIONS.armorGained;
    expect(row.animation).toBe("jk-badge-tick");
    expect(row.durationMs).toBe(300);
    expect(row.fx).toEqual({ recipe: "armor" });
    expect(targetFor(SAMPLES.armorGained, fullBoardView())).toBe(testid.hero("opponent"));
    expect(targetFor({ ...SAMPLES.armorGained, player: "p1" }, fullBoardView())).toBe(testid.hero("you"));
    expect(animationsCss).toContain('[data-animating="armorGained"] .hero-armor');
  });
});

describe("R5183000 a wear of a hero's Armor", () => {
  it("R5183000 armorWorn ticks the named hero's badge for 300 ms with no effect of its own", () => {
    const row = ANIMATIONS.armorWorn;
    expect(row.animation).toBe("jk-badge-tick");
    expect(row.durationMs).toBe(300);
    expect(row.fx).toBeUndefined();
    expect(targetFor(SAMPLES.armorWorn, fullBoardView())).toBe(testid.hero("opponent"));
    expect(targetFor({ ...SAMPLES.armorWorn, player: "p1" }, fullBoardView())).toBe(testid.hero("you"));
    expect(animationsCss).toContain('[data-animating="armorWorn"] .hero-armor');
  });
});

describe("R3554005 the line to an enemy tile", () => {
  it("R3554005 lineDrawn draws the line across the board", () => {
    const row = ANIMATIONS.lineDrawn;
    expect(row.animation).toBe("jk-line-drawn");
    expect(row.durationMs).toBe(700);
    expect(row.fx).toEqual({ recipe: "line" });
    expect(targetFor(SAMPLES.lineDrawn, fullBoardView())).toBe(testid.board);
    expect(animationsCss).toContain('[data-animating="lineDrawn"]');
  });
});

describe("R1843000 R1843002 the two endings' rows", () => {
  it("R1843000 a vote flares its card, the agreement holds the banner, and R1843002 the fleer's hero fades out", () => {
    const view = fullBoardView();
    expect(ANIMATIONS.voteCast.animation).toBe("jk-radiant-pulse");
    expect(ANIMATIONS.votedOut).toMatchObject({ animation: "jk-banner", durationMs: 1200, fx: { recipe: "banner" } });
    expect(targetFor(SAMPLES.votedOut, view)).toBe(testid.banner);
    expect(ANIMATIONS.fled).toMatchObject({ animation: "jk-exile-fade", durationMs: 900, fx: { recipe: "banner" } });
    expect(targetFor({ type: "fled", player: view.viewer, opponent: "loss" }, view)).toBe(testid.hero("you"));
    // A voter the viewer cannot see flares the voted player's backrow instead.
    expect(targetFor({ ...SAMPLES.voteCast, player: view.viewer, instanceId: "nowhere" }, view)).toBe(animTestid.backrow("you"));
    for (const type of ["voteCast", "votedOut", "fled"] as const) {
      expect(animationsCss).toContain(`[data-animating="${type}"]`);
    }
  });
});

describe("target resolution", () => {
  const view: PlayerView = fullBoardView();
  const YOUR_UNIT = must(view.you.units[0], "your unit in lane 0").instanceId;
  const YOUR_UNIT_1 = must(view.you.units[1], "your unit in lane 1").instanceId;
  const YOUR_UNIT_2 = must(view.you.units[2], "your unit in lane 2").instanceId;
  const ENEMY_UNIT = must(view.opponent.units[0], "the opponent's unit in lane 0").instanceId;
  const HAND_CARD = must(handIds(view)[0], "a card in the viewer's hand");
  // The fixture's last face-up backrow slot is the viewer's own Trap, in lane 4.
  const YOUR_TRAP = must(faceUpBackrowIds(view).at(-1), "a face-up trap in the viewer's backrow");

  it("damage on a hero resolves to hero-<side>", () => {
    expect(targetFor({ type: "damage", sourceId: "u1", targetId: "hero-p1", amount: 3, combat: true }, view)).toBe(
      testid.hero("you"),
    );
    expect(targetFor({ type: "damage", sourceId: "u1", targetId: "hero-p2", amount: 3, combat: true }, view)).toBe(
      testid.hero("opponent"),
    );
  });

  it("damage reads a hero only from the engine's whole hero-<playerId> id, on a module imported afresh", async () => {
    const fresh = await freshAnimations();
    // An id that merely holds `hero-p1` or `hero-p2` names no hero, and this fixture renders no such card.
    for (const targetId of ["xhero-p1", "hero-p2x"]) {
      expect(fresh.targetFor({ type: "damage", sourceId: null, targetId, amount: 1, combat: false }, view), targetId).toBeNull();
    }
  });

  it("damage on a unit resolves to card-<targetId>", () => {
    expect(targetFor({ type: "damage", sourceId: null, targetId: ENEMY_UNIT, amount: 1, combat: false }, view)).toBe(
      testid.card(ENEMY_UNIT),
    );
    // An instance that is not on this seat's board resolves to nothing rather than a wrong element.
    expect(targetFor({ type: "damage", sourceId: null, targetId: "nope", amount: 1, combat: false }, view)).toBeNull();
  });

  it("healed on a hero resolves to hero-<side>", () => {
    expect(targetFor({ type: "healed", targetId: "hero-p2", amount: 5 }, view)).toBe(testid.hero("opponent"));
    expect(targetFor({ type: "healed", targetId: YOUR_UNIT_1, amount: 5 }, view)).toBe(testid.card(YOUR_UNIT_1));
  });

  it("B5 E9 a redirect and R1363 a hit the Armor took whole resolve a hero to hero-<side> and a unit to its card", () => {
    const redirect = { type: "redirected", what: "damage", fromId: "hero-p2", byInstanceId: "b5" } as const;
    expect(targetFor({ ...redirect, toId: "hero-p1" }, view)).toBe(testid.hero("you"));
    expect(targetFor({ ...redirect, toId: ENEMY_UNIT }, view)).toBe(testid.card(ENEMY_UNIT));
    const absorbed = { type: "damageAbsorbed", sourceId: ENEMY_UNIT, absorbed: 2, combat: true } as const;
    expect(targetFor({ ...absorbed, targetId: "hero-p1" }, view)).toBe(testid.hero("you"));
    expect(targetFor({ ...absorbed, targetId: YOUR_UNIT }, view)).toBe(testid.card(YOUR_UNIT));
  });

  it("summoned resolves to the landing zone", () => {
    expect(
      targetFor({ type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 3 }, view),
    ).toBe(testid.zone("you", "units", 3));
    expect(
      targetFor(
        { type: "summoned", player: "p2", instanceId: "c1", defId: "core-002", row: "backrow", lane: 0 },
        view,
      ),
    ).toBe(testid.zone("opponent", "backrow", 0));
  });

  it("controlChanged resolves to the new controller's zone", () => {
    expect(
      targetFor({ type: "controlChanged", instanceId: ENEMY_UNIT, controller: "p1", row: "units", lane: 4 }, view),
    ).toBe(testid.zone("you", "units", 4));
    expect(
      targetFor({ type: "controlChanged", instanceId: YOUR_UNIT_1, controller: "p2", row: "units", lane: 1 }, view),
    ).toBe(testid.zone("opponent", "units", 1));
  });

  it("locked resolves to the locked zone", () => {
    expect(targetFor({ type: "locked", player: "p1", row: "backrow", lane: 2 }, view)).toBe(
      testid.zone("you", "backrow", 2),
    );
    expect(targetFor({ type: "locked", player: "p2", row: "units", lane: 1 }, view)).toBe(
      testid.zone("opponent", "units", 1),
    );
  });

  it("manaChanged resolves to the right crystal tray", () => {
    expect(targetFor({ type: "manaChanged", player: "p1", current: 2, max: 4 }, view)).toBe(animTestid.mana("you"));
    expect(targetFor({ type: "manaChanged", player: "p2", current: 0, max: 3 }, view)).toBe(
      animTestid.mana("opponent"),
    );
  });

  it("turnStarted resolves to the banner for either player", () => {
    expect(targetFor({ type: "turnStarted", player: "p1", turn: 3 }, view)).toBe(testid.banner);
    expect(targetFor({ type: "turnStarted", player: "p2", turn: 4 }, view)).toBe(testid.banner);
    expect(targetFor({ type: "turnAutoEnded", player: "p2", turn: 4 }, view)).toBe(testid.banner);
  });

  it("drawOffered shows the toast on the opponent's seat only", () => {
    // p1 is the viewer: its own offer shows it no toast.
    expect(targetFor({ type: "drawOffered", player: "p1" }, view)).toBeNull();
    expect(targetFor({ type: "drawOffered", player: "p2" }, view)).toBe(animTestid.drawToast);
    expect(targetFor({ type: "drawAnswered", player: "p1", accept: true }, view)).toBe(animTestid.drawToast);
    expect(targetFor({ type: "drawAnswered", player: "p2", accept: false }, view)).toBe(animTestid.drawToast);
  });

  it("gameOver resolves to the result overlay", () => {
    expect(targetFor({ type: "gameOver", winner: "draw", reason: "turn-cap" }, view)).toBe(testid.result);
    expect(targetFor({ type: "gameOver", winner: "p2", reason: "concede" }, view)).toBe(testid.result);
  });

  it("promptOpened animates a modal only on the seat holding the prompt", () => {
    expect(targetFor({ type: "promptOpened", player: "p1", choiceId: "ch1", kind: "discover" }, view)).toBe(
      animTestid.prompt,
    );
    expect(targetFor({ type: "promptOpened", player: "p2", choiceId: "ch1", kind: "discover" }, view)).toBeNull();
    expect(targetFor({ type: "promptAnswered", player: "p1", choiceId: "ch1" }, view)).toBe(animTestid.prompt);
    expect(targetFor({ type: "promptAnswered", player: "p2", choiceId: "ch1" }, view)).toBeNull();
  });

  it("cardPlayed animates the viewer's hand card and the opponent's hand region", () => {
    expect(
      targetFor({ type: "cardPlayed", player: "p1", instanceId: HAND_CARD, defId: "core-002", costPaid: 1 }, view),
    ).toBe(testid.handCard(HAND_CARD));
    expect(
      targetFor({ type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "core-002", costPaid: 1 }, view),
    ).toBe(animTestid.hand("opponent"));
  });

  it("B5 E1 an announced card lifts the viewer's hand card, its hand while unrendered, and the opponent's hand region", () => {
    const announced = (player: PlayerId, instanceId: string): GameEvent => ({
      type: "cardAnnounced",
      player,
      instanceId,
      defId: "core-035",
      cardType: "Spell",
      costPaid: 1,
      targets: [],
    });
    expect(targetFor(announced("p1", HAND_CARD), view)).toBe(testid.handCard(HAND_CARD));
    expect(targetFor(announced("p1", "gone"), view)).toBe(animTestid.hand("you"));
    expect(targetFor(announced("p2", "hidden"), view)).toBe(animTestid.hand("opponent"));
  });

  it("R227 a trap set face-down animates its hand card, found by the id it had (formerId)", () => {
    expect(
      targetFor(
        { type: "cardPlayed", player: "p1", instanceId: "c99", defId: "core-041", costPaid: 1, formerId: HAND_CARD },
        view,
      ),
    ).toBe(testid.handCard(HAND_CARD));
  });

  it("piles stand in for cards that are not rendered", () => {
    expect(targetFor({ type: "drawn", player: "p2", instanceId: "zz", defId: "core-001" }, view)).toBe(
      animTestid.library("opponent"),
    );
    expect(targetFor({ type: "enteredGraveyard", instanceId: "zz", defId: "core-001", owner: "p1" }, view)).toBe(
      animTestid.graveyard("you"),
    );
    expect(targetFor({ type: "burned", instanceId: "zz", defId: "core-001", owner: "p2" }, view)).toBe(
      animTestid.hand("opponent"),
    );
    expect(targetFor({ type: "exiled", instanceId: "zz", defId: "core-001", owner: "p1" }, view)).toBe(
      animTestid.exile("you"),
    );
    expect(targetFor({ type: "shuffledIn", player: "p1", instanceId: "zz", defId: "core-001", position: 0 }, view)).toBe(
      animTestid.library("you"),
    );
    expect(targetFor({ type: "modifierChanged", player: "p2", modifierId: "m1", added: true }, view)).toBe(
      animTestid.modifiers("opponent"),
    );
  });

  it("B5 E1 a countered card goes to the pile it is sent to when it is not rendered", () => {
    const countered = { type: "countered", defId: "core-035", byInstanceId: "b5" } as const;
    expect(targetFor({ ...countered, player: "p1", instanceId: "gone", to: "exile" }, view)).toBe(animTestid.exile("you"));
    expect(targetFor({ ...countered, player: "p2", instanceId: "gone", to: "hand" }, view)).toBe(animTestid.hand("opponent"));
    expect(targetFor({ ...countered, player: "p1", instanceId: "gone", to: "graveyard" }, view)).toBe(
      animTestid.graveyard("you"),
    );
    expect(targetFor({ ...countered, player: "p1", instanceId: HAND_CARD, to: "exile" }, view)).toBe(testid.handCard(HAND_CARD));
  });

  it("§10.5 step 7, R17 a resolved permanent cues on its card while it is in play, anything else on its graveyard", () => {
    const resolved = { type: "cardResolved", player: "p1", defId: "core-084", costPaid: 1 } as const;
    expect(targetFor({ ...resolved, instanceId: YOUR_UNIT, permanent: true }, view)).toBe(testid.card(YOUR_UNIT));
    expect(targetFor({ ...resolved, instanceId: "gone", permanent: true }, view)).toBe(animTestid.graveyard("you"));
    // A Trap that fired still stands face-up in the backrow of the view before it, on its way to the graveyard.
    expect(targetFor({ ...resolved, instanceId: YOUR_TRAP, permanent: false }, view)).toBe(animTestid.graveyard("you"));
  });

  it("trapFired animates the trap's own card, and its zone when the viewer may not identify it", () => {
    expect(
      targetFor(
        { type: "trapFired", instanceId: YOUR_TRAP, defId: "core-084", controller: "p1", row: "backrow", lane: 2 },
        view,
      ),
    ).toBe(testid.card(YOUR_TRAP));
    // An opponent's set trap renders as `{ faceDown: true }` with no instanceId (SPEC §10.8, R33),
    // so there is no `card-<instanceId>` to animate — R154's `row`/`lane` name its zone instead.
    expect(
      targetFor(
        { type: "trapFired", instanceId: "secret", defId: "core-084", controller: "p2", row: "backrow", lane: 4 },
        view,
      ),
    ).toBe(testid.zone("opponent", "backrow", 4));
  });

  it("deradianted follows the zone in the payload, like radiantSet", () => {
    expect(
      targetFor(
        {
          type: "deradianted",
          instanceId: YOUR_UNIT_1,
          defId: "core-011",
          zone: { z: "field", player: "p1", row: "units", lane: 1 },
        },
        view,
      ),
    ).toBe(testid.card(YOUR_UNIT_1));
    expect(
      targetFor(
        { type: "deradianted", instanceId: "hidden", defId: "core-011", zone: { z: "hand", player: "p2" } },
        view,
      ),
    ).toBe(animTestid.hand("opponent"));
  });

  it("radiantSet follows the zone in the payload", () => {
    expect(
      targetFor(
        {
          type: "radiantSet",
          instanceId: YOUR_UNIT_1,
          defId: "core-011",
          zone: { z: "field", player: "p1", row: "units", lane: 1 },
        },
        view,
      ),
    ).toBe(testid.card(YOUR_UNIT_1));
    expect(
      targetFor(
        { type: "radiantSet", instanceId: "hidden", defId: "core-011", zone: { z: "hand", player: "p2" } },
        view,
      ),
    ).toBe(animTestid.hand("opponent"));
    expect(
      targetFor(
        { type: "radiantSet", instanceId: "hidden", defId: "core-011", zone: { z: "graveyard", player: "p1" } },
        view,
      ),
    ).toBe(animTestid.graveyard("you"));
    // A field card the board does not render pulses its zone, the viewer's own hand card itself, the other piles
    // their pile, and a card mid-resolution or gone the board.
    const zones: readonly (readonly [Zone, string, string])[] = [
      [{ z: "field", player: "p2", row: "backrow", lane: 2 }, "hidden", testid.zone("opponent", "backrow", 2)],
      [{ z: "hand", player: "p1" }, HAND_CARD, testid.handCard(HAND_CARD)],
      [{ z: "library", player: "p2" }, "hidden", animTestid.library("opponent")],
      [{ z: "exile", player: "p1" }, "hidden", animTestid.exile("you")],
      [{ z: "resolving", player: "p1" }, "hidden", testid.board],
      [{ z: "gone", player: "p2" }, "hidden", testid.board],
    ];
    for (const [zone, instanceId, expected] of zones) {
      expect(targetFor({ type: "radiantSet", instanceId, defId: "core-011", zone }, view), zone.z).toBe(expected);
    }
  });

  it("fused animates the first merging card that is on the board", () => {
    expect(
      targetFor({ type: "fused", instanceIds: ["gone", YOUR_UNIT_2], resultInstanceId: "c91", defId: "x" }, view),
    ).toBe(testid.card(YOUR_UNIT_2));
  });

  it("board-wide events animate the board", () => {
    expect(targetFor({ type: "rotated", direction: "left" }, view)).toBe(testid.board);
    expect(targetFor({ type: "swapped", what: "library" }, view)).toBe(testid.board);
  });

  it("R1855000 a board replacement animates the board for either side", () => {
    expect(targetFor({ type: "boardReplaced", player: "p1" }, view)).toBe(testid.board);
    expect(targetFor({ type: "boardReplaced", player: "p2" }, view)).toBe(testid.board);
    expect(animationsCss).toContain(`[data-animating="boardReplaced"]`);
  });

  it("turnEnded animates the end-turn button", () => {
    expect(targetFor({ type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 }, view)).toBe(testid.endTurn);
  });

  it("locateInstance finds units, face-up backrow and the viewer's hand, and nothing else", () => {
    expect(locateInstance(view, YOUR_UNIT)).toBe(testid.card(YOUR_UNIT));
    expect(locateInstance(view, ENEMY_UNIT)).toBe(testid.card(ENEMY_UNIT));
    expect(locateInstance(view, YOUR_TRAP)).toBe(testid.card(YOUR_TRAP));
    expect(locateInstance(view, HAND_CARD)).toBe(testid.handCard(HAND_CARD));
    expect(locateInstance(view, "nope")).toBeNull();
    // A face-down backrow slot carries no instanceId at all (SPEC §10.8).
    expect(locateInstance(baseView(), HAND_CARD)).toBeNull();
  });

  // NOT THE ASSERTION THAT MATTERS: nothing here renders, so this cannot prove a row's string names
  // an element (`modifierChanged` passed it while #77 Professor Curvature and #78 /fullsend were
  // invisible). The real assertion lives in `animation-targets.test.tsx`.
  it("resolves every event type's sample to its element, on a module imported afresh", async () => {
    const fresh = await freshAnimations();
    const actual = Object.fromEntries(GAME_EVENT_TYPES.map((t) => [t, fresh.targetFor(SAMPLES[t], view)]));
    expect(actual).toStrictEqual(SAMPLE_TARGETS);
  });

  it("names each region <region>-<side>, the prompt modal and the draw toast, on a module imported afresh", async () => {
    const { animTestid: ids } = await freshAnimations();
    const regions = ["hand", "library", "graveyard", "exile", "mana", "modifiers", "backrow"] as const;
    for (const side of ["you", "opponent"] as const) {
      expect(regions.map((region) => ids[region](side))).toEqual(regions.map((region) => `${region}-${side}`));
    }
    expect(ids.prompt).toBe("prompt-modal");
    expect(ids.drawToast).toBe("draw-toast");
  });
});

/* Planning and the cardPlayed + summoned collapse */

describe("planEntries", () => {
  const view: PlayerView = fullBoardView();

  it("plays cardPlayed + summoned for the same card as one motion", () => {
    const events: GameEvent[] = [
      { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
      { type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 2 },
    ];
    const entries = planEntries(events, view, false);

    expect(entries).toHaveLength(1);
    const entry = entries[0] as AnimationEntry;
    expect(entry.events).toHaveLength(2);
    expect(entry.type).toBe("cardPlayed");
    // One motion, one span of time: the pair takes the `cardPlayed` duration, not the sum.
    expect(entry.durationMs).toBe(BUILD_DURATIONS.cardPlayed);
    // The card leaving the hand and scaling into the zone are two halves of the same motion.
    expect([...entry.frames]).toEqual([
      [testid.handCard("c1"), "cardPlayed"],
      [testid.zone("you", "units", 2), "summoned"],
    ]);
  });

  it("does not collapse a summoned for a different card", () => {
    const entries = planEntries(
      [
        { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
        { type: "summoned", player: "p1", instanceId: "other", defId: "core-002", row: "units", lane: 2 },
      ],
      view,
      false,
    );
    expect(entries).toHaveLength(2);
    expect(entries.map((e) => e.durationMs)).toEqual([BUILD_DURATIONS.cardPlayed, BUILD_DURATIONS.summoned]);
  });

  it("does not collapse a summoned that is not immediately after its play", () => {
    const entries = planEntries(
      [
        { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
        { type: "manaChanged", player: "p1", current: 1, max: 4 },
        { type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 2 },
      ],
      view,
      false,
    );
    expect(entries).toHaveLength(3);
  });

  it("collapses a bare summoned (Recruit, Reborn, a token) into its own entry", () => {
    const entries = planEntries(
      [{ type: "summoned", player: "p2", instanceId: "t1", defId: "token-sheep", row: "units", lane: 0 }],
      view,
      false,
    );
    expect(entries).toHaveLength(1);
    expect(entries[0]?.durationMs).toBe(BUILD_DURATIONS.summoned);
  });

  it("zeroes every duration under reduced motion", () => {
    for (const entry of planEntries(longStream(2), view, true)) {
      expect(entry.durationMs, entry.type).toBe(0);
    }
  });

  it("R2657001 a Field Trap firing again plays no reveal: an activation's flare on its card, where a first firing flips", () => {
    // The fixture's face-up Field Trap stands in the viewer's backrow lane 1; core-018 is Bread and Butter, a Field Trap.
    const trap = must(faceUpBackrowIds(view)[1], "the viewer's face-up Field Trap");
    const first: GameEvent = { type: "trapFired", instanceId: trap, defId: "core-018", controller: "p1", row: "backrow", lane: 1 };
    const again: GameEvent = { ...first, again: true };
    expect(firesAgain(first)).toBe(false);
    expect(firesAgain(again)).toBe(true);

    const [flip, flare] = planEntries([first, again], view, false);
    // The first firing is the reveal: the flip and its hold on the card.
    expect(flip?.type).toBe("trapFired");
    expect(flip?.durationMs).toBe(BUILD_DURATIONS.trapFired);
    expect([...(flip?.frames ?? [])]).toEqual([[testid.card(trap), "trapFired"]]);
    // The second reveals nothing: the card flares as an activated one does, for an activation's time.
    expect(flare?.events).toEqual([again]);
    expect(flare?.type).toBe("activated");
    expect(flare?.durationMs).toBe(BUILD_DURATIONS.activated);
    expect([...(flare?.frames ?? [])]).toEqual([[testid.card(trap), "activated"]]);
    expect(planEntries([again], view, true)[0]?.durationMs).toBe(0);
  });
});

/* The runner */

describe("createAnimationQueue", () => {
  const view: PlayerView = fullBoardView();

  it("drains a full game's event queue synchronously under reduced motion", () => {
    setReducedMotion(true);
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, onSettled });

    const events = longStream(6); // Every event type six times over.
    expect(events.length).toBeGreaterThanOrEqual(200);

    queue.enqueue(events, view);

    // Everything happened inside `enqueue` (BUILD M5-T4 acceptance).
    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.pending()).toBe(0);
    expect(queue.inFlight()).toBeNull();
    expect(queue.animating().size).toBe(0);
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(1);
  });

  it("reads prefers-reduced-motion from the media query when not told", () => {
    setReducedMotion(true);
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule });
    queue.enqueue(ALL_SAMPLES, view);
    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.idle()).toBe(true);
  });

  it("schedules once per entry, with that entry's duration", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });

    const events: GameEvent[] = [
      { type: "manaChanged", player: "p1", current: 1, max: 4 },
      { type: "damage", sourceId: "u1", targetId: "u6", amount: 2, combat: true },
      { type: "turnStarted", player: "p1", turn: 4 },
    ];
    queue.enqueue(events, view);

    // The head starts immediately; each later entry is scheduled as the one before it finishes.
    expect(clock.calls.map((c) => c.ms)).toEqual([BUILD_DURATIONS.manaChanged]);
    clock.tick();
    expect(clock.calls.map((c) => c.ms)).toEqual([BUILD_DURATIONS.damage]);
    clock.tick();
    expect(clock.calls.map((c) => c.ms)).toEqual([BUILD_DURATIONS.turnStarted]);
    clock.tick();

    expect(clock.schedule).toHaveBeenCalledTimes(3);
    expect(clock.schedule.mock.calls.map((c) => c[1])).toEqual([
      BUILD_DURATIONS.manaChanged,
      BUILD_DURATIONS.damage,
      BUILD_DURATIONS.turnStarted,
    ]);
    expect(queue.idle()).toBe(true);
  });

  it("schedules exactly one timer per non-zero-duration entry over a long stream", () => {
    const clock = fakeClock();
    // The burst budget is lifted so the BUILD M5-T4 durations are the ones scheduled; the test
    // below pins what it does to a stream this long.
    const queue = createAnimationQueue({
      schedule: clock.schedule,
      reducedMotion: false,
      burstBudgetMs: Number.POSITIVE_INFINITY,
    });
    const events = longStream(3);
    // #3347: the action's last shuffle holds for its deck's riffle too, which `riffleEntries` adds.
    const entries = riffleEntries(planEntries(events, view, false), { reduced: false, speed: 1 });
    const timed = entries.filter((e) => e.durationMs > 0);

    queue.enqueue(events, view);
    clock.flush();

    expect(clock.schedule).toHaveBeenCalledTimes(timed.length);
    expect(clock.schedule.mock.calls.map((c) => c[1])).toEqual(timed.map((e) => e.durationMs));
    expect(queue.idle()).toBe(true);
  });

  it("plays a burst too long for the budget proportionally faster, never below the floor", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });
    const events = longStream(3);
    // #3347: the action's last shuffle holds for its deck's riffle too, which `riffleEntries` adds.
    const timed = riffleEntries(planEntries(events, view, false), { reduced: false, speed: 1 }).filter((e) => e.durationMs > 0);
    const planned = timed.reduce((sum, e) => sum + e.durationMs, 0);
    expect(planned, "this stream is well past the budget").toBeGreaterThan(BURST_BUDGET_MS);

    queue.enqueue(events, view);
    clock.flush();

    const scheduled = clock.schedule.mock.calls.map((call) => Number(call[1]));
    // Still one timer per entry: the budget shortens entries, it never drops one.
    expect(scheduled).toHaveLength(timed.length);
    for (const [index, ms] of scheduled.entries()) {
      expect(ms, "no entry is lengthened").toBeLessThanOrEqual(timed[index]?.durationMs ?? 0);
      expect(ms, "and none is squeezed below the floor").toBeGreaterThanOrEqual(MIN_ENTRY_MS);
    }
    // R2652001: a batch of coins or dice is pinned, keeping its time out of the budget, as a cast is;
    // R10019000: so is a Heroic pop-up, which also starts a segment with a budget of its own.
    const pinned = timed.flatMap((entry, index) => (entry.type === "rolled" || entry.heroic === true ? [index] : []));
    expect(pinned.length, "the stream holds rolls").toBeGreaterThan(0);
    for (const index of pinned) expect(scheduled[index]).toBe(timed[index]?.durationMs);
    const starts = [0, ...timed.flatMap((entry, index) => (entry.heroic === true ? [index] : []))];
    expect(starts.length, "the stream holds a Heroic pop-up").toBeGreaterThan(1);
    for (const [n, start] of starts.entries()) {
      const end = starts[n + 1] ?? scheduled.length;
      const squeezed = scheduled.slice(start, end).filter((_, index) => !pinned.includes(start + index));
      // The floor is what a segment of this length costs; without it the budget would be exact.
      expect(squeezed.reduce((sum, ms) => sum + ms, 0)).toBeLessThanOrEqual(
        Math.max(BURST_BUDGET_MS, squeezed.length * MIN_ENTRY_MS),
      );
    }
    expect(queue.idle()).toBe(true);
  });

  it("leaves a burst inside the budget at the BUILD durations", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });

    queue.enqueue(
      [
        { type: "attackDeclared", attackerId: "u1", targetId: "u6", forced: false },
        { type: "damage", sourceId: "u1", targetId: "u6", amount: 2, combat: true },
      ],
      view,
    );
    clock.flush();

    // R10182000: the lunge hands over to the hit on its contact.
    expect(clock.schedule.mock.calls.map((call) => call[1])).toEqual([
      Math.round(FX_LUNGE_CONTACT_AT * BUILD_DURATIONS.attackDeclared),
      // The attacker home, then the rest of the hit.
      BUILD_DURATIONS.attackDeclared - Math.round(FX_LUNGE_CONTACT_AT * BUILD_DURATIONS.attackDeclared),
      BUILD_DURATIONS.damage - (BUILD_DURATIONS.attackDeclared - Math.round(FX_LUNGE_CONTACT_AT * BUILD_DURATIONS.attackDeclared)),
    ]);
  });

  it("reports testid → eventType while an entry is in flight", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });

    queue.enqueue(
      [
        { type: "damage", sourceId: "u1", targetId: "u6", amount: 2, combat: true },
        { type: "locked", player: "p1", row: "backrow", lane: 3 },
      ],
      view,
    );

    expect([...queue.animating()]).toEqual([[testid.card("u6"), "damage"]]);
    expect(queue.pending()).toBe(1);

    clock.tick();
    expect([...queue.animating()]).toEqual([[testid.zone("you", "backrow", 3), "locked"]]);

    clock.tick();
    expect(queue.animating().size).toBe(0);
  });

  it("reports both halves of the collapsed play while the one motion is in flight", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });

    queue.enqueue(
      [
        { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
        { type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 2 },
      ],
      view,
    );

    expect(clock.schedule).toHaveBeenCalledTimes(1);
    expect(clock.schedule.mock.calls[0]?.[1]).toBe(BUILD_DURATIONS.cardPlayed);
    expect([...queue.animating()]).toEqual([
      [testid.handCard("c1"), "cardPlayed"],
      [testid.zone("you", "units", 2), "summoned"],
    ]);
    expect(queue.inFlight()?.events).toHaveLength(2);

    clock.tick();
    expect(queue.idle()).toBe(true);
  });

  it("skips zero-duration entries without a timer (gameOver)", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled });

    queue.enqueue([{ type: "gameOver", winner: "p1", reason: "hero-death" }], view);

    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(1);
  });

  it("an unknown event type plans a zero-duration, frameless entry and the queue runs past it", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled });
    // Issue #769: a tab left open on an older build can receive a type a newer patch added.
    const unknown = { type: "not_a_real_event" } as unknown as GameEvent;
    const events: GameEvent[] = [
      { type: "manaChanged", player: "p1", current: 1, max: 4 },
      unknown,
      { type: "turnStarted", player: "p1", turn: 4 },
    ];

    const entries = planEntries(events, view, false);
    expect(entries.map((e) => e.durationMs)).toEqual([BUILD_DURATIONS.manaChanged, 0, BUILD_DURATIONS.turnStarted]);
    expect(entries[1]?.frames.size).toBe(0);
    expect(targetFor(unknown, view)).toBeNull();
    expect(durationFor(unknown.type, false)).toBe(0);

    queue.enqueue(events, view);
    clock.flush();

    // The unknown entry is skipped without a timer, like gameOver.
    expect(clock.schedule.mock.calls.map((c) => c[1])).toEqual([
      BUILD_DURATIONS.manaChanged,
      BUILD_DURATIONS.turnStarted,
    ]);
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(1);
  });

  it("notifies subscribers on every change and unsubscribes", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });
    const seen: number[] = [];
    const off = queue.subscribe(() => {
      seen.push(queue.animating().size);
    });

    queue.enqueue([{ type: "manaChanged", player: "p1", current: 1, max: 4 }], view);
    expect(seen).toEqual([1]);
    clock.tick();
    expect(seen).toEqual([1, 0]);

    off();
    queue.enqueue([{ type: "manaChanged", player: "p1", current: 0, max: 4 }], view);
    expect(seen).toEqual([1, 0]);
  });

  it("drain finishes everything at once and stale timers cannot resurrect it", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled });

    queue.enqueue(longStream(1), view);
    expect(queue.pending()).toBeGreaterThan(0);

    queue.drain();
    expect(queue.pending()).toBe(0);
    expect(queue.animating().size).toBe(0);
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(1);

    // The timer left over from the entry that was in flight is a no-op.
    const before = clock.schedule.mock.calls.length;
    clock.flush();
    expect(clock.schedule.mock.calls.length).toBe(before);
    expect(queue.idle()).toBe(true);
  });

  it("reset clears the queue without firing onSettled", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled });

    queue.enqueue(longStream(1), view);
    queue.reset();

    expect(queue.idle()).toBe(true);
    expect(onSettled).not.toHaveBeenCalled();
  });

  it("appends a second batch behind the one in flight", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });

    queue.enqueue([{ type: "turnStarted", player: "p1", turn: 1 }], view);
    queue.enqueue([{ type: "turnEnded", player: "p1", turn: 1, unspentMana: 0 }], view);

    expect(queue.pending()).toBe(1);
    expect(queue.inFlight()?.type).toBe("turnStarted");
    clock.tick();
    expect(queue.inFlight()?.type).toBe("turnEnded");
    clock.tick();
    expect(queue.idle()).toBe(true);
  });

  it("defaults its timer to setTimeout", async () => {
    vi.useFakeTimers();
    try {
      const onSettled = vi.fn();
      const queue = createAnimationQueue({ reducedMotion: false, onSettled });
      queue.enqueue([{ type: "manaChanged", player: "p1", current: 1, max: 4 }], view);
      expect(queue.animating().size).toBe(1);
      await vi.advanceTimersByTimeAsync(BUILD_DURATIONS.manaChanged);
      expect(queue.idle()).toBe(true);
      expect(onSettled).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });
});

/* newEventsSince: the part of a view's window the runner has not been given.
 * R97 redacts the whole window again for every view, judging each card by where it sits now, so an
 * event two successive views share can read differently in each.
 */

describe("newEventsSince", () => {
  const turn: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
  const mana: GameEvent = { type: "manaChanged", player: "p2", current: 4, max: 4 };
  const hiddenDraw: GameEvent = { type: "drawn", player: "p2", instanceId: HIDDEN_ID, defId: HIDDEN_ID };
  const namedDraw: GameEvent = { type: "drawn", player: "p2", instanceId: "c26", defId: "core-004" };
  const play: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "c26", defId: "core-004", costPaid: 3 };
  const land: GameEvent = { type: "summoned", player: "p2", instanceId: "c26", defId: "core-004", row: "units", lane: 1 };
  /** Every event the next view shares with the last one, as a fresh copy (views never share objects). */
  const again = (events: readonly GameEvent[]): GameEvent[] => events.map((event) => ({ ...event }));

  it("hands over only the new action when the next view names a card the window drew face-down (R97)", () => {
    const prev = [turn, mana, hiddenDraw];
    const next = [...again([turn, mana]), namedDraw, play, land];

    const fresh = newEventsSince(prev, next);

    expect(fresh).toEqual([play, land]);
    // The very objects of the newer window, so the sound director can match the runner's entries.
    expect(fresh[0]).toBe(next[3]);
    expect(planEntries(fresh, baseView(), false).map((entry) => entry.type)).toEqual(["cardPlayed"]);
  });

  it("hands over only the new action when the next view hides a card the window named (R97, R177, R227)", () => {
    const resolved: GameEvent = { type: "cardResolved", player: "p1", instanceId: "c7", defId: "core-031", permanent: false, costPaid: 2, radiant: true };
    const set: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "c9", defId: "core-041", costPaid: 1, formerId: "c3" };
    const buff: GameEvent = { type: "buffed", instanceId: "c7", attack: 2, health: 1 };
    const discount: GameEvent = { type: "costChanged", instanceId: "c7", cost: 1 };
    const radiant: GameEvent = { type: "radiantSet", instanceId: "c7", defId: "core-031", zone: { z: "hand", player: "p1" } };
    const kill: GameEvent = { type: "destroyed", instanceId: "u4", defId: "core-004", owner: "p2", controller: "p2", attack: 3, maxHealth: 4, killerId: "c7" };
    const prev = [resolved, set, buff, discount, radiant, kill];
    // The other seat's copies, once #31 has gone back to p1's hand and the trap sits face-down.
    const redacted: GameEvent[] = [
      { type: "cardResolved", player: "p1", instanceId: HIDDEN_ID, defId: HIDDEN_ID, permanent: false, costPaid: 2 },
      { type: "cardPlayed", player: "p1", instanceId: HIDDEN_ID, defId: HIDDEN_ID, costPaid: 1 },
      { type: "buffed", instanceId: HIDDEN_ID, attack: 0, health: 0 },
      { type: "costChanged", instanceId: HIDDEN_ID, cost: -1 },
      { type: "radiantSet", instanceId: HIDDEN_ID, defId: HIDDEN_ID, zone: { z: "hand", player: "p1" } },
      { ...kill, killerId: HIDDEN_ID },
    ];
    const ended: GameEvent = { type: "turnEnded", player: "p1", turn: 5, unspentMana: 0 };

    expect(newEventsSince(prev, [...redacted, ended])).toEqual([ended]);
    expect(newEventsSince(redacted, [...again(prev), ended])).toEqual([ended]);
  });

  it("follows the window as it slides, with a rewritten event inside the overlap", () => {
    const prev = [turn, mana, hiddenDraw, { type: "manaChanged", player: "p2", current: 1, max: 4 } satisfies GameEvent];
    const next = [...again(prev.slice(2)).map((event) => (event.type === "drawn" ? namedDraw : event)), play, land];

    expect(newEventsSince(prev, next)).toEqual([play, land]);
  });

  it("still tells two different occurrences apart", () => {
    expect(sameOccurrence(hiddenDraw, namedDraw)).toBe(true);
    expect(sameOccurrence(namedDraw, hiddenDraw)).toBe(true);
    expect(sameOccurrence(hiddenDraw, { ...namedDraw, player: "p1" }), "another player's draw").toBe(false);
    expect(sameOccurrence(hiddenDraw, { ...namedDraw, type: "addedToHand" }), "another event").toBe(false);
    expect(sameOccurrence(mana, { ...mana, current: 3 }), "another amount").toBe(false);
    expect(sameOccurrence(turn, { ...turn, turn: 5 }), "another turn").toBe(false);
    // A card both copies can read keeps every field R97 would otherwise rewrite.
    expect(sameOccurrence({ type: "buffed", instanceId: "c7", attack: 2, health: 1 }, { type: "buffed", instanceId: "c7", attack: 1, health: 1 })).toBe(false);
    expect(sameOccurrence({ type: "costChanged", instanceId: "c7", cost: 1 }, { type: "costChanged", instanceId: "c7", cost: 2 })).toBe(false);
    expect(sameOccurrence(play, { ...play, formerId: "c3" })).toBe(false);
    // R97 rewrites only what `redactEvent` rewrites: a hidden `destroyed` keeps its stats.
    const kill: GameEvent = { type: "destroyed", instanceId: "u4", defId: "core-004", owner: "p2", controller: "p2", attack: 3, maxHealth: 4, killerId: null };
    expect(sameOccurrence({ ...kill, instanceId: HIDDEN_ID, defId: HIDDEN_ID }, kill)).toBe(true);
    expect(sameOccurrence({ ...kill, instanceId: HIDDEN_ID, defId: HIDDEN_ID, attack: 0 }, kill)).toBe(false);
    // An event naming no card by `instanceId` has nothing R97 rewrites but its ids.
    expect(sameOccurrence(
      { type: "damage", sourceId: HIDDEN_ID, targetId: "hero-p1", amount: 2, combat: false },
      { type: "damage", sourceId: "c7", targetId: "hero-p1", amount: 3, combat: false },
    )).toBe(false);
    // `undefined` is absent, as JSON would carry it.
    expect(sameOccurrence(play, { ...play, x: undefined })).toBe(true);
  });

  it("finds nothing new in the same window, and all of it when the windows share nothing", () => {
    expect(newEventsSince([turn, mana], again([turn, mana]))).toEqual([]);
    expect(newEventsSince([], [turn, mana])).toEqual([turn, mana]);
    const ended: GameEvent = { type: "turnEnded", player: "p2", turn: 4, unspentMana: 0 };
    expect(newEventsSince([ended], [turn, mana])).toEqual([turn, mana]);
  });
});

describe("R10182000 the lunge hands over to the hit on its contact", () => {
  const view = fullBoardView();
  const attack = (attackerId = "u1", targetId = "u6"): GameEvent => ({ type: "attackDeclared", attackerId, targetId, forced: false });
  const hit = (sourceId: string, targetId: string): GameEvent => ({ type: "damage", sourceId, targetId, amount: 2, combat: true });
  const dies = (instanceId: string): GameEvent => ({
    type: "destroyed",
    instanceId,
    defId: "core-019",
    owner: "p2",
    controller: "p2",
    attack: 1,
    maxHealth: 1,
    killerId: null,
  });
  const hook: GameEvent = { type: "hookResolving", sourceId: "u6", defId: "core-019", controller: "p2", hook: "death" };
  const CONTACT = Math.round(FX_LUNGE_CONTACT_AT * 700);

  function queued(events: readonly GameEvent[], reducedMotion = false) {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion });
    queue.enqueue([...events], view);
    return { clock, queue };
  }

  /** Every entry's scheduled time, in order. */
  function lengths(events: readonly GameEvent[]): number[] {
    const { clock } = queued(events);
    clock.flush();
    return clock.schedule.mock.calls.map((call) => Number(call[1]));
  }

  const total = (ms: readonly number[]): number => ms.reduce((sum, n) => sum + n, 0);

  it("R10182000 the hit starts on the contact and the attacker goes home under it", () => {
    expect(CONTACT).toBe(460);
    const { clock, queue } = queued([attack(), hit("u1", "u6")]);
    expect(clock.calls[0]?.ms).toBe(CONTACT);
    expect(queue.animating().get(testid.card("u1"))).toBe("attackDeclared");
    clock.tick();
    expect(queue.inFlight()?.type).toBe("damage");
    // The attacker is still marked, so its CSS motion runs on without restarting.
    expect(queue.animating().get(testid.card("u1"))).toBe("attackDeclared");
    expect(queue.animating().get(testid.card("u6"))).toBe("damage");
    // Home 240 ms in, it loses its mark while the hit plays out.
    expect(clock.calls[0]?.ms).toBe(700 - CONTACT);
    clock.tick();
    expect(queue.inFlight()?.type).toBe("damage");
    expect(queue.animating().get(testid.card("u1"))).toBeUndefined();
    expect(queue.animating().get(testid.card("u6"))).toBe("damage");
    expect(clock.calls[0]?.ms).toBe(300 - (700 - CONTACT));
    clock.tick();
    expect(queue.idle()).toBe(true);
  });

  it.each([
    ["in one batch", false],
    ["in two", true],
  ])("R10182000 a Unit that attacks twice, %s, loses its mark between its lunges, so the second moves", (_, split) => {
    const events = [attack(), hit("u1", "u6")];
    const { clock, queue } = queued(split ? events : [...events, ...events]);
    const seen: (string | undefined)[] = [];
    const note = (): void => {
      const mark = queue.animating().get(testid.card("u1"));
      if (seen.length === 0 || seen.at(-1) !== mark) seen.push(mark);
    };
    note();
    queue.subscribe(note);
    // The second view arrives while the first hit is still playing.
    if (split) {
      clock.tick();
      queue.enqueue([...events], view);
    }
    clock.flush();
    expect(seen).toEqual(["attackDeclared", undefined, "attackDeclared", undefined]);
  });

  it("R10182000 a lunge plays whole when nothing timed follows, the next entry frames the attacker, or it is too short", () => {
    expect(lengths([attack()])).toEqual([700]);
    // A strike back first: the attacker is hit, so its own motion would replace the lunge.
    expect(lengths([attack(), hit("u6", "u1")])).toEqual([700, 300]);
    // 150 ms is shorter than the 240 ms way home.
    expect(lengths([attack(), { type: "manaChanged", player: "p1", current: 1, max: 2 }])).toEqual([700, 150]);
  });

  it("R10182000 of two lunges in a row, the first attacker goes home under the second", () => {
    const { clock, queue } = queued([attack("u1", "hero-p2"), attack("u2"), hit("u2", "u6")]);
    expect(clock.calls[0]?.ms).toBe(CONTACT);
    clock.tick();
    expect(queue.inFlight()?.type).toBe("attackDeclared");
    expect(queue.animating().get(testid.card("u1"))).toBe("attackDeclared");
    expect(queue.animating().get(testid.card("u2"))).toBe("attackDeclared");
    // The first is home before the second reaches its contact.
    expect(clock.calls[0]?.ms).toBe(700 - CONTACT);
    clock.tick();
    expect(queue.animating().get(testid.card("u1"))).toBeUndefined();
    expect(queue.animating().get(testid.card("u2"))).toBe("attackDeclared");
    expect(clock.calls[0]?.ms).toBe(CONTACT - (700 - CONTACT));
    clock.tick();
    expect(queue.inFlight()?.type).toBe("damage");
    expect(queue.animating().get(testid.card("u2"))).toBe("attackDeclared");
  });

  it("R10182000 a hook's zero-length marker does not break the handover", () => {
    expect(lengths([attack(), hook, hit("u1", "u6")])).toEqual([CONTACT, 240, 60]);
  });

  it("R10182000 an attack and an attack that kills take these lengths", () => {
    // Before this ruling: 650, 950, 1,450 and 1,150 ms (a 350 ms lunge played whole).
    const gone: GameEvent = { type: "enteredGraveyard", instanceId: "u6", defId: "core-019", owner: "p2" };
    expect(total(lengths([attack("u1", "hero-p2"), hit("u1", "hero-p2")]))).toBe(760); // hits a hero
    expect(total(lengths([attack(), hit("u1", "u6"), hit("u6", "u1")]))).toBe(1_060); // a trade both survive
    expect(total(lengths([attack(), hit("u1", "u6"), hit("u6", "u1"), dies("u6"), gone]))).toBe(1_560); // a kill, struck back
    expect(total(lengths([attack(), hit("u1", "u6"), dies("u6"), gone]))).toBe(1_260); // a Ranged kill
  });

  it("R10182000 reduced motion schedules nothing", () => {
    const { clock, queue } = queued([attack(), hit("u1", "u6")], true);
    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.idle()).toBe(true);
  });
});
