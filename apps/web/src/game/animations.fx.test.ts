// https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, behaviors B1 to B5: the animation table's `fx` column, the runner's
// lifecycle signals, and the viewer's effects-speed and reduce settings (R201).
//
// `animations.test.ts` is B3's real proof. Settings are injected through the queue's `settings` option, never
// by mutating the global store, and `fakeClock` is a local copy of `animations.test.ts`'s (not exported).

import { GAME_EVENT_TYPES, type GameEvent, type GameEventType } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  ANIMATIONS,
  BURST_BUDGET_MS,
  MIN_ENTRY_MS,
  createAnimationQueue,
  planEntries,
  reducedMotionNow,
  scaleForSpeed,
  targetFor,
  type AnimationQueue,
  type RunnerSignal,
} from "./animations.ts";
import { testid } from "./contract.ts";
import { FX_SETTINGS_KEY } from "../fx/constants.ts";
import { DEFAULT_FX_SETTINGS, resetFxSettingsForTests, type FxSettings } from "../fx/settings.ts";
import { fullBoardView } from "../test/fixtures.ts";
import { setReducedMotion } from "../test/setup.ts";

function clearStorage(): void {
  try {
    window.localStorage.clear();
  } catch {
    // A test that broke storage restores it itself.
  }
}

beforeEach(() => {
  clearStorage();
  resetFxSettingsForTests();
});

afterEach(() => {
  setReducedMotion(false);
  clearStorage();
  resetFxSettingsForTests();
});

/* Fixtures */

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
    scheduled(): number[] {
      return schedule.mock.calls.map((call) => Number(call[1]));
    },
  };
}

type Motion = Pick<FxSettings, "speed" | "motion">;

function at(speed: number, motion: FxSettings["motion"] = "system"): () => Motion {
  return () => ({ speed, motion });
}

const MANA: GameEvent = { type: "manaChanged", player: "p1", current: 1, max: 4 };
const DAMAGE: GameEvent = { type: "damage", sourceId: "u1", targetId: "u6", amount: 2, combat: true };
const TRAP: GameEvent = { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 2 };
const TURN_STARTED: GameEvent = { type: "turnStarted", player: "p1", turn: 4 };
const TURN_AUTO_ENDED: GameEvent = { type: "turnAutoEnded", player: "p1", turn: 4 };
const TURN_ENDED: GameEvent = { type: "turnEnded", player: "p1", turn: 4, unspentMana: 0 };
const GAME_OVER: GameEvent = { type: "gameOver", winner: "p1", reason: "hero-death" };

/** One event of every type, copied in spirit from `animations.test.ts`. */
const SAMPLES: { [K in GameEventType]: Extract<GameEvent, { type: K }> } = {
  cardPlayed: { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-002", costPaid: 1 },
  cardResolved: { type: "cardResolved", player: "p1", instanceId: "c1", defId: "core-002", permanent: true, costPaid: 1 },
  summoned: { type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 2 },
  damage: { type: "damage", sourceId: "u1", targetId: "hero-p2", amount: 4, combat: true },
  healthLost: { type: "healthLost", player: "p1", amount: 3 },
  healed: { type: "healed", targetId: "hero-p1", amount: 2 },
  divineShieldLost: { type: "divineShieldLost", instanceId: "u6" },
  destroyed: { type: "destroyed", instanceId: "u1", defId: "core-004", owner: "p1", controller: "p1", attack: 2, maxHealth: 3, killerId: "u6" },
  enteredGraveyard: { type: "enteredGraveyard", instanceId: "u1", defId: "core-004", owner: "p1" },
  exiled: { type: "exiled", instanceId: "u2", defId: "core-011", owner: "p1" },
  bounced: { type: "bounced", instanceId: "u3", defId: "core-017", owner: "p1" },
  burned: { type: "burned", instanceId: "cX", defId: "core-041", owner: "p2" },
  fatigue: { type: "fatigue", player: "p1", count: 2, amount: 2 },
  libraryOverflow: { type: "libraryOverflow", player: "p2", instanceId: "cV", defId: "core-090-1", outcome: "graveyard" },
  discarded: { type: "discarded", instanceId: "c11", defId: "core-002", owner: "p1" },
  drawn: { type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" },
  addedToHand: { type: "addedToHand", player: "p2", instanceId: "cZ", defId: "core-060" },
  shuffledIn: { type: "shuffledIn", player: "p1", instanceId: "cW", defId: "core-070", position: 3 },
  buffed: { type: "buffed", instanceId: "u2", attack: 1, health: 1 },
  keywordGranted: { type: "keywordGranted", instanceId: "u2", keyword: { kind: "Taunt" } },
  counterChanged: { type: "counterChanged", instanceId: "u2", counter: "plague", value: 3 },
  costChanged: { type: "costChanged", instanceId: "c11", cost: 0 },
  modifierChanged: { type: "modifierChanged", player: "p2", modifierId: "m4", added: true },
  radiantSet: { type: "radiantSet", instanceId: "u3", defId: "core-017", zone: { z: "field", player: "p1", row: "units", lane: 2 } },
  deradianted: { type: "deradianted", instanceId: "u3", defId: "core-017", zone: { z: "field", player: "p1", row: "units", lane: 2 } },
  transformed: { type: "transformed", instanceId: "u3", fromDefId: "core-017", toDefId: "token-sheep", newInstanceId: "c90" },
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
  manaSpent: { type: "manaSpent", player: "p1", amount: 2, for: "activate" },
  turnStarted: { type: "turnStarted", player: "p1", turn: 3 },
  turnEnded: { type: "turnEnded", player: "p1", turn: 3, unspentMana: 2 },
  turnAutoEnded: { type: "turnAutoEnded", player: "p1", turn: 3 },
  promptOpened: { type: "promptOpened", player: "p1", choiceId: "ch1", kind: "discover" },
  promptAnswered: { type: "promptAnswered", player: "p1", choiceId: "ch1" },
  drawOffered: { type: "drawOffered", player: "p2" },
  drawAnswered: { type: "drawAnswered", player: "p1", accept: false },
  emoted: { type: "emoted", player: "p1", emote: "greetings" },
  gameOver: { type: "gameOver", winner: "p1", reason: "hero-death" },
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
  lineDrawn: { type: "lineDrawn", player: "p1", cells: [{ player: "p1", row: "units", lane: 1 }, { player: "p2", row: "units", lane: 3 }] },
  autopilotEngaged: { type: "autopilotEngaged", player: "p1", turn: 9 },
  awakened: { type: "awakened", player: "p1", instanceId: "u1", defId: "core-008" },
  evolved: { type: "evolved", player: "p1", instanceId: "u1", defId: "core-008" },
  traded: { type: "traded", player: "p1" },
  disenchanted: { type: "disenchanted", player: "p1", instanceId: "c11", defId: "core-002" },
  // Issue #1840 (Credits, R1840005); its Resources are hand cards since #2250 (R2250000).
  marketCreditsChanged: { type: "marketCreditsChanged", player: "p1", value: 2 },
  marketBought: { type: "marketBought", player: "p1", instanceId: "m1", defId: "core-008", credits: 40 },
  marketSold: { type: "marketSold", player: "p1", instanceId: "r9", defId: "fx-res-rare", credits: 2 },
  starshipFused: { type: "starshipFused", player: "p1", instanceId: "u1", pieceId: "u2", defId: "core-008", pieces: 2 },
  starshipLaunched: { type: "starshipLaunched", player: "p1", instanceId: "u1", defId: "core-008", name: "Ember of Departure", pieces: ["core-008", "core-011"] },
  voteCast: { type: "voteCast", player: "p2", instanceId: "u1", defId: "core-073", votes: 1, needed: 3 },
  votedOut: { type: "votedOut", player: "p2", ballots: [{ instanceId: "u1", defId: "core-073" }] },
  fled: { type: "fled", player: "p1", opponent: "draw" },
  starscapeTravelled: { type: "starscapeTravelled", player: "p1", node: 3, reward: "heal" },
  held: { type: "held", player: "p2", instanceId: "u6", defId: "core-004", holderId: "b5" },
  boardReplaced: { type: "boardReplaced", player: "p1" },
  // Issue #2652 (R2652001).
  rolled: { type: "rolled", player: "p1", instanceId: "c4", defId: "core-004", kind: "coin", sides: 2, rolls: [{ faces: [1], kept: 0 }, { faces: [2, 1], kept: 1 }] },
  // Issue #2783 (R2783000).
  hookResolving: { type: "hookResolving", sourceId: "c1", defId: "core-001", controller: "p1", hook: "cry" },
  heroicOption: { type: "heroicOption", player: "p1", instanceId: "c1", defId: "core-001", option: "one" },
  optionTaken: { type: "optionTaken", player: "p1", instanceId: "c1", defId: "vainglorious-190", option: "Payday Loan" },
  unlucky: { type: "unlucky", player: "p1", instanceId: "c4", defId: "core-004", count: 1 },
  critRolled: { type: "critRolled", player: "p1", instanceId: "c4", defId: "core-004", crit: false },
  outcomeRolled: { type: "outcomeRolled", player: "p1", instanceId: "c4", defId: "core-004", landed: "hit", outcomes: [] },
  unitMoved: { type: "unitMoved", instanceId: "c4", player: "p1", row: "units", fromLane: 1, toLane: 2 },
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

function longStream(rounds: number): GameEvent[] {
  const out: GameEvent[] = [];
  for (let i = 0; i < rounds; i += 1) out.push(...GAME_EVENT_TYPES.map((t) => SAMPLES[t]));
  return out;
}

function scheduledAt(speed: number, events: readonly GameEvent[]): number[] {
  const clock = fakeClock();
  const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(speed) });
  queue.enqueue(events, fullBoardView());
  clock.flush();
  expect(queue.idle()).toBe(true);
  return clock.scheduled();
}

function listen(queue: AnimationQueue): RunnerSignal[] {
  const seen: RunnerSignal[] = [];
  queue.subscribeSignals((signal) => {
    seen.push(signal);
  });
  return seen;
}

function kinds(signals: readonly RunnerSignal[]): string[] {
  return signals.map((s) => s.kind);
}

function startOf(signal: RunnerSignal | undefined) {
  if (signal === undefined || signal.kind !== "start") throw new Error(`expected a start signal, got ${signal?.kind}`);
  return signal.entry;
}

/**
 * The table as a page load builds it, inside the test that reads it (`vi.resetModules()`): every row and its
 * `fx` recipe are built as the module loads, and Stryker turns a mutant on only after a test file has loaded its
 * imports, so a row built wrong fails only in a module imported afresh (#3490).
 */
async function freshTable(): Promise<typeof ANIMATIONS> {
  vi.resetModules();
  return (await import("./animations.ts")).ANIMATIONS;
}

/* B1: the fx column */

/** S4's table and patch v0.2.0's rows: `type → recipe`, `null` for the rows that carry no effect. */
const S4_RECIPES: Record<GameEventType, string | null> = {
  cardPlayed: "cast",
  summoned: "summon",
  damage: "impact",
  healthLost: "drain",
  healed: "heal",
  divineShieldLost: "shieldBreak",
  destroyed: "death",
  exiled: "void",
  bounced: "bounce",
  burned: "burn",
  fatigue: "fatigue",
  libraryOverflow: "overflow",
  discarded: "discard",
  drawn: "draw",
  addedToHand: "handGlint",
  shuffledIn: "shuffle",
  buffed: "buff",
  keywordGranted: "keyword",
  counterChanged: "counter",
  costChanged: "glint",
  modifierChanged: "glint",
  radiantSet: "radiant",
  deradianted: null,
  manaSpent: null,
  transformed: "smoke",
  fused: "fuse",
  controlChanged: "mindControl",
  locked: "lock",
  trapFired: "trap",
  attackDeclared: "lunge",
  attackCancelled: "fizzle",
  manaChanged: "mana",
  turnStarted: "banner",
  turnAutoEnded: "banner",
  cardResolved: null,
  enteredGraveyard: null,
  positionSwitched: null,
  rotated: null,
  swapped: null,
  turnEnded: null,
  promptOpened: null,
  promptAnswered: null,
  drawOffered: null,
  drawAnswered: null,
  emoted: null,
  gameOver: null,
  // These ride the existing recipes, each with a look of its own (fx/v020.test.ts).
  cardAnnounced: "cast",
  countered: "fizzle",
  stolen: "mindControl",
  unlocked: "lock",
  activated: "cast",
  animated: "summon",
  deanimated: "glint",
  crumbled: "death",
  degraded: "buff",
  upgraded: "buff",
  numberChanged: "glint",
  redirected: "lunge",
  healthSet: "drain",
  questProgressed: "counter",
  questCompleted: "radiant",
  rolledBack: "rewind",
  chaosRolled: "chaos",
  flickered: "void",
  drawLimited: "fizzle",
  turnCutShort: "banner",
  loopCapped: "banner",
  marked: "brand",
  glitched: "banner",
  fengShui: "banner",
  // R1301: a translation pulses its card and nothing decorates it.
  translated: null,
  // R800: a discard a discard guard stopped fizzles over the hand.
  discardPrevented: "fizzle",
  // MN05, R1363: a hit the Armor took whole blooms a shield.
  damageAbsorbed: "armor",
  // R5045000: a pool's soak rings its card and shields the hit's target.
  damageNullified: "nullify",
  // R3857000: a hero's kept Armor gain blooms the same shield over the hero.
  armorGained: "armor",
  // R5183000: a wear ticks the badge; the hit that wore it carries the effect.
  armorWorn: null,
  // Meditative #39.2 (R961): the Jade badge ticks and nothing decorates it.
  jadeChanged: null,
  // Meditative MB05 (ME-SECRET): the badge by the hero is the change; no effect decorates it.
  secretChosen: null,
  secretRevealed: null,
  predicted: null,
  // #831's patch (R831003): KY's Papaya's curve runs from cell to cell across the board.
  curveDrawn: "curve",
  lineDrawn: "line",
  autopilotEngaged: "banner",
  // R1839002: a Dormant card awakens with the brand flourish.
  awakened: "brand",
  // R3536005: a card evolves with the brand flourish.
  evolved: "brand",
  // Issue #1838 (R1838001): a Trade sends a card back from the hand into the deck.
  traded: "shuffle",
  disenchanted: "discard",
  // Issue #1840 (R1840005): the Credits badge animates with no effect.
  marketCreditsChanged: null,
  // Issue #1853 (R1853003): a purchase and a sale glint the hand's edge with no effect.
  marketBought: null,
  marketSold: null,
  // R1852000: a piece's fusion is drawn by the `fused` before it; R1852003: a launch brands.
  starshipFused: null,
  starshipLaunched: "brand",
  // Issue #1843 (R1843000, R1843002): a vote flares its card with no effect.
  voteCast: null,
  votedOut: "banner",
  fled: "banner",
  // R1847001: a starscape travel ticks the hero badge with no effect.
  starscapeTravelled: null,
  // #1850 (R1850003): the held card fades as an exiled one; no effect decorates it.
  held: null,
  // Issue #1855 (R1855000): the board tilts with no effect; the cards' own events carry theirs.
  boardReplaced: null,
  // Issue #2652 (R2652001): one panel over the board for the whole batch of coins or dice.
  rolled: "roll",
  // Issue #2783 (R2783000): a marker; the hook's own events carry the effects.
  hookResolving: null,
  heroicOption: null,
  optionTaken: "option",
  unlucky: null,
  critRolled: null,
  outcomeRolled: null,
  unitMoved: null,
  bought: null,
  pileTaken: null,
  valorChanged: null,
  prophetChanged: null,
  buysChanged: null,
  gloryReached: null,
  pileLocked: null,
  libraryRecycled: null,
  handCleared: null,
  resourceGained: null,
};

/** Every member of S1's `FxRecipe`. */
const FX_RECIPES = [
  "cast",
  "summon",
  "impact",
  "drain",
  "heal",
  "shieldBreak",
  "death",
  "void",
  "bounce",
  "burn",
  "discard",
  "draw",
  "handGlint",
  "shuffle",
  "buff",
  "keyword",
  "counter",
  "glint",
  "radiant",
  "smoke",
  "fuse",
  "mindControl",
  "lock",
  "trap",
  "lunge",
  "fizzle",
  "mana",
  "banner",
  "fatigue",
  "overflow",
  "chaos",
  "roll",
  "brand",
  "rewind",
  "armor",
  "nullify",
  "curve",
  "line",
  "option",
];

/** Each row's `animation`, `durationMs` and `testid`, which S4 keeps byte for byte. */
const KEPT: Record<GameEventType, readonly [string, number, string]> = {
  cardPlayed: ["jk-card-played", 400, "hand-card-<instanceId>"],
  cardResolved: ["jk-card-resolved", 150, "resolved-<instanceId>"],
  summoned: ["jk-summon-scale", 250, "zone-<side>-<row>-<lane>"],
  damage: ["jk-damage-shake", 300, "card-<targetId> | hero-<side>"],
  healthLost: ["jk-loss-pop", 300, "hero-<side>"],
  healed: ["jk-heal-pop", 300, "card-<targetId> | hero-<side>"],
  divineShieldLost: ["jk-shield-shatter", 250, "card-<instanceId>"],
  destroyed: ["jk-dissolve", 350, "card-<instanceId>"],
  enteredGraveyard: ["jk-pile-pulse", 150, "graveyard-<side>"],
  exiled: ["jk-exile-fade", 350, "card-<instanceId>"],
  bounced: ["jk-bounce-to-hand", 350, "card-<instanceId>"],
  // R318: the burn is the full hand's own motion, beside the two library overflows.
  burned: ["jk-hand-full", 700, "hand-<side>"],
  fatigue: ["jk-fatigue", 600, "library-<side>"],
  libraryOverflow: ["jk-library-full", 500, "library-<side>"],
  discarded: ["jk-discard-drop", 300, "hand-card-<instanceId>"],
  drawn: ["jk-draw-slide", 250, "library-<side>"],
  addedToHand: ["jk-hand-edge", 250, "hand-<side>"],
  shuffledIn: ["jk-shuffle-in", 300, "library-<side>"],
  buffed: ["jk-stat-tick", 250, "card-<instanceId>"],
  keywordGranted: ["jk-icon-pop", 200, "card-<instanceId>"],
  counterChanged: ["jk-badge-tick", 200, "card-<instanceId>"],
  costChanged: ["jk-gem-tick", 200, "card-<instanceId> | hand-card-<instanceId>"],
  modifierChanged: ["jk-badge-fade", 200, "modifiers-<side>"],
  radiantSet: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  deradianted: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  manaSpent: ["jk-crystal-fill", 150, "mana-<side>"],
  transformed: ["jk-spin-face", 400, "card-<instanceId>"],
  fused: ["jk-fuse-merge", 500, "card-<instanceIds[0]>"],
  positionSwitched: ["jk-rotate-def", 250, "card-<instanceId>"],
  controlChanged: ["jk-cross-center", 450, "zone-<side>-<row>-<lane>"],
  rotated: ["jk-lane-slide", 500, "board"],
  swapped: ["jk-swap-cross", 500, "board"],
  locked: ["jk-chain-close", 250, "zone-<side>-<row>-<lane>"],
  trapFired: ["jk-trap-flip", 700, "card-<instanceId>"],
  attackDeclared: ["jk-lunge", 700, "card-<attackerId>"],
  attackCancelled: ["jk-snap-back", 350, "card-<attackerId>"],
  manaChanged: ["jk-crystal-fill", 150, "mana-<side>"],
  turnStarted: ["jk-banner", 600, "turn-banner"],
  turnEnded: ["jk-grey-out", 150, "end-turn"],
  turnAutoEnded: ["jk-banner", 600, "turn-banner"],
  promptOpened: ["jk-fade-in", 150, "prompt-modal"],
  promptAnswered: ["jk-fade-out", 150, "prompt-modal"],
  drawOffered: ["jk-toast-in", 150, "draw-toast"],
  drawAnswered: ["jk-toast-resolve", 300, "draw-toast"],
  emoted: ["jk-loss-pop", 0, "hero-<side>"],
  gameOver: ["jk-result-overlay", 0, "result-overlay"],
  cardAnnounced: ["jk-card-played", 300, "hand-card-<instanceId> | hand-<side>"],
  countered: ["jk-exile-fade", 450, "hand-card-<instanceId> | graveyard-<side> | exile-<side> | hand-<side>"],
  stolen: ["jk-cross-center", 450, "hand-<side>"],
  unlocked: ["jk-chain-close", 250, "zone-<side>-<row>-<lane>"],
  activated: ["jk-icon-pop", 300, "card-<instanceId>"],
  animated: ["jk-summon-scale", 350, "zone-<side>-units-<unitLane>"],
  deanimated: ["jk-summon-scale", 300, "zone-<side>-backrow-<backrowLane>"],
  crumbled: ["jk-dissolve", 400, "card-<instanceId> | hand-card-<instanceId> | graveyard-<side>"],
  degraded: ["jk-stat-tick", 300, "card-<instanceId> | hand-card-<instanceId>"],
  upgraded: ["jk-stat-tick", 300, "card-<instanceId> | hand-card-<instanceId>"],
  numberChanged: ["jk-stat-tick", 300, "card-<instanceId> | hand-card-<instanceId>"],
  redirected: ["jk-snap-back", 350, "card-<toId> | hero-<side>"],
  healthSet: ["jk-loss-pop", 400, "hero-<side>"],
  questProgressed: ["jk-badge-tick", 200, "card-<instanceId> | backrow-<side>"],
  questCompleted: ["jk-radiant-pulse", 500, "card-<instanceId> | backrow-<side>"],
  rolledBack: ["jk-swap-cross", 600, "board"],
  chaosRolled: ["jk-banner", 900, "turn-banner"],
  flickered: ["jk-summon-scale", 300, "zone-<side>-<row>-<lane>"],
  drawLimited: ["jk-fatigue", 300, "library-<side>"],
  turnCutShort: ["jk-banner", 600, "turn-banner"],
  loopCapped: ["jk-banner", 600, "turn-banner"],
  marked: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  glitched: ["jk-banner", 600, "turn-banner"],
  fengShui: ["jk-banner", 600, "turn-banner"],
  translated: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  discardPrevented: ["jk-fatigue", 300, "hand-<side>"],
  damageAbsorbed: ["jk-armor-absorb", 300, "card-<targetId> | hero-<side>"],
  damageNullified: ["jk-pool-pulse", 400, "card-<instanceId>"],
  armorGained: ["jk-badge-tick", 300, "hero-<side>"],
  armorWorn: ["jk-badge-tick", 300, "hero-<side>"],
  jadeChanged: ["jk-badge-tick", 200, "hero-<side>"],
  secretChosen: ["jk-badge-fade", 300, "hero-<side>"],
  secretRevealed: ["jk-badge-fade", 400, "hero-<side>"],
  predicted: ["jk-badge-fade", 400, "hero-<side>"],
  curveDrawn: ["jk-curve-drawn", 700, "board"],
  lineDrawn: ["jk-line-drawn", 700, "board"],
  autopilotEngaged: ["jk-banner", 600, "turn-banner"],
  awakened: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  evolved: ["jk-radiant-pulse", 400, "card-<instanceId>"],
  traded: ["jk-shuffle-in", 300, "library-<side>"],
  disenchanted: ["jk-discard-drop", 300, "graveyard-<side>"],
  marketCreditsChanged: ["jk-badge-tick", 200, "hero-<side>"],
  marketBought: ["jk-hand-edge", 250, "hand-<side>"],
  marketSold: ["jk-hand-edge", 250, "hand-<side>"],
  starshipFused: ["jk-fuse-merge", 400, "card-<instanceId>"],
  starshipLaunched: ["jk-starship-launch", 600, "card-<instanceId>"],
  voteCast: ["jk-radiant-pulse", 400, "card-<instanceId> | backrow-<side>"],
  votedOut: ["jk-banner", 1200, "turn-banner"],
  fled: ["jk-exile-fade", 900, "hero-<side>"],
  starscapeTravelled: ["jk-badge-tick", 200, "hero-<side>"],
  held: ["jk-exile-fade", 350, "card-<instanceId>"],
  boardReplaced: ["jk-swap-cross", 500, "board"],
  rolled: ["jk-banner", 1200, "turn-banner"],
  hookResolving: ["jk-loss-pop", 0, "hero-<side>"],
  heroicOption: ["jk-banner", 1800, "turn-banner"],
  optionTaken: ["jk-banner", 900, "turn-banner"],
  unlucky: ["jk-loss-pop", 0, "hero-<side>"],
  critRolled: ["jk-loss-pop", 0, "hero-<side>"],
  outcomeRolled: ["jk-loss-pop", 0, "hero-<side>"],
  unitMoved: ["jk-lane-slide", 400, "card-<instanceId>"],
  bought: ["jk-hand-edge", 400, "graveyard-<side>"],
  pileTaken: ["jk-hand-edge", 250, "hand-<side>"],
  valorChanged: ["jk-badge-tick", 200, "jlards-valor-<side>"],
  prophetChanged: ["jk-badge-tick", 200, "jlards-prophet-<side>"],
  buysChanged: ["jk-badge-tick", 0, "jlards-buys-<side>"],
  gloryReached: ["jk-badge-tick", 300, "jlards-valor-<side>"],
  pileLocked: ["jk-badge-tick", 200, "jlards-pile-<pile>"],
  libraryRecycled: ["jk-shuffle-in", 300, "library-<side>"],
  handCleared: ["jk-hand-edge", 250, "hand-<side>"],
  resourceGained: ["jk-loss-pop", 0, "hero-<side>"],
};

describe("B1 the fx column of ANIMATIONS", () => {
  it("B1 exactly the 72 rows of S4, patch v0.2.0, Glitch (R676), the discard guard (R800), MN05 (R1363), Feng Shui (R983), KY's Papaya's curve (R831003), the autopilot (R1183002), the awakening (R1839002), the evolution (R3536005), the Trade (R1838001), the Disenchant (R7760020), the launch (R1852003), #1843's two endings (R1843000, R1843002) and #2652's rolls (R2652001) and the drawn line (R3554005) and the Armor gain (R3857000) and the loop cap (R3925000) and a pool's soak (R5045000) and the deal shown (R8389003) carry fx with the listed recipe and the other 28 carry none", async () => {
    const table = await freshTable();
    const actual = Object.fromEntries(GAME_EVENT_TYPES.map((t) => [t, table[t].fx?.recipe ?? null]));
    expect(actual).toEqual(S4_RECIPES);
    expect(GAME_EVENT_TYPES.filter((t) => table[t].fx !== undefined)).toHaveLength(72);
  });

  it("B1 an fx descriptor is data only: one recipe field and nothing else", async () => {
    const table = await freshTable();
    for (const type of GAME_EVENT_TYPES) {
      const recipe = S4_RECIPES[type];
      if (recipe === null) continue;
      expect(table[type].fx, type).toEqual({ recipe });
      expect(Object.keys(table[type].fx ?? {}), type).toEqual(["recipe"]);
    }
  });

  it("B1 the 44 rows without an effect have no fx value at all", () => {
    const bare = GAME_EVENT_TYPES.filter((t) => S4_RECIPES[t] === null);
    // R5865990: `unitMoved` slides, no recipe; R7769005: `resourceGained` and R7781009: `critRolled` are markers, as R8856000: `outcomeRolled` is; Jlore Jlards' nine (§19, R10743000) are chips and glows.
    expect(bare).toHaveLength(44);
    for (const type of bare) expect(ANIMATIONS[type].fx, type).toBeUndefined();
  });

  it("B1 every FxRecipe decorates at least one row and no row names another recipe", () => {
    const used = new Set(
      GAME_EVENT_TYPES.flatMap((t) => {
        const fx = ANIMATIONS[t].fx;
        return fx === undefined ? [] : [fx.recipe];
      }),
    );
    expect([...used].sort()).toEqual([...FX_RECIPES].sort());
  });

  it("B1 every row keeps its animation, duration and testid template", async () => {
    const table = await freshTable();
    const actual = Object.fromEntries(
      GAME_EVENT_TYPES.map((t) => [t, [table[t].animation, table[t].durationMs, table[t].testid]]),
    );
    expect(actual).toEqual(KEPT);
  });

  it("B1 gameOver still lasts 0 ms, so the runner never plays it", () => {
    expect(ANIMATIONS.gameOver.durationMs).toBe(0);
    expect(ANIMATIONS.gameOver.fx).toBeUndefined();
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(0.5) });
    queue.enqueue([GAME_OVER], fullBoardView());
    expect(clock.schedule).not.toHaveBeenCalled();
  });

  it("B1 row targets still resolve exactly as before", () => {
    const view = fullBoardView();
    expect(targetFor({ type: "damage", sourceId: "u1", targetId: "hero-p2", amount: 3, combat: true }, view)).toBe(
      testid.hero("opponent"),
    );
    expect(
      targetFor({ type: "summoned", player: "p1", instanceId: "c1", defId: "core-002", row: "units", lane: 3 }, view),
    ).toBe(testid.zone("you", "units", 3));
    expect(targetFor({ type: "controlChanged", instanceId: "u6", controller: "p1", row: "units", lane: 4 }, view)).toBe(
      testid.zone("you", "units", 4),
    );
    expect(targetFor(TRAP, view)).toBe(testid.zone("opponent", "backrow", 2));
    expect(targetFor({ type: "damage", sourceId: null, targetId: "nope", amount: 1, combat: false }, view)).toBeNull();
    expect(targetFor(TURN_STARTED, view)).toBe(testid.banner);
  });
});

/* B2: runner signals */

describe("B2 subscribeSignals", () => {
  it("B2 planEntries sets entry.view to the view it planned against", () => {
    const view = fullBoardView();
    const entries = planEntries([MANA, DAMAGE], view, false);
    expect(entries).toHaveLength(2);
    for (const entry of entries) expect(entry.view).toBe(view);
  });

  it("B2 start is emitted synchronously as the head entry goes in flight, right after the board is notified", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const log: string[] = [];
    let inFlightAtStart: unknown = "unset";
    queue.subscribe(() => log.push("notify"));
    const seen: RunnerSignal[] = [];
    queue.subscribeSignals((signal) => {
      log.push(signal.kind);
      seen.push(signal);
      if (signal.kind === "start") inFlightAtStart = queue.inFlight();
    });

    queue.enqueue([MANA, DAMAGE], fullBoardView());

    expect(log).toEqual(["notify", "start"]);
    const entry = startOf(seen[0]);
    expect(entry.type).toBe("manaChanged");
    expect(entry.durationMs).toBe(150);
    expect(inFlightAtStart).toEqual(entry);
  });

  it("B2 a queued entry emits start when it goes in flight, not when it is queued", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue([MANA], fullBoardView());
    queue.enqueue([DAMAGE, TURN_STARTED], fullBoardView());
    expect(kinds(seen)).toEqual(["start"]);

    clock.tick();
    expect(kinds(seen)).toEqual(["start", "start"]);
    expect(startOf(seen[1]).type).toBe("damage");

    clock.tick();
    expect(startOf(seen[2]).type).toBe("turnStarted");
    expect(startOf(seen[2]).durationMs).toBe(600);
  });

  it("B2 start carries the planning view and the duration the runner actually gave the entry", () => {
    const clock = fakeClock();
    const view = fullBoardView();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(2) });
    const seen = listen(queue);

    queue.enqueue([TRAP], view);

    const entry = startOf(seen[0]);
    expect(entry.durationMs).toBe(350);
    expect(entry.view).toBe(view);
    expect(clock.scheduled()).toEqual([350]);
  });

  it("B2 idle is emitted once each time the queue settles, right after onSettled", () => {
    const clock = fakeClock();
    const log: string[] = [];
    const onSettled = vi.fn(() => {
      log.push("settled");
    });
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled, settings: at(1) });
    queue.subscribeSignals((signal) => log.push(signal.kind));

    queue.enqueue([MANA, DAMAGE], fullBoardView());
    clock.flush();
    expect(log).toEqual(["start", "start", "settled", "idle"]);

    queue.enqueue([TURN_ENDED], fullBoardView());
    clock.flush();
    expect(log).toEqual(["start", "start", "settled", "idle", "start", "settled", "idle"]);
    expect(onSettled).toHaveBeenCalledTimes(2);
  });

  it("B2 a zero-duration entry emits no start", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue([GAME_OVER], fullBoardView());
    // R3407002: it passes, for the effects layer's memory, and holds nothing.
    expect(kinds(seen)).toEqual(["pass", "idle"]);

    queue.enqueue([MANA, GAME_OVER, TURN_ENDED], fullBoardView());
    clock.flush();
    const started = seen.filter((s) => s.kind === "start").map((s) => startOf(s).type);
    expect(started).toEqual(["manaChanged", "turnEnded"]);
  });

  it("B2 under reduced motion nothing starts and the queue emits a single idle", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: true, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue(longStream(2), fullBoardView());

    // R2789000: an entry that would have played signals `still` for the effects layer's callouts, and
    // R3407002: one whose row has no duration `pass`es, for its memory; neither holds anything.
    expect(kinds(seen).filter((kind) => kind !== "still" && kind !== "pass")).toEqual(["idle"]);
  });

  it("R2789000 reduced motion emits still per entry with a row duration, in order, and idle after them", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: true, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue([MANA, DAMAGE, GAME_OVER], fullBoardView());

    // The game's end has no row duration: it passes (R3407002), not still.
    expect(kinds(seen)).toEqual(["still", "still", "pass", "idle"]);
    expect(seen.flatMap((signal) => (signal.kind === "still" ? [signal.entry.type] : []))).toEqual(["manaChanged", "damage"]);
    expect(seen.flatMap((signal) => (signal.kind === "still" ? [signal.entry.durationMs] : []))).toEqual([0, 0]);
    // Nothing is held: no timer, no entry in flight.
    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.inFlight()).toBeNull();
  });

  it("R3407002 an entry whose row has no duration (a hook's marker) passes, in order, before the next entry starts, at any motion", () => {
    const marker: GameEvent = { type: "hookResolving", sourceId: "u1", defId: "core-001", controller: "p1", hook: "death" };
    for (const reducedMotion of [false, true]) {
      const clock = fakeClock();
      const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion, settings: at(1) });
      const seen = listen(queue);
      queue.enqueue([marker, MANA], fullBoardView());
      clock.flush();
      expect(kinds(seen), String(reducedMotion)).toEqual(["pass", reducedMotion ? "still" : "start", "idle"]);
      const passed = seen[0];
      expect(passed?.kind === "pass" ? passed.entry.events : null).toEqual([marker]);
      // It holds nothing: the only timer is the next entry's.
      expect(clock.scheduled(), String(reducedMotion)).toEqual(reducedMotion ? [] : [150]);
    }
  });

  it("B2 an empty enqueue emits idle and no start", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue([], fullBoardView());

    expect(kinds(seen)).toEqual(["idle"]);
    expect(clock.schedule).not.toHaveBeenCalled();
  });

  it("B2 drain emits drain, and reset emits reset", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue(longStream(1), fullBoardView());
    const before = seen.length;
    const cut = [queue.inFlight(), ...Array.from({ length: queue.pending() })];
    queue.drain();
    const drained = seen.slice(before);
    expect(drained.map((signal) => signal.kind)).toEqual(["drain"]);
    // The drain names the entries it cut short: the one in flight first, then every one waiting.
    const entries = drained[0]?.kind === "drain" ? drained[0].entries : [];
    expect(entries).toHaveLength(cut.length);
    expect(entries[0]).toBe(cut[0]);

    queue.enqueue(longStream(1), fullBoardView());
    const again = seen.length;
    queue.reset();
    expect(seen.slice(again)).toEqual([{ kind: "reset" }]);
  });

  it("B2 drain and reset on an idle queue still emit their signal", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.drain();
    queue.reset();

    expect(seen).toEqual([{ kind: "drain", entries: [] }, { kind: "reset" }]);
  });

  it("B2 a timer left over from before a drain emits nothing", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const seen = listen(queue);

    queue.enqueue([MANA, DAMAGE, TURN_STARTED], fullBoardView());
    queue.drain();
    const after = seen.length;
    clock.flush();

    expect(seen.length).toBe(after);
  });

  it("B2 an unsubscribed listener hears nothing more", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(1) });
    const listener = vi.fn();
    const off = queue.subscribeSignals(listener);

    off();
    queue.enqueue([MANA], fullBoardView());
    clock.flush();
    queue.drain();
    queue.reset();

    expect(listener).not.toHaveBeenCalled();
  });
});

/* B3: default settings change nothing */

describe("B3 default settings", () => {
  it("B3 the default settings schedule exactly what a queue with no settings option schedules", () => {
    expect(DEFAULT_FX_SETTINGS).toEqual({ speed: 1, intensity: "normal", motion: "system", bigMoments: "full" });

    const injected = fakeClock();
    const plain = fakeClock();
    const withSettings = createAnimationQueue({
      schedule: injected.schedule,
      reducedMotion: false,
      settings: () => ({ ...DEFAULT_FX_SETTINGS }),
    });
    const without = createAnimationQueue({ schedule: plain.schedule, reducedMotion: false });

    for (const events of [[MANA, DAMAGE, TURN_STARTED], longStream(3)]) {
      withSettings.enqueue(events, fullBoardView());
      without.enqueue(events, fullBoardView());
      injected.flush();
      plain.flush();
    }

    expect(injected.scheduled()).toEqual(plain.scheduled());
    expect(injected.scheduled().slice(0, 3)).toEqual([150, 300, 600]);
  });

  it("B3 at speed 1 an over-budget burst is squeezed exactly as before", () => {
    // Four 700 ms trap flips are 2,800 ms against a 2,400 ms budget.
    expect(4 * ANIMATIONS.trapFired.durationMs).toBeGreaterThan(BURST_BUDGET_MS);
    expect(scheduledAt(1, [TRAP, TRAP, TRAP, TRAP])).toEqual([600, 600, 600, 600]);
  });
});

/* B4: R201, the speed setting */

describe("B4 the effects speed scales the table", () => {
  it("R201 R435 the effects speed divides every non-zero duration and the burst budget, clamped to [0.25, 3]", () => {
    // 700 + 600 + 600 = 1,900 ms: inside the budget at every speed once the budget is divided too.
    const burst = [TRAP, TURN_STARTED, TURN_AUTO_ENDED];
    expect(scheduledAt(1, burst)).toEqual([700, 600, 600]);
    expect(scheduledAt(2, burst)).toEqual([350, 300, 300]);
    expect(scheduledAt(0.5, burst)).toEqual([1400, 1200, 1200]);
    expect(scheduledAt(3, burst)).toEqual([233, 200, 200]);
    expect(scheduledAt(0.25, burst)).toEqual([2800, 2400, 2400]);
    // 5 is clamped to FX_SPEED_MAX, 0.1 to FX_SPEED_MIN.
    expect(scheduledAt(5, burst)).toEqual([233, 200, 200]);
    expect(scheduledAt(0.1, burst)).toEqual([2800, 2400, 2400]);

    // Over budget at speed 1, so over budget at every speed, and squeezed by the same factor.
    const over = [TRAP, TRAP, TRAP, TRAP];
    expect(scheduledAt(2, over)).toEqual([300, 300, 300, 300]);
    expect(scheduledAt(0.5, over)).toEqual([1200, 1200, 1200, 1200]);
    expect(scheduledAt(3, over)).toEqual([200, 200, 200, 200]);
    expect(scheduledAt(0.25, over)).toEqual([2400, 2400, 2400, 2400]);
    expect(scheduledAt(5, over)).toEqual([200, 200, 200, 200]);
  });

  it("B4 scaleForSpeed: 0 stays 0, speed 1 is the identity, other speeds divide and round", () => {
    expect(scaleForSpeed(0, 2)).toBe(0);
    expect(scaleForSpeed(0, 0.5)).toBe(0);
    expect(scaleForSpeed(300, 1)).toBe(300);
    expect(scaleForSpeed(700, 1)).toBe(700);
    // Speed 1 returns d unchanged even below the floor.
    expect(scaleForSpeed(100, 1)).toBe(100);
    expect(scaleForSpeed(300, 2)).toBe(150);
    expect(scaleForSpeed(300, 0.5)).toBe(600);
    expect(scaleForSpeed(350, 2)).toBe(175);
    expect(scaleForSpeed(250, 1.5)).toBe(167);
    expect(scaleForSpeed(600, 0.75)).toBe(800);
  });

  it("B4 scaleForSpeed never goes below MIN_ENTRY_MS", () => {
    expect(scaleForSpeed(150, 2)).toBe(MIN_ENTRY_MS);
    expect(scaleForSpeed(200, 2)).toBe(MIN_ENTRY_MS);
    expect(scaleForSpeed(240, 2)).toBe(MIN_ENTRY_MS);
    expect(scaleForSpeed(250, 2)).toBe(125);
    expect(scheduledAt(2, [MANA])).toEqual([MIN_ENTRY_MS]);
  });

  it("B4 scaleForSpeed clamps speeds above FX_SPEED_MAX and below FX_SPEED_MIN", () => {
    expect(scaleForSpeed(600, 5)).toBe(200);
    expect(scaleForSpeed(600, 100)).toBe(200);
    expect(scaleForSpeed(300, 0.1)).toBe(1200);
    expect(scaleForSpeed(300, 0.25)).toBe(1200);
  });

  it("B4 a zero or negative speed is clamped to FX_SPEED_MIN rather than dividing by it", () => {
    expect(scaleForSpeed(300, 0)).toBe(1200);
    expect(scaleForSpeed(300, -2)).toBe(1200);
    expect(scheduledAt(0, [TRAP])).toEqual([2800]);
    expect(scheduledAt(-1, [TRAP])).toEqual([2800]);
  });

  it("B4 a zero duration stays zero whatever the speed, valid or not", () => {
    for (const speed of [0.5, 2, 0, -1, Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(scaleForSpeed(0, speed), String(speed)).toBe(0);
    }
  });

  it("B4 a non-finite speed plays at speed 1", () => {
    expect(scaleForSpeed(300, Number.NaN)).toBe(300);
    expect(scaleForSpeed(300, Number.POSITIVE_INFINITY)).toBe(300);
    expect(scaleForSpeed(300, Number.NEGATIVE_INFINITY)).toBe(300);
    expect(scheduledAt(Number.NaN, [TRAP, TURN_STARTED])).toEqual([700, 600]);
  });

  it("B4 a burst inside the budget at speed 1 is not squeezed at speed 0.5, because the budget is divided too", () => {
    // 3,800 ms of slowed motion would blow an undivided 2,400 ms budget.
    const slowed = [TRAP, TURN_STARTED, TURN_AUTO_ENDED].map((e) => scaleForSpeed(ANIMATIONS[e.type].durationMs, 0.5));
    expect(slowed.reduce((a, b) => a + b, 0)).toBeGreaterThan(BURST_BUDGET_MS);
    expect(scheduledAt(0.5, [TRAP, TURN_STARTED, TURN_AUTO_ENDED])).toEqual(slowed);
  });

  it("B4 the settings are read again at every enqueue", () => {
    const clock = fakeClock();
    let speed = 1;
    const queue = createAnimationQueue({
      schedule: clock.schedule,
      reducedMotion: false,
      settings: () => ({ speed, motion: "system" }),
    });

    queue.enqueue([TRAP], fullBoardView());
    clock.flush();
    speed = 2;
    queue.enqueue([TRAP], fullBoardView());
    clock.flush();
    speed = 0.5;
    queue.enqueue([TRAP], fullBoardView());
    clock.flush();

    expect(clock.scheduled()).toEqual([700, 350, 1400]);
  });

  it("B4 zero-duration entries stay unscheduled at every speed", () => {
    for (const speed of [0.5, 1, 2]) {
      expect(scheduledAt(speed, [GAME_OVER]), `speed ${speed}`).toEqual([]);
    }
  });

  it("B4 every entry of a long burst stays between MIN_ENTRY_MS and its speed-scaled duration", () => {
    const events = longStream(3);
    const timed = planEntries(events, fullBoardView(), false).filter((e) => e.durationMs > 0);
    const scheduled = scheduledAt(2, events);
    expect(scheduled).toHaveLength(timed.length);
    for (const [index, ms] of scheduled.entries()) {
      expect(ms).toBeGreaterThanOrEqual(MIN_ENTRY_MS);
      expect(ms).toBeLessThanOrEqual(scaleForSpeed(timed[index]?.durationMs ?? 0, 2));
    }
  });
});

/* B5: the reduce setting */

describe("B5 the motion reduce setting", () => {
  it("B5 motion reduce drains a long stream synchronously: no timer and one onSettled", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({
      schedule: clock.schedule,
      reducedMotion: false,
      onSettled,
      settings: at(1, "reduce"),
    });
    const seen = listen(queue);

    queue.enqueue(longStream(6), fullBoardView());

    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.pending()).toBe(0);
    expect(queue.inFlight()).toBeNull();
    expect(queue.animating().size).toBe(0);
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(1);
    expect(kinds(seen).filter((kind) => kind !== "still" && kind !== "pass")).toEqual(["idle"]);
  });

  it("B5 reduce ignores the speed setting: nothing is scheduled at any speed", () => {
    for (const speed of [0.5, 2, 5]) {
      const clock = fakeClock();
      const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, settings: at(speed, "reduce") });
      queue.enqueue([TRAP, TURN_STARTED, MANA], fullBoardView());
      expect(clock.schedule, `speed ${speed}`).not.toHaveBeenCalled();
      expect(queue.idle()).toBe(true);
    }
  });

  it("B5 switching the setting to reduce between enqueues stops scheduling from the next enqueue", () => {
    const clock = fakeClock();
    const onSettled = vi.fn();
    let motion: FxSettings["motion"] = "system";
    const queue = createAnimationQueue({
      schedule: clock.schedule,
      reducedMotion: false,
      onSettled,
      settings: () => ({ speed: 1, motion }),
    });

    queue.enqueue([TRAP], fullBoardView());
    clock.flush();
    expect(clock.scheduled()).toEqual([700]);

    motion = "reduce";
    queue.enqueue(longStream(2), fullBoardView());
    expect(clock.scheduled()).toEqual([700]);
    expect(queue.idle()).toBe(true);
    expect(onSettled).toHaveBeenCalledTimes(2);
  });

  it("B5 a motion value other than reduce does not reduce motion", () => {
    const clock = fakeClock();
    const queue = createAnimationQueue({
      schedule: clock.schedule,
      reducedMotion: false,
      settings: () => ({ speed: 1, motion: "never" as FxSettings["motion"] }),
    });
    queue.enqueue([TRAP], fullBoardView());
    expect(clock.scheduled()).toEqual([700]);
  });

  it("B5 reducedMotionNow is the media query OR the reduce setting", () => {
    expect(reducedMotionNow({ motion: "system" })).toBe(false);
    expect(reducedMotionNow({ motion: "reduce" })).toBe(true);
    setReducedMotion(true);
    expect(reducedMotionNow({ motion: "system" })).toBe(true);
    expect(reducedMotionNow({ motion: "reduce" })).toBe(true);
  });

  it("B5 without arguments reducedMotionNow reads the stored settings", () => {
    expect(reducedMotionNow()).toBe(false);
    window.localStorage.setItem(FX_SETTINGS_KEY, JSON.stringify({ speed: 1, intensity: "normal", motion: "reduce" }));
    resetFxSettingsForTests();
    expect(reducedMotionNow()).toBe(true);
  });

  it("B5 unparsable stored settings do not reduce motion", () => {
    window.localStorage.setItem(FX_SETTINGS_KEY, "{motion: reduce");
    resetFxSettingsForTests();
    expect(reducedMotionNow()).toBe(false);
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });
    queue.enqueue([TRAP], fullBoardView());
    expect(clock.scheduled()).toEqual([700]);
  });

  it("B5 a queue with no settings option reads the stored reduce setting", () => {
    window.localStorage.setItem(FX_SETTINGS_KEY, JSON.stringify({ speed: 1, intensity: "normal", motion: "reduce" }));
    resetFxSettingsForTests();
    const clock = fakeClock();
    const onSettled = vi.fn();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, onSettled });

    queue.enqueue(longStream(1), fullBoardView());

    expect(clock.schedule).not.toHaveBeenCalled();
    expect(onSettled).toHaveBeenCalledTimes(1);
  });

  it("B5 the media query still reduces motion when the setting says system", () => {
    setReducedMotion(true);
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, settings: at(1, "system") });
    queue.enqueue(longStream(1), fullBoardView());
    expect(clock.schedule).not.toHaveBeenCalled();
    expect(queue.idle()).toBe(true);
  });
});
