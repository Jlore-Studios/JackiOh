// The animation table and its event-queue runner (BUILD M5-T4, SPEC §10.10). One row per member of
// `GameEvent["type"]` (SPEC §10.3), typed as a total map so a missing row is a compile error. No rule
// lives here (CLAUDE.md rule 7): the table reads event payloads and `PlayerView` and emits presentation
// vocabulary from `contract.ts`. The runner owns timing only: it holds the stream at one entry at a time
// so the board can swap to the next view once that motion has finished, and publishes the `AnimatingMap`
// the board turns into `data-animating="<eventType>"`. The effects layer (`apps/web/src/fx`,
// https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md) decorates this stream and paces nothing (R200).

import type { CardType, GameEvent, GameEventType, PlayerId, PlayerView, UnitView, Zone } from "@jackioh/shared";

import type { FxDescriptor } from "../fx/types.ts";
import { getFxSettings, normalizeSpeed, type FxBigMoments, type FxSettings } from "../fx/settings.ts";
import { readSettings as readPanelSettings } from "../settings/store.ts";
import { type AnimatingMap, type Side, sideOf, testid } from "./contract";
import {
  MERGED_ENTRY_MS,
  causeEntries,
  causePlan,
  mergeRunAt,
  timeBeats,
  withBeats,
  type CauseBeat,
  type CauseContext,
  type CausePlan,
  type EntryCause,
  type MergedRun,
} from "./causes.ts";
import { RIFFLE_MS } from "./config.ts";
import { castOnDrawAt } from "./castOnDraw.ts";
import { SLAM_BURST, UNIT_CHARGE_MS, UNIT_SLAM, type SlamTier } from "./damageFeel.ts";
import { handDealAt, handDealMs, type HandDeal } from "../jlards/handDeal.ts";
import { jlardsTestid } from "../jlards/testids.ts";
import { stepBy, type TrailStep } from "./trail.ts";
import { drawRevealEntries, revealsDraws } from "./drawReveal.ts";
import { firstReveal, isFaceDownSet } from "./entrance.ts";
import {
  createPlayTracker,
  fuseRunAt,
  launchAt,
  pileOf,
  pileRunAt,
  riftAt,
  sweepAt,
  volleyAt,
  wipeAt,
  type AnomalyRift,
  signatureRunAt,
  type Signature,
  type Pile,
  type PlayTracker,
  type StarshipFuse,
  type StarshipLaunch,
  type Sweep,
  type Wipe,
  type ZoneImpact,
} from "./runs.ts";
import { FX_FLAVOR_LIVE, FX_STARSHIP_FUSE_STAGGER_MS, FX_LUNGE_CONTACT_AT } from "../fx/constants.ts";
import { isRecord } from "../wire/json.ts";
import { prefersReducedMotion } from "../settings/motion.ts";
import { backrowShown, unitsShown } from "./twoMan.ts";

/* Testids this table needs that `contract.ts` does not define */

/**
 * Beyond BUILD M5-T1's testids, what rows animate (a pile, a tray, a toast, a region): DOM hooks the
 * owning components must render.
 */
export const animTestid = {
  /** The hand as a region: an opponent hand is a `count` only (§10.8), so it has no card ids. */
  hand: (side: Side): string => testid.hand(side),
  library: (side: Side): string => `library-${side}`,
  graveyard: (side: Side): string => `graveyard-${side}`,
  exile: (side: Side): string => `exile-${side}`,
  mana: (side: Side): string => testid.mana(side),
  /** The player-modifier badge list beside the hero (§6.4). */
  modifiers: (side: Side): string => `modifiers-${side}`,
  /** The backrow as a region: a face-down `BackrowView` carries no `instanceId` (§10.8). */
  backrow: (side: Side): string => `backrow-${side}`,
  /** The prompt modal; BUILD M5-T4 wants `data-prompt-kind` on it. */
  prompt: "prompt-modal",
  drawToast: "draw-toast",
} as const;

/* Row types */

export type AnimationSpec = {
  /** The CSS animation name defined in `animations.css`, applied via `[data-animating="…"]`. */
  animation: string;
  durationMs: number;
  /**
   * The `data-testid` the animation plays on, as a template: `<…>` names a payload field and
   * `<side>` the viewer-relative side. `target` resolves it against a real event and view.
   */
  testid: string;
  /** The effect recipe that decorates this row (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, S7). Absent: no effect. */
  fx?: FxDescriptor;
};

/** Resolves the element for one event type; `null` when this seat shows nothing for it. */
export type TargetResolver<K extends GameEventType> = (
  event: Extract<GameEvent, { type: K }>,
  view: PlayerView,
) => string | null;

export type AnimationRow<K extends GameEventType = GameEventType> = AnimationSpec & {
  target: TargetResolver<K>;
};

/* Payload → testid helpers */

/**
 * The engine writes a hero damage/heal target as `hero-<playerId>` (`crates/engine/src/damage.rs`),
 * which §10.3 never says.
 */
const HERO_TARGET_ID = /^hero-(p1|p2)$/;

function heroSide(view: PlayerView, targetId: string): Side | null {
  const match = HERO_TARGET_ID.exec(targetId);
  const player = match?.[1];
  if (player === undefined) return null;
  return sideOf(view, player as PlayerId);
}

/** Where a hit on `targetId` lands: its hero, or the instance where it is rendered (R1361, R5045000). */
export function hitTestid(view: PlayerView, targetId: string): string | null {
  const side = heroSide(view, targetId);
  return side !== null ? testid.hero(side) : locateInstance(view, targetId);
}

/**
 * Where an instance is rendered right now, or `null` if nowhere. Face-down backrow cards are
 * skipped on purpose: they have no `instanceId` in the view, so they cannot be matched.
 */
export function locateInstance(view: PlayerView, instanceId: string): string | null {
  for (const side of ["you", "opponent"] as const) {
    const sv = view[side];
    for (const unit of unitsShown(sv)) {
      if (unit !== null && unit.instanceId === instanceId) return testid.card(instanceId);
    }
    for (const slot of backrowShown(sv)) {
      // One guard for an empty zone and a face-down card (#3490): a face-down card has no `instanceId`, so a
      // guard against it alone could never change the answer.
      if (slot?.faceDown === false && slot.instanceId === instanceId) {
        return testid.card(instanceId);
      }
    }
  }
  const hand = view.you.hand;
  if (Array.isArray(hand) && hand.some((c) => c.instanceId === instanceId)) {
    return testid.handCard(instanceId);
  }
  return null;
}

function instanceOrPile(view: PlayerView, instanceId: string, pile: string): string {
  return locateInstance(view, instanceId) ?? pile;
}

function zoneTestid(view: PlayerView, player: PlayerId, row: "units" | "backrow", lane: number): string {
  return testid.zone(sideOf(view, player), row, lane);
}

function zoneOfCard(view: PlayerView, zone: Zone, instanceId: string): string {
  const side = sideOf(view, zone.player);
  if (zone.z === "field") {
    return locateInstance(view, instanceId) ?? testid.zone(side, zone.row, zone.lane);
  }
  if (zone.z === "hand") return locateInstance(view, instanceId) ?? animTestid.hand(side);
  if (zone.z === "library") return animTestid.library(side);
  if (zone.z === "graveyard") return animTestid.graveyard(side);
  if (zone.z === "exile") return animTestid.exile(side);
  // "resolving": a card mid-resolution has no zone on the board, so the board stands in.
  return testid.board;
}

/* The table */

/**
 * Issue #2652 (R2652001): how long a batch of coin flips or die rolls holds the board, BUILD M5-T4's
 * `rolled` row: long enough for every coin to spin and every die to tumble. The effects speed divides it
 * (R201) and reduced motion makes it 0.
 */
export const ROLLED_ENTRY_MS = 1_200;
/** R8389003: how long an `optionTaken` reveal holds, long enough to read the option. */
export const OPTION_TAKEN_MS = 900;
/**
 * R10019000: how long a Heroic ability's pop-up holds, long enough to read its words. The effects speed
 * divides it (R201), and it is never squeezed into the burst budget.
 */
export const HEROIC_OPTION_MS = 1_800;

/** Every duration is the BUILD M5-T4 table's; `animations.test.ts` pins them literally. */
export const ANIMATIONS: { [K in GameEventType]: AnimationRow<K> } = {
  // Only the viewer's own hand renders cards, so an opponent's play animates the hand region.
  // A card set face-down took a fresh id (R227): the hand card still carries `formerId`.
  cardPlayed: {
    animation: "jk-card-played",
    durationMs: 400,
    testid: "hand-card-<instanceId>",
    fx: { recipe: "cast" },
    target: (e, view) =>
      sideOf(view, e.player) === "you"
        ? (locateInstance(view, e.formerId ?? e.instanceId) ?? testid.handCard(e.formerId ?? e.instanceId))
        : animTestid.hand("opponent"),
  },
  // One motion with the `cardPlayed` that precedes it for the same instance (`planEntries`).
  summoned: {
    animation: "jk-summon-scale",
    durationMs: 250,
    testid: "zone-<side>-<row>-<lane>",
    fx: { recipe: "summon" },
    target: (e, view) => zoneTestid(view, e.player, e.row, e.lane),
  },
  damage: {
    animation: "jk-damage-shake",
    durationMs: 300,
    testid: "card-<targetId> | hero-<side>",
    fx: { recipe: "impact" },
    target: (e, view) => {
      const side = heroSide(view, e.targetId);
      return side !== null ? testid.hero(side) : locateInstance(view, e.targetId);
    },
  },
  healthLost: {
    animation: "jk-loss-pop",
    durationMs: 300,
    testid: "hero-<side>",
    fx: { recipe: "drain" },
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  healed: {
    animation: "jk-heal-pop",
    durationMs: 300,
    testid: "card-<targetId> | hero-<side>",
    fx: { recipe: "heal" },
    target: (e, view) => {
      const side = heroSide(view, e.targetId);
      return side !== null ? testid.hero(side) : locateInstance(view, e.targetId);
    },
  },
  divineShieldLost: {
    animation: "jk-shield-shatter",
    durationMs: 250,
    testid: "card-<instanceId>",
    fx: { recipe: "shieldBreak" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // A card destroyed off the board (R89 carries `owner`) has no element, so its pile stands in.
  destroyed: {
    animation: "jk-dissolve",
    durationMs: 350,
    testid: "card-<instanceId>",
    fx: { recipe: "death" },
    target: (e, view) =>
      instanceOrPile(view, e.instanceId, animTestid.graveyard(sideOf(view, e.owner))),
  },
  // §10.5 step 7: the card has finished resolving. R17 keys the post-resolution traps on this
  // moment, so the cue has to be visible whether the card is still in play or in its graveyard.
  cardResolved: {
    animation: "jk-card-resolved",
    durationMs: 150,
    testid: "resolved-<instanceId>",
    target: (e, view) =>
      e.permanent
        ? (locateInstance(view, e.instanceId) ?? animTestid.graveyard(sideOf(view, e.player)))
        : animTestid.graveyard(sideOf(view, e.player)),
  },
  // `owner` is the pile this card lands in (§3.4: a card goes to its owner's GY).
  enteredGraveyard: {
    animation: "jk-pile-pulse",
    durationMs: 150,
    testid: "graveyard-<side>",
    target: (e, view) => animTestid.graveyard(sideOf(view, e.owner)),
  },
  exiled: {
    animation: "jk-exile-fade",
    durationMs: 350,
    testid: "card-<instanceId>",
    fx: { recipe: "void" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.exile(sideOf(view, e.owner))),
  },
  // Card flies to its controller's hand: the event's owner is the hand's player (R747).
  bounced: {
    animation: "jk-bounce-to-hand",
    durationMs: 350,
    testid: "card-<instanceId>",
    fx: { recipe: "bounce" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.hand(sideOf(view, e.owner))),
  },
  // R317, R318: a burned card never enters the hand, so the hand region carries the motion, which
  // the board draws as its `burn-notice` (OverflowNotices.tsx).
  burned: {
    animation: "jk-hand-full",
    durationMs: 700,
    testid: "hand-<side>",
    fx: { recipe: "burn" },
    target: (e, view) => animTestid.hand(sideOf(view, e.owner)),
  },
  // R315, R318: a draw from an empty library; a "Fatigue N" badge rises from the pile
  // (`pile-notice`) and the `damage` row after it lands the hit.
  fatigue: {
    animation: "jk-fatigue",
    durationMs: 600,
    testid: "library-<side>",
    fx: { recipe: "fatigue" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  // R316, R318: a full library turns a card away; its `pile-notice` shows it face or back by R97.
  libraryOverflow: {
    animation: "jk-library-full",
    durationMs: 500,
    testid: "library-<side>",
    fx: { recipe: "overflow" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  discarded: {
    animation: "jk-discard-drop",
    durationMs: 300,
    testid: "hand-card-<instanceId>",
    fx: { recipe: "discard" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.hand(sideOf(view, e.owner))),
  },
  // The library pile, which both seats render: the drawn card is not in the hand yet.
  drawn: {
    animation: "jk-draw-slide",
    durationMs: 250,
    testid: "library-<side>",
    fx: { recipe: "draw" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  addedToHand: {
    animation: "jk-hand-edge",
    durationMs: 250,
    testid: "hand-<side>",
    fx: { recipe: "handGlint" },
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  shuffledIn: {
    animation: "jk-shuffle-in",
    durationMs: 300,
    testid: "library-<side>",
    fx: { recipe: "shuffle" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  buffed: {
    animation: "jk-stat-tick",
    durationMs: 250,
    testid: "card-<instanceId>",
    fx: { recipe: "buff" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // Keyword icon pops in; a loss (R46, `lost`) pops it out, on the card keywordLoss.ts marks `data-lost`.
  keywordGranted: {
    animation: "jk-icon-pop",
    durationMs: 200,
    testid: "card-<instanceId>",
    fx: { recipe: "keyword" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  counterChanged: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "card-<instanceId>",
    fx: { recipe: "counter" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // A discount usually lands on a card in hand.
  costChanged: {
    animation: "jk-gem-tick",
    durationMs: 200,
    testid: "card-<instanceId> | hand-card-<instanceId>",
    fx: { recipe: "glint" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  modifierChanged: {
    animation: "jk-badge-fade",
    durationMs: 200,
    testid: "modifiers-<side>",
    fx: { recipe: "glint" },
    target: (e, view) => animTestid.modifiers(sideOf(view, e.player)),
  },
  radiantSet: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "radiant" },
    target: (e, view) => zoneOfCard(view, e.zone, e.instanceId),
  },
  deradianted: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    target: (e, view) => zoneOfCard(view, e.zone, e.instanceId),
  },
  // Pre-update the old instance is the one on the board.
  transformed: {
    animation: "jk-spin-face",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "smoke" },
    target: (e, view) =>
      locateInstance(view, e.instanceId) ?? locateInstance(view, e.newInstanceId),
  },
  fused: {
    animation: "jk-fuse-merge",
    durationMs: 500,
    testid: "card-<instanceIds[0]>",
    fx: { recipe: "fuse" },
    target: (e, view) => {
      for (const id of e.instanceIds) {
        const found = locateInstance(view, id);
        if (found !== null) return found;
      }
      return locateInstance(view, e.resultInstanceId);
    },
  },
  positionSwitched: {
    animation: "jk-rotate-def",
    durationMs: 250,
    testid: "card-<instanceId>",
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  controlChanged: {
    animation: "jk-cross-center",
    durationMs: 450,
    testid: "zone-<side>-<row>-<lane>",
    fx: { recipe: "mindControl" },
    target: (e, view) => zoneTestid(view, e.controller, e.row, e.lane),
  },
  rotated: {
    animation: "jk-lane-slide",
    durationMs: 500,
    testid: "board",
    target: () => testid.board,
  },
  swapped: {
    animation: "jk-swap-cross",
    durationMs: 500,
    testid: "board",
    target: () => testid.board,
  },
  locked: {
    animation: "jk-chain-close",
    durationMs: 250,
    testid: "zone-<side>-<row>-<lane>",
    fx: { recipe: "lock" },
    target: (e, view) => zoneTestid(view, e.player, e.row, e.lane),
  },
  // Backrow card flips face-up, holds, then dissolves (or stays, for a Field Trap). R154 gives the event its
  // `row` and `lane`, so the zone the trap stands in is the element even on the seat that may not identify
  // the card: an opponent's face-down trap has no `instanceId` in the view (§10.8, R33), but its zone is
  // always on screen. The card itself is preferred when the viewer can see it (BUILD M5-T4 acceptance).
  trapFired: {
    animation: "jk-trap-flip",
    durationMs: 700,
    testid: "card-<instanceId>",
    fx: { recipe: "trap" },
    target: (e, view) =>
      locateInstance(view, e.instanceId) ?? zoneTestid(view, e.controller, e.row, e.lane),
  },
  attackDeclared: {
    animation: "jk-lunge",
    // R10182000: rise and hang, strike, contact and the way home; the next entry may start at the contact.
    durationMs: 700,
    testid: "card-<attackerId>",
    fx: { recipe: "lunge" },
    target: (e, view) => locateInstance(view, e.attackerId),
  },
  attackCancelled: {
    animation: "jk-snap-back",
    durationMs: 350,
    testid: "card-<attackerId>",
    fx: { recipe: "fizzle" },
    target: (e, view) => locateInstance(view, e.attackerId),
  },
  manaChanged: {
    animation: "jk-crystal-fill",
    durationMs: 150,
    testid: "mana-<side>",
    fx: { recipe: "mana" },
    target: (e, view) => animTestid.mana(sideOf(view, e.player)),
  },
  // Mana paid for a play or an activation; `manaChanged` sounds it.
  manaSpent: {
    animation: "jk-crystal-fill",
    durationMs: 150,
    testid: "mana-<side>",
    target: (e, view) => animTestid.mana(sideOf(view, e.player)),
  },
  turnStarted: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  turnEnded: {
    animation: "jk-grey-out",
    durationMs: 150,
    testid: "end-turn",
    target: () => testid.endTurn,
  },
  turnAutoEnded: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // Only the seat holding the prompt has a modal; the other shows a wait notice (§10.6, M5-T2) and
  // animates nothing, though the entry still spends its time so both seats advance in step.
  promptOpened: {
    animation: "jk-fade-in",
    durationMs: 150,
    testid: "prompt-modal",
    target: (e, view) => (e.player === view.viewer ? animTestid.prompt : null),
  },
  promptAnswered: {
    animation: "jk-fade-out",
    durationMs: 150,
    testid: "prompt-modal",
    target: (e, view) => (e.player === view.viewer ? animTestid.prompt : null),
  },
  // `player` offered, so the toast is the other seat's.
  drawOffered: {
    animation: "jk-toast-in",
    durationMs: 150,
    testid: "draw-toast",
    target: (e, view) => (e.player === view.viewer ? null : animTestid.drawToast),
  },
  // Both seats see the resolution.
  drawAnswered: {
    animation: "jk-toast-resolve",
    durationMs: 300,
    testid: "draw-toast",
    target: () => animTestid.drawToast,
  },
  // MD-D29, R1127: the emoter's hero shakes — the emote layer shows the emote itself (R644), so the
  // game animation only marks who sent it, and resolves instantly on an existing keyframe.
  emoted: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // BUILD's Duration is "—": the overlay is terminal and nothing waits on it, so its duration is 0.
  gameOver: {
    animation: "jk-result-overlay",
    durationMs: 0,
    testid: "result-overlay",
    target: () => testid.result,
  },

  // Patch v0.2.0 (docs/classic-sets.md B3, B5)

  // B5 E1: the card hangs at its hand edge while the window for a Counter is open. A card set
  // face-down is announced by its zone only (R97), so the other seat's hand region lifts.
  cardAnnounced: {
    animation: "jk-card-played",
    durationMs: 300,
    testid: "hand-card-<instanceId> | hand-<side>",
    fx: { recipe: "cast" },
    target: (e, view) =>
      sideOf(view, e.player) === "you"
        ? (locateInstance(view, e.instanceId) ?? animTestid.hand("you"))
        : animTestid.hand("opponent"),
  },
  countered: {
    animation: "jk-exile-fade",
    durationMs: 450,
    testid: "hand-card-<instanceId> | graveyard-<side> | exile-<side> | hand-<side>",
    fx: { recipe: "fizzle" },
    target: (e, view) => {
      const side = sideOf(view, e.player);
      const pile =
        e.to === "exile" ? animTestid.exile(side) : e.to === "hand" ? animTestid.hand(side) : animTestid.graveyard(side);
      return instanceOrPile(view, e.instanceId, pile);
    },
  },
  // B5 E2, E16: the card slides across the center line into the thief's hand.
  stolen: {
    animation: "jk-cross-center",
    durationMs: 450,
    testid: "hand-<side>",
    fx: { recipe: "mindControl" },
    target: (e, view) => animTestid.hand(sideOf(view, e.to)),
  },
  // B5 E20: the chain over the zone opens.
  unlocked: {
    animation: "jk-chain-close",
    durationMs: 250,
    testid: "zone-<side>-<row>-<lane>",
    fx: { recipe: "lock" },
    target: (e, view) => zoneTestid(view, e.player, e.row, e.lane),
  },
  // B3.2, R384: the card flares as its ability is used.
  activated: {
    animation: "jk-icon-pop",
    durationMs: 300,
    testid: "card-<instanceId>",
    fx: { recipe: "cast" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // B3.1, R383: the backrow card rises into its unit zone and scales in there as a Unit.
  animated: {
    animation: "jk-summon-scale",
    durationMs: 350,
    testid: "zone-<side>-units-<unitLane>",
    fx: { recipe: "summon" },
    target: (e, view) => zoneTestid(view, e.player, "units", e.unitLane),
  },
  deanimated: {
    animation: "jk-summon-scale",
    durationMs: 300,
    testid: "zone-<side>-backrow-<backrowLane>",
    fx: { recipe: "glint" },
    target: (e, view) => zoneTestid(view, e.player, "backrow", e.backrowLane),
  },
  // B3.3, R385: the card cracks and crumbles where it stands (a pile stands in off the board).
  crumbled: {
    animation: "jk-dissolve",
    durationMs: 400,
    testid: "card-<instanceId> | hand-card-<instanceId> | graveyard-<side>",
    fx: { recipe: "death" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.graveyard(sideOf(view, e.owner))),
  },
  // B3.4, R386: the changed numbers flash down.
  degraded: {
    animation: "jk-stat-tick",
    durationMs: 300,
    testid: "card-<instanceId> | hand-card-<instanceId>",
    fx: { recipe: "buff" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  upgraded: {
    animation: "jk-stat-tick",
    durationMs: 300,
    testid: "card-<instanceId> | hand-card-<instanceId>",
    fx: { recipe: "buff" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // Classic+ #41: the number KY's Constant set flashes on the card.
  numberChanged: {
    animation: "jk-stat-tick",
    durationMs: 300,
    testid: "card-<instanceId> | hand-card-<instanceId>",
    fx: { recipe: "glint" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // B5 E9: the new target shakes as the hit, the attack or the pick swings onto it.
  redirected: {
    animation: "jk-snap-back",
    durationMs: 350,
    testid: "card-<toId> | hero-<side>",
    fx: { recipe: "lunge" },
    target: (e, view) => {
      const side = heroSide(view, e.toId);
      return side !== null ? testid.hero(side) : locateInstance(view, e.toId);
    },
  },
  // B5 E7: the hero's health number is struck and rewritten.
  healthSet: {
    animation: "jk-loss-pop",
    durationMs: 400,
    testid: "hero-<side>",
    fx: { recipe: "drain" },
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // Classic #90: the quest badge ticks.
  questProgressed: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "card-<instanceId> | backrow-<side>",
    fx: { recipe: "counter" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.backrow(sideOf(view, e.player))),
  },
  questCompleted: {
    animation: "jk-radiant-pulse",
    durationMs: 500,
    testid: "card-<instanceId> | backrow-<side>",
    fx: { recipe: "radiant" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.backrow(sideOf(view, e.player))),
  },
  // Classic+ #35: the whole board rewinds.
  rolledBack: {
    animation: "jk-swap-cross",
    durationMs: 600,
    testid: "board",
    fx: { recipe: "rewind" },
    target: () => testid.board,
  },
  // R436: a reveal over the board names each effect Call to Chaos rolled, on both seats (fx/chaos.ts,
  // game/showcase/ChaosBanner.tsx).
  chaosRolled: {
    animation: "jk-banner",
    durationMs: 900,
    testid: "turn-banner",
    fx: { recipe: "chaos" },
    target: () => testid.banner,
  },
  // B5 E22: the card blinks out and back in its zone.
  flickered: {
    animation: "jk-summon-scale",
    durationMs: 300,
    testid: "zone-<side>-<row>-<lane>",
    fx: { recipe: "void" },
    target: (e, view) => zoneTestid(view, e.player, e.row, e.lane),
  },
  // B5 E3: the deck shakes and gives nothing.
  drawLimited: {
    animation: "jk-fatigue",
    durationMs: 300,
    testid: "library-<side>",
    fx: { recipe: "fizzle" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  // B5 E10: a banner says the turn was cut short.
  turnCutShort: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // R3925000: a banner says a loop reached the loop cap and stopped.
  loopCapped: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // R437: the mark's sigil brands the card in the mark's colors (fx/brand.ts), and its aura stays
  // on the card while the view lists the mark (cards/CardMarks.tsx).
  marked: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "brand" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // R676: a Glitch's outcome is announced on the turn banner; the view after it is the rest of the news.
  glitched: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // R983: a Feng Shui judged a play; the turn banner shows 吉 or 凶, the view after it the rewarded
  // or punished card.
  fengShui: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // ME-CN, R1301: the card's words turn Chinese. Only the language changed, so no effect decorates it.
  translated: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // R800: a discard a discard guard stopped — the hand shakes once; nothing leaves it.
  discardPrevented: {
    animation: "jk-fatigue",
    durationMs: 300,
    testid: "hand-<side>",
    fx: { recipe: "fizzle" },
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  // R1361, R1363 (MN05): the Armor took the whole hit, so no number, since nothing was dealt; the
  // effects layer blooms a shield over the target (fx/shield.ts).
  damageAbsorbed: {
    animation: "jk-armor-absorb",
    durationMs: 300,
    testid: "card-<targetId> | hero-<side>",
    fx: { recipe: "armor" },
    target: (e, view) => hitTestid(view, e.targetId),
  },
  // R5045000: a damage pool nullified part of a hit. The pool's card (S+ #42 Force Projector, S+ #123
  // Oct) pulses, and the effects layer carries the soak from it to the hit's target, where a shield
  // blooms with the nullified number (fx/cues.ts `nullify`), so a hit that seemed to do nothing shows
  // where it went.
  damageNullified: {
    animation: "jk-pool-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "nullify" },
    // A pool card the view does not show (R97) leaves the hit's target to carry the shield alone.
    target: (e, view) => locateInstance(view, e.instanceId) ?? hitTestid(view, e.targetId),
  },
  // R3857000: a hero kept Armor; its Armor badge ticks and the effects layer blooms a full shield
  // over the hero (fx/shield.ts), with no shake, since nothing struck it.
  armorGained: {
    animation: "jk-badge-tick",
    durationMs: 300,
    testid: "hero-<side>",
    fx: { recipe: "armor" },
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R5183000: a hit wore the hero's own Armor down by 1; its Armor badge ticks, no fx, since the hit
  // that wore it carries its own (a damage or an absorbed shield).
  armorWorn: {
    animation: "jk-badge-tick",
    durationMs: 300,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R961 (Meditative #39.2): the Jade Counter rose; the hero's Jade badge ticks, no fx.
  jadeChanged: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // ME-SECRET (MB05, R860–R864): a secret is kept, revealed or judged. No effect (FX "—"): the badge
  // by the hero is the change.
  secretChosen: {
    animation: "jk-badge-fade",
    durationMs: 300,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  secretRevealed: {
    animation: "jk-badge-fade",
    durationMs: 400,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  predicted: {
    animation: "jk-badge-fade",
    durationMs: 400,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // C+ #62 KY's Papaya (R831003): the curve is drawn across the board, cell to cell in lane order,
  // before what it meets is exiled.
  curveDrawn: {
    animation: "jk-curve-drawn",
    durationMs: 700,
    testid: "board",
    fx: { recipe: "curve" },
    target: () => testid.board,
  },
  // S+ #109 Lancer, #126 Vela, #127 Corvus (R3554005): the line is drawn from the source's zone
  // through the lattice cells to the tile, before what it meets is hit.
  lineDrawn: {
    animation: "jk-line-drawn",
    durationMs: 700,
    testid: "board",
    fx: { recipe: "line" },
    target: () => testid.board,
  },
  // R1183002: a banner says the AI plays the rest of the turn; the actions it takes follow as their
  // own events, each animated as a player's would be.
  autopilotEngaged: {
    animation: "jk-banner",
    durationMs: 600,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // R1839002: a Dormant card awakens where it lies; its Dormant badge falls away with the next view.
  awakened: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "brand" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // R3536005: a card evolves where it lies; its Evolved badge arrives with the next view.
  evolved: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId>",
    fx: { recipe: "brand" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // R1838001: a Trade. The trader's deck pulses as a card back goes from their hand into it; the
  // `shuffledIn` and `drawn` after it move the cards, backs for a seat that may not read them.
  traded: {
    animation: "jk-shuffle-in",
    durationMs: 300,
    testid: "library-<side>",
    fx: { recipe: "shuffle" },
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  // R7760020: a Disenchant drops the card from its owner's hand into their graveyard, drawn as a
  // discard is (it is none, R7760021); the `enteredGraveyard` after it pulses the pile.
  disenchanted: {
    animation: "jk-discard-drop",
    durationMs: 300,
    testid: "graveyard-<side>",
    fx: { recipe: "discard" },
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.graveyard(sideOf(view, e.player))),
  },
  // R1840005: the Credits count ticks by the hero, as the Jade Counter's does.
  marketCreditsChanged: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R1853003: a card bought at the Marketplace reaches its buyer's hand, and a card sold leaves it,
  // with no effect (FX "—"); the other seat's view names no card bought.
  marketBought: {
    animation: "jk-hand-edge",
    durationMs: 250,
    testid: "hand-<side>",
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  marketSold: {
    animation: "jk-hand-edge",
    durationMs: 250,
    testid: "hand-<side>",
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  // R1852000: a dead piece's copy merges into its owner's Dormant Starship, which the `fused` before it
  // drew; the Starship's piece count rises with the next view.
  starshipFused: {
    animation: "jk-fuse-merge",
    durationMs: 400,
    testid: "card-<instanceId>",
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // R1852003: the Starship launches where it stands, its Dormant badge gone and its name on its face.
  // R2801000: its set piece holds the countdown and the ignition; then it lifts off and lands.
  starshipLaunched: {
    animation: "jk-starship-launch",
    durationMs: 600,
    testid: "card-<instanceId>",
    fx: { recipe: "brand" },
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // Issue #1843 (R1843000): a card votes to remove a player; it flares where it stands, or the voted
  // player's backrow when the viewer cannot see it, and the log counts the tally.
  voteCast: {
    animation: "jk-radiant-pulse",
    durationMs: 400,
    testid: "card-<instanceId> | backrow-<side>",
    target: (e, view) => instanceOrPile(view, e.instanceId, animTestid.backrow(sideOf(view, e.player))),
  },
  votedOut: {
    animation: "jk-banner",
    durationMs: 1200,
    testid: "turn-banner",
    fx: { recipe: "banner" },
    target: () => testid.banner,
  },
  // R1843002: the fleer's hero fades out of the universe under a banner, before the result.
  fled: {
    animation: "jk-exile-fade",
    durationMs: 900,
    testid: "hero-<side>",
    fx: { recipe: "banner" },
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R1847001 (Stinkyscape #148): a player traveled one node of their starscape map, which redraws
  // from the view.
  starscapeTravelled: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R1850003: a permanent goes beneath the card that holds it. Pre-update it is still on the board;
  // the holder's own arrival, when it is new, is `summoned`.
  held: {
    animation: "jk-exile-fade",
    durationMs: 350,
    testid: "card-<instanceId>",
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // Issue #1855 (R1855000): an Anomaly replaces one side's board; the board tilts as for `swapped`,
  // before its cards' `exiled` and `summoned` play the cards going and coming.
  boardReplaced: {
    animation: "jk-swap-cross",
    durationMs: 500,
    testid: "board",
    target: () => testid.board,
  },
  // Issue #2652 (R2652001): one panel over the board holds a card's whole batch of coins or dice,
  // every coin spinning and every die tumbling at once and landing on its kept face (fx/rolls.ts),
  // before the entry of what it decided; the log and the showcase's live region say it in words.
  rolled: {
    animation: "jk-banner",
    durationMs: ROLLED_ENTRY_MS,
    testid: "turn-banner",
    fx: { recipe: "roll" },
    target: () => testid.banner,
  },
  // Issue #2783 (R2783000): a card's hook begins to resolve. A marker for #2782's cues to anchor on;
  // the hook's own events animate, so it resolves instantly on an existing keyframe, as `emoted` does.
  hookResolving: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.controller)),
  },
  // R5865403, R10019000: a Heroic option begins to resolve. Its pop-up (showcase/HeroicBanner.tsx) holds
  // the board before the option's own effects play.
  heroicOption: {
    animation: "jk-banner",
    durationMs: HEROIC_OPTION_MS,
    testid: "turn-banner",
    target: () => testid.banner,
  },
  // R8389003: the option a card took, chosen or rolled (fx/option.ts).
  optionTaken: {
    animation: "jk-banner",
    durationMs: OPTION_TAKEN_MS,
    testid: "turn-banner",
    fx: { recipe: "option" },
    target: () => testid.banner,
  },
  // R5865402: a luck-based roll kept less than its best; a marker.
  unlucky: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R7781009: a crit roll settled; a marker (the hit shows the crit).
  critRolled: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R8856000: a card's own chance, never sent to a client.
  outcomeRolled: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
  // R5865990: the moved Unit slides.
  unitMoved: {
    animation: "jk-lane-slide",
    durationMs: 400,
    testid: "card-<instanceId>",
    target: (e, view) => locateInstance(view, e.instanceId),
  },
  // §19: Jlore Jlards.
  // A purchase goes to its buyer's graveyard, or hand.
  bought: {
    animation: "jk-hand-edge",
    durationMs: 400,
    testid: "graveyard-<side>",
    target: (e, view) => animTestid.graveyard(sideOf(view, e.player)),
  },
  // A take goes to its taker's hand (R10743000).
  pileTaken: {
    animation: "jk-hand-edge",
    durationMs: 250,
    testid: "hand-<side>",
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  // The Valor count ticks.
  valorChanged: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "jlards-valor-<side>",
    target: (e, view) => jlardsTestid.valor(sideOf(view, e.player)),
  },
  // So does Prophet's.
  prophetChanged: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "jlards-prophet-<side>",
    target: (e, view) => jlardsTestid.prophet(sideOf(view, e.player)),
  },
  // A marker: the view's own count shows it.
  buysChanged: {
    animation: "jk-badge-tick",
    durationMs: 0,
    testid: "jlards-buys-<side>",
    target: (e, view) => jlardsTestid.buys(sideOf(view, e.player)),
  },
  // A threshold passed.
  gloryReached: {
    animation: "jk-badge-tick",
    durationMs: 300,
    testid: "jlards-valor-<side>",
    target: (e, view) => jlardsTestid.valor(sideOf(view, e.player)),
  },
  // A pile shut.
  pileLocked: {
    animation: "jk-badge-tick",
    durationMs: 200,
    testid: "jlards-pile-<pile>",
    target: (e) => jlardsTestid.pile(e.pile),
  },
  // The graveyard comes back as a new deck.
  libraryRecycled: {
    animation: "jk-shuffle-in",
    durationMs: 300,
    testid: "library-<side>",
    target: (e, view) => animTestid.library(sideOf(view, e.player)),
  },
  // A turn's hand goes to the graveyard.
  handCleared: {
    animation: "jk-hand-edge",
    durationMs: 250,
    testid: "hand-<side>",
    target: (e, view) => animTestid.hand(sideOf(view, e.player)),
  },
  // R7769005: a resource other than mana was gained: a marker for a watcher, resolved at once as
  // `hookResolving` is; the count's own event (Credits, Jade, a card to hand, the shop) animates.
  resourceGained: {
    animation: "jk-loss-pop",
    durationMs: 0,
    testid: "hero-<side>",
    target: (e, view) => testid.hero(sideOf(view, e.player)),
  },
};

/**
 * The table's row for `type`, or `undefined` for an event type this build has never seen: a tab left open
 * on an older bundle can receive one a newer patch added (issue #769). The widening cast lives at this
 * lookup alone, so a missing row for a known type is still a compile error.
 */
export function animationRow(type: string): AnimationRow | undefined {
  return (ANIMATIONS as unknown as Partial<Record<string, AnimationRow>>)[type];
}

/* Durations and reduced motion */

// settings/motion.ts holds these three so the router can read them (R2117000); this file's importers keep them.
export { REDUCED_MOTION_QUERY, prefersReducedMotion, reducedMotionNow } from "../settings/motion.ts";

/** `prefers-reduced-motion` collapses every duration to 0 (BUILD M5-T4); an unknown type has none (issue #769). */
export function durationFor(type: GameEventType, reducedMotion: boolean): number {
  return reducedMotion ? 0 : (animationRow(type)?.durationMs ?? 0);
}

export function targetFor(event: GameEvent, view: PlayerView): string | null {
  const row = animationRow(event.type);
  if (row === undefined) return null;
  const resolve = row.target as (e: GameEvent, v: PlayerView) => string | null;
  return resolve(event, view);
}

/* Planning: events → entries */

/**
 * Issue #124: how long a cast holds the board (a card another card cast, `runs.ts`), long enough for the
 * showcase to put the cast card up and the player to read it. Each cast gets a burst budget of its own, so
 * ten casts in one action (C+ #47 Jogg's Box) play at a pace that can be followed.
 */
export const CAST_ENTRY_MS = 800;
export const CAST_BUDGET_MS = 2200;
/** A run of events that reached a whole Deck, Graveyard or Exile, played once. */
export const ZONE_IMPACT_MS = 700;
/** A run of hits or heals that swept a whole side, played as one roll of fog. */
export const SWEEP_MS = 600;
/** R2800000: a set-piece card's run of removals, played as one entry its set piece draws (after its hold). */
export const WIPE_MS = 600;
/** R3338000: a Terminus card's signature run, played as one entry its set piece draws (after its hold). */
export const SIGNATURE_RUN_MS = 1_200;
/** R2801000: one piece's bolt-on into its Dormant Starship, the `starshipFused` row's time. */
export const STARSHIP_FUSE_MS = ANIMATIONS.starshipFused.durationMs;
/** R2801000: a fuse run staggers this many pieces at most; any more land with the last of them. */
export const STARSHIP_FUSE_STAGGERED_MAX = 6;

/**
 * R2801000: how long a run of `n` pieces fusing into one Starship plays: one bolt-on, and each later
 * piece `FX_STARSHIP_FUSE_STAGGER_MS` after the one before, up to `STARSHIP_FUSE_STAGGERED_MAX`.
 */
export function starshipFuseMs(n: number): number {
  return STARSHIP_FUSE_MS + (Math.min(Math.max(n, 1), STARSHIP_FUSE_STAGGERED_MAX) - 1) * FX_STARSHIP_FUSE_STAGGER_MS;
}

/**
 * One unit of motion: usually one event, two for the collapsed `cardPlayed` + `summoned` pair, which BUILD
 * M5-T4 requires the client to play "as one motion". Issue #124 adds three more shapes, each marked so the
 * effects layer, the showcase and the sound director can tell (`runs.ts`).
 */
export type AnimationEntry = {
  events: readonly GameEvent[];
  /** The type `data-animating` reports for this entry's leading element. */
  type: GameEventType;
  durationMs: number;
  /**
   * Every element this entry marks, testid → the type to write into `data-animating`. Empty when this
   * seat renders nothing for the event.
   */
  frames: ReadonlyMap<string, GameEventType>;
  /** The view this entry was planned against: the board as it stood before its events. */
  view: PlayerView;
  /**
   * A card another card cast (§6.3 Cast): its `cardPlayed` and the announce before it. `by` is the casting
   * card's definition (R97's sentinel when the view hides it), `ordinal` which of its casts this is, 1 on.
   * R8519002: `total` is how many it makes in all, once that is known and the batch has causes.
   */
  cast?: { by: string; ordinal: number; total?: number };
  zone?: ZoneImpact;
  sweep?: Sweep;
  /** R10019000: a Heroic ability's pop-up is shown while this entry holds (a cue, or an Activate it granted). */
  heroic?: true;
  /** R2800000: a set-piece card's hook removed these cards in one run, which its set piece claims. */
  wipe?: Wipe;
  /** R2801000: Starship Pieces fused, one after another, into one Dormant Starship (`fuseRunAt`). */
  fuse?: StarshipFuse;
  /** R10182000: a lunge whose next entry starts at its contact: the attackers going home under it (`handOverEntries`). */
  handover?: readonly string[];
  /** R2801000: a Starship launched, which the Starship's set piece claims (`starshipClaim`). */
  launch?: StarshipLaunch;
  /** R3337003: an Anomaly laid, its side's cards going and its board's coming, which its set piece claims (`anomalyClaim`). */
  rift?: AnomalyRift;
  /** #185: a Unit the viewer can see lands in this entry, this hard (`slamEntries`). */
  slam?: EntrySlam;
  /**
   * R10183000: a Unit played from the hand charges before it flies (`chargeEntries`): the card
   * swells and lights up for `ms` ahead of the entry's motion, inside the entry's `durationMs`.
   */
  charge?: { ms: number };
  /** R2722001: a Legendary or Mythic card the viewer can read makes its entrance in this entry (`entranceEntries`). */
  entrance?: EntryEntrance;
  /** R2785000: this entry is its action's set piece and holds the game for one capped beat (`setPieceEntries`). */
  setPiece?: EntrySetPiece;
  /** #3347: the decks riffle once this entry's own motion is over (`riffleEntries`). */
  riffle?: EntryRiffle;
  /**
   * R10185000: the cards of the viewer's own this entry draws, which DrawReveal.tsx shows large on their way to
   * the hand in place of the effects layer's card back (`drawRevealEntries`). Absent: none, and the draw plays as
   * any other.
   */
  drawReveal?: readonly string[];
  /** Jlore Jlards' end-of-turn draw, one run of its events, which `jlards/HandDeal.tsx` draws in place of a cast each. */
  deal?: HandDeal;
  /** R3338000: a Terminus card's signature moment, one run of its hook's events (or its first cast), which its set piece claims. */
  signature?: EntrySignature;
  /**
   * Issue #8515: the Units summoned earlier in this batch that later events send to attack, standing
   * in while the board still shows the pre-batch view. The board overlays them on its empty lanes;
   * absent when nothing in the batch needs one, so entries planned without a resolver stay as they are.
   */
  landed?: readonly LandedUnit[];
  /** R8519000: the card this entry's events answer, where it shows and what it reaches. Absent when the view names no cause. */
  cause?: EntryCause;
  /** R8519000: this entry is a cause beat: one with no events of its own, or a cast, whose face is the beat. */
  beat?: CauseBeat;
  /** R8519002: in a long chain, a run of repeats played once under its count. */
  merged?: MergedRun;
  /** R10186000: every copy of one card its source summoned after the first, landing together (`waveEntries`). */
  wave?: SummonWave;
  /** R10440001: the board once this entry is over (`showSteps`). Absent: the one before it stays. */
  show?: PlayerView;
};

/** What a batch brings beside its events: their causes, and the boards along them (R10440001). */
export type BatchContext = Partial<CauseContext> & {
  /** The boards after some of the batch's events, oldest first (`trail.ts`). */
  steps?: readonly TrailStep[];
  /** The board the batch leads to, shown as its last entry ends when more is queued behind it. */
  end?: PlayerView;
};

/** R10186000: how many copies land in the entry, and the zones they land in. */
export type SummonWave = { count: number; zones: readonly string[] };

/**
 * #3347: one riffle of the shuffled decks, after the last shuffle of an action. `sides` are the decks
 * that riffle ("you" first), `delayMs` is how long into the entry it starts (the entry's own motion
 * before it), and `ms` how long it takes: 0 under reduced motion or with the effects off, where the riffle snaps to its end.
 */
export type EntryRiffle = { sides: Side[]; delayMs: number; ms: number };

/** #3347: a `shuffledIn` or a `traded`, the events that shuffle a library. */
export function isShuffle(event: GameEvent): boolean {
  return event.type === "shuffledIn" || event.type === "traded";
}

/** #3347: the last shuffle of one action's events, the one its riffle follows; null when it shuffles nothing. */
export function lastShuffleOf(events: readonly GameEvent[]): GameEvent | null {
  return events.findLast(isShuffle) ?? null;
}

/**
 * #3347: marks the entry holding the last shuffle of an action so its deck riffles once (one riffle per
 * action, however many cards went in), after the entry's own motion, and lengthens the entry by it.
 * `sides` are every deck the action shuffled. The riffle's time is the table's `RIFFLE_MS` at the
 * viewer's speed (R201); `reduced` marks it 0 and keeps the entry as it is. Needs only public events
 * (CLAUDE.md rule 7), and the entries without a shuffle come back untouched.
 */
export function riffleEntries(
  entries: readonly AnimationEntry[],
  options: { reduced: boolean; speed: number },
): AnimationEntry[] {
  let last = -1;
  entries.forEach((entry, i) => {
    if (entry.events.some(isShuffle)) last = i;
  });
  const marked = entries[last];
  if (marked === undefined) return [...entries];
  const sides: Side[] = [];
  for (const entry of entries) {
    for (const event of entry.events) {
      if (event.type !== "shuffledIn" && event.type !== "traded") continue;
      const side = sideOf(entry.view, event.player);
      if (!sides.includes(side)) sides.push(side);
    }
  }
  if (sides[0] === "opponent") sides.reverse();
  const ms = options.reduced ? 0 : Math.round(RIFFLE_MS / normalizeSpeed(options.speed));
  const riffle: EntryRiffle = { sides, delayMs: marked.durationMs, ms };
  return entries.map((entry, i) => (i === last ? { ...entry, riffle, durationMs: entry.durationMs + ms } : entry));
}

/**
 * R3338000: the card whose signature an entry is: its readable definition, its instance and its
 * controller, as the seat's own stream named them (R202).
 */
export type EntrySignature = Signature;

/**
 * #185: one landing's share of its action's slam (SLAM_BURST): the tier sets the look and the sound,
 * and the hit-stop, shake and anticipation are what is left of the action's totals when it lands.
 */
export type EntrySlam = {
  instanceId: string;
  side: Side;
  /** The zone the Unit lands in, as the entry's board draws it (null when it draws none). */
  zone: string | null;
  tier: SlamTier;
  hitStopMs: number;
  shakePx: number;
  shakeMs: number;
  /** Inside the entry's `durationMs`: the Unit hangs this long before its landing motion starts. */
  anticipationMs: number;
};

export type LandingEvent = Extract<GameEvent, { type: "summoned" | "animated" }>;

/** #185: the tier a landing Unit slams at, or null when it slams not at all (a Unit the viewer cannot see). */
export type SlamResolver = (event: LandingEvent) => SlamTier | null;

/**
 * R10183000: the tier a played Unit charges at, or null when its entry flies as it does today
 * (`game/unitCharge.ts`). The effects layer and the sound director read the entry's `charge`;
 * the queue owns the beat (R200).
 */
export type ChargeResolver = (entry: AnimationEntry) => SlamTier | null;

/**
 * R10440001: gives each entry the board to show as it ends: the newest step that holds no event of an entry still
 * to play, since grouping and reordering put a late event in an early entry; after the last entry with events,
 * `end`. An entry that would show the board already standing carries none.
 */
export function showSteps(
  entries: readonly AnimationEntry[],
  events: readonly GameEvent[],
  steps: readonly TrailStep[],
  end: PlayerView | undefined,
): AnimationEntry[] {
  const place = new Map(events.map((event, at) => [event, at]));
  const boards: (PlayerView | undefined)[] = [];
  let left = Infinity;
  for (const entry of entries.toReversed()) {
    boards.unshift(left === Infinity ? end : stepBy(steps, left)?.view);
    for (const event of entry.events) left = Math.min(left, place.get(event) ?? Infinity);
  }
  let standing: PlayerView | undefined;
  return entries.map((entry, i) => {
    const show = boards[i];
    if (show === undefined || show === standing) return entry;
    standing = show;
    return { ...entry, show };
  });
}

/** The Unit an event lands, when it lands one the viewer may see (R97: never behind the sentinel). */
export function landingOf(event: GameEvent): LandingEvent | null {
  if (event.type === "animated") return event.defId === HIDDEN_ID ? null : event;
  if (event.type === "summoned") return event.row === "units" && event.defId !== HIDDEN_ID ? event : null;
  return null;
}

/**
 * Issue #8515: a Unit summoned earlier in the same batch, standing in for it while the board still
 * shows the pre-batch view. Only a Unit a later event of the same batch sends to attack (its
 * `attackDeclared.attackerId`), so an ordinary landing keeps its present look. Never a rule
 * (CLAUDE.md rule 7): the face comes from the `summoned` event and the newest view or the catalog.
 */
export type LandedUnit = {
  instanceId: string;
  side: Side;
  row: "units";
  lane: number;
  unit: UnitView;
};

/** Issue #8515: the stand-in Unit a landing event draws, or null when it draws none (R97's sentinel). */
export type LandedResolver = (event: LandingEvent) => UnitView | null;

/** Where a landing event (`landingOf`, so in a unit zone) stands on the board it was planned for. */
function landedPlace(base: PlayerView, event: LandingEvent): { side: Side; row: "units"; lane: number } {
  return { side: sideOf(base, event.player), row: "units", lane: event.type === "summoned" ? event.lane : event.unitLane };
}

/**
 * Issue #8515: `base` with `landed` laid over its empty lanes. Lanes already holding a Unit keep
 * it: the overlay never replaces or stacks. Returns the base view itself when nothing lands, so an
 * entry planned with no stand-in keeps the exact object it was planned against.
 */
export function withLanded(base: PlayerView, landed: readonly LandedUnit[]): PlayerView {
  const youUnits = [...base.you.units];
  const opponentUnits = [...base.opponent.units];
  let laid = false;
  for (const entry of landed) {
    const units = entry.side === "you" ? youUnits : opponentUnits;
    const at = entry.lane - 1;
    // Only an empty lane is null: one off the board is undefined.
    if (units[at] !== null) continue;
    units[at] = entry.unit;
    laid = true;
  }
  if (!laid) return base;
  return {
    ...base,
    you: { ...base.you, units: youUnits },
    opponent: { ...base.opponent, units: opponentUnits },
  };
}

/** R10354003: `base` with what the `buffed` of `events` did to its Units, so that a card reads as it does when it strikes. */
export function withBuffed(base: PlayerView, events: readonly GameEvent[]): PlayerView {
  const changes = new Map<string, { attack: number; health: number }>();
  for (const event of events) {
    if (event.type !== "buffed") continue;
    const before = changes.get(event.instanceId) ?? { attack: 0, health: 0 };
    changes.set(event.instanceId, { attack: before.attack + event.attack, health: before.health + event.health });
  }
  if (changes.size === 0) return base;
  const buffed = <Slot extends PlayerView["you"]["units"][number] | PlayerView["you"]["backrow"][number]>(slot: Slot): Slot => {
    if (slot === null) return slot;
    if ("faceDown" in slot) return slot.faceDown || slot.unit === undefined ? slot : { ...slot, unit: buffed(slot.unit) };
    const change = changes.get(slot.instanceId);
    if (change === undefined) return slot;
    return { ...slot, attack: Math.max(0, slot.attack + change.attack), health: slot.health + change.health, maxHealth: slot.maxHealth + change.health };
  };
  const side = (seat: PlayerView["you"]): PlayerView["you"] => ({ ...seat, units: seat.units.map(buffed), backrow: seat.backrow.map(buffed) });
  return { ...base, you: side(base.you), opponent: side(base.opponent) };
}

/**
 * #185: gives each entry that lands a visible Unit its slam, out of one action's SLAM_BURST totals (the
 * entries play one after another, so Units landing together stagger by themselves). Under reduced motion
 * there is no anticipation and no shake; the hit-stop stays (#57).
 */
export function slamEntries(entries: readonly AnimationEntry[], slamOf: SlamResolver, reducedMotion: boolean): AnimationEntry[] {
  const left: { hitStopMs: number; shakePx: number; anticipationMs: number } = { ...SLAM_BURST };
  return entries.map((entry) => {
    // R3337003: an Anomaly's cards land out of its rift, the set piece's own landing, not a slam.
    if (entry.rift !== undefined) return entry;
    for (const event of entry.events) {
      const landing = landingOf(event);
      if (landing === null) continue;
      const tier = slamOf(landing);
      if (tier === null) continue;
      const feel = UNIT_SLAM[tier];
      const take = (want: number, key: keyof typeof left): number => {
        const got = Math.max(0, Math.min(want, left[key]));
        left[key] -= got;
        return got;
      };
      const slam: EntrySlam = {
        instanceId: landing.instanceId,
        side: sideOf(entry.view, landing.player),
        zone: targetFor(landing, entry.view),
        tier,
        hitStopMs: take(feel.hitStopMs, "hitStopMs"),
        shakePx: reducedMotion ? 0 : take(feel.shakePx, "shakePx"),
        shakeMs: reducedMotion ? 0 : feel.shakeMs,
        anticipationMs: reducedMotion || entry.durationMs <= 0 ? 0 : take(feel.anticipationMs, "anticipationMs"),
      };
      return { ...entry, slam, durationMs: entry.durationMs + slam.anticipationMs };
    }
    return entry;
  });
}

/**
 * R10186000: the slam `event`'s Unit lands with in `entry`: the entry's own, or for another copy of its wave the
 * same slam on that copy's zone, with no hit-stop or shake of its own (one each for the whole wave).
 */
export function slamFor(entry: AnimationEntry, event: LandingEvent): EntrySlam | undefined {
  const { slam } = entry;
  if (slam === undefined || slam.instanceId === event.instanceId) return slam;
  if (entry.wave === undefined) return undefined;
  return { ...slam, instanceId: event.instanceId, zone: targetFor(event, entry.view), hitStopMs: 0, shakePx: 0, shakeMs: 0 };
}

/* ----- R10186000: several copies of one card, landing as one and then all the rest ----- */

/** R10186000: the fewest copies that land as a wave: two are as quick one after the other. */
export const WAVE_MIN = 3;

/** The plain landing an entry is, when it could be one of a wave: a readable Unit its source summoned into a unit zone. */
function waveLanding(entry: AnimationEntry, alone: (entry: AnimationEntry) => boolean): Extract<GameEvent, { type: "summoned" }> | null {
  const [event] = entry.events;
  if (entry.events.length !== 1 || event?.type !== "summoned" || entry.durationMs <= 0) return null;
  if (event.row !== "units" || event.defId === HIDDEN_ID || event.sourceId === undefined || event.sourceId === HIDDEN_ID) return null;
  // One that came back by a keyword (R2783001), or was another card, is no copy its source made.
  if (event.via !== undefined || event.formerId !== undefined) return null;
  return pinned(entry) || entry.launch !== undefined || alone(entry) ? null : event;
}

/** A hook's marker, which plays nothing: it may stand between two copies. */
function isMarker(entry: AnimationEntry): boolean {
  return entry.durationMs <= 0 && entry.events.every((event) => event.type === "hookResolving");
}

/**
 * R10186000: `WAVE_MIN` or more copies one source summons in a row play as the first landing and then one entry
 * for all the rest, so six copies take the time of two. A copy is the same readable definition for the same
 * player, into a lane of its own, answering the same cause (R8519000). No event moves: a marker between two of
 * the rest is played where it stood, inside their entry. The entry is planned against the last copy's view, whose
 * stand-ins (#8515) hold every earlier one's. `alone` names the entries that keep a beat of their own (a
 * Legendary's or a Mythic's entrance, a set piece). Under reduced motion no entry has a length, so none joins.
 */
export function waveEntries(entries: readonly AnimationEntry[], alone: (entry: AnimationEntry) => boolean = () => false): AnimationEntry[] {
  const out: AnimationEntry[] = [];
  let i = 0;
  while (i < entries.length) {
    const first = entries[i];
    if (first === undefined) break;
    out.push(first);
    i += 1;
    const landing = waveLanding(first, alone);
    if (landing === null) continue;
    const lanes = new Set([landing.lane]);
    const at: number[] = [];
    for (let j = i; j < entries.length; j += 1) {
      const next = entries[j];
      if (next === undefined || isMarker(next)) continue;
      const copy = waveLanding(next, alone);
      if (copy === null || lanes.has(copy.lane) || next.cause?.key !== first.cause?.key) break;
      if (copy.defId !== landing.defId || copy.player !== landing.player || copy.sourceId !== landing.sourceId) break;
      lanes.add(copy.lane);
      at.push(j);
    }
    const [from, to] = [at[0], at.at(-1)];
    if (from === undefined || to === undefined || at.length + 1 < WAVE_MIN) continue;
    out.push(...entries.slice(i, from), landTogether(entries.slice(from, to + 1), at.length));
    i = to + 1;
  }
  return out;
}

/** R10186000: `run` as one entry: a wave's `count` copies after the first, and the markers between them. */
function landTogether(run: readonly AnimationEntry[], count: number): AnimationEntry {
  const [head, last] = [run[0], run.at(-1)];
  if (head === undefined || last === undefined) throw new Error("a wave has copies");
  const frames = new Map(run.flatMap((entry) => [...entry.frames]));
  const causes = run.flatMap((entry) => (entry.cause === undefined ? [] : [entry.cause]));
  return {
    ...head,
    events: run.flatMap((entry) => entry.events),
    frames,
    view: last.view,
    ...(last.landed === undefined ? {} : { landed: last.landed }),
    ...(head.cause === undefined
      ? {}
      : { cause: { ...head.cause, targets: causes.flatMap((cause) => cause.targets), links: causes.flatMap((cause) => cause.links) } }),
    wave: { count, zones: [...frames.keys()] },
  };
}

/* ----- R2722001, R2722002: a Legendary's or a Mythic's entrance, and a Mythic's takeover ----- */

/**
 * R2722001: the beat a readable Mythic's takeover asks to hold its entry for, before the entry's motion
 * starts: the effects layer draws the takeover inside the entry (it holds nothing itself, R200). Since
 * R2785000 the takeover is a set piece (`TAKEOVER_SET_PIECE`), held by `setPieceEntries` as every one is.
 */
export const TAKEOVER_HOLD_MS = 1_000;

/* ----- R2785000: a set piece, the one beat per action that may hold the game ----- */

/** R2785000: the beat a set piece asks for at speed 1, when its claim names no other (the takeover asks `TAKEOVER_HOLD_MS`). */
export const SET_PIECE_HOLD_MS = 2_000;
/** R2785000: the longest a set piece holds the game, in real time, whatever it asks and whatever the speed. */
export const SET_PIECE_HOLD_CAP_MS = 3_000;
/** R2785000: the most a set piece asks for under Big moments' "short". */
export const SET_PIECE_SHORT_HOLD_MS = 600;
/** R2785000: how many set pieces one action may hold; a later claim in the same action plays with no hold. */
export const SET_PIECES_PER_ACTION = 1;
/** R2785000: how long into a hold the "Tap to skip" hint waits before it fades in. */
export const SET_PIECE_SKIP_HINT_MS = 500;
/** R2785000: the key of a Mythic's takeover (R2722001), the first set piece. */
export const TAKEOVER_SET_PIECE = "takeover";
/** R2801000: the key of a Starship's launch, and the beat it asks for at speed 1 (the cap still bounds it). */
export const STARSHIP_SET_PIECE = "starship";
export const STARSHIP_LAUNCH_HOLD_MS = 2_400;
/** R3337003: the key of an Anomaly's rift, and the beat it asks for at speed 1: the tear, the pull, the flare and the title card (under the cap). */
export const ANOMALY_SET_PIECE = "anomaly";
export const ANOMALY_RIFT_HOLD_MS = 2_800;
/** R3337003: a rift entry's own motion after its hold: the new board's cards falling out of the rift onto their zones. */
export const ANOMALY_LAND_MS = 900;

/**
 * R2785000: an entry's set piece. `holdMs` is its beat as held, inside the entry's `durationMs` and
 * ahead of its motion: speed-scaled, set by Big moments and capped (`setPieceHoldMs`).
 */
export type EntrySetPiece = { key: string; holdMs: number };

/**
 * R2785000: what claims an entry as a set piece: its key and the beat it asks for at speed 1. R7053000: a
 * win piece is a beat of its own (`ownBeat`): it holds outside SET_PIECES_PER_ACTION, may claim an entry
 * of no duration (`gameOver`'s), and lands `tailMs` after its hold.
 */
export type SetPieceClaim = { key: string; holdMs: number; shortHoldMs?: number; ownBeat?: true; tailMs?: number };

/** R2785000: the set piece an entry is, or null. It reads only the entry, whose events are the seat's own (R202). */
export type SetPieceClaimer = (entry: AnimationEntry) => SetPieceClaim | null;

/**
 * R2722001: a Legendary's or a Mythic's entrance in an entry, on a seat that can read the card.
 * `reveal`: a hidden card making it as it reveals (R2722002). `anchor`: the element it centres on,
 * the zone that flipped for a reveal (R154), or null when the entry's board draws none. A Mythic's
 * takeover holds through the entry's `setPiece` (R2785000), not here.
 */
export type EntryEntrance = {
  tier: "mythic" | "legendary";
  instanceId: string;
  defId: string;
  player: PlayerId;
  reveal: boolean;
  anchor: string | null;
  /**
   * R2800000: this Mythic's own wipe in the same action is the action's set piece, so its takeover
   * yields to it: the entrance claims no hold and draws no takeover. R3337003: so is the rift its play lays.
   */
  yielded?: true;
};

/** R2722001: the public catalog's type and rarity (a token's printed one) of a readable card, or null. */
export type EntranceResolver = (defId: string) => { type: CardType; rarity: string | undefined; printedRarity?: string | undefined } | null;

/** The wait inside an entry before its motion starts: a slam's anticipation, a set piece's hold (R2785000) and a played Unit's charge (R10183000). */
export function leadMs(entry: Pick<AnimationEntry, "slam" | "setPiece" | "charge">): number {
  return (entry.slam?.anticipationMs ?? 0) + (entry.setPiece?.holdMs ?? 0) + (entry.charge?.ms ?? 0);
}

/** R2722001, R2785000: a readable Mythic's entrance claims its entry as the takeover set piece (R3338000: unless it yielded). R3345000: short hold is 500ms. */
export function takeoverClaim(entry: AnimationEntry): SetPieceClaim | null {
  return entry.entrance?.tier === "mythic" && entry.entrance.yielded !== true && entry.entrance.defId !== HIDDEN_ID
    ? { key: TAKEOVER_SET_PIECE, holdMs: TAKEOVER_HOLD_MS, shortHoldMs: TAKEOVER_HOLD_MS / 2 }
    : null;
}

/**
 * R2785000: how long a set piece that asks `askedMs` at speed 1 holds the game. Big moments' "off" holds
 * nothing and "short" at most `SET_PIECE_SHORT_HOLD_MS` (or `shortHoldMs` if specified, R3345000); the effects speed scales it (R201), never below
 * `MIN_ENTRY_MS` and never past `SET_PIECE_HOLD_CAP_MS`.
 */
export function setPieceHoldMs(askedMs: number, bigMoments: FxBigMoments, speed: number, shortHoldMs?: number): number {
  if (askedMs <= 0 || bigMoments === "off") return 0;
  const beat = bigMoments === "short" ? Math.min(askedMs, shortHoldMs ?? SET_PIECE_SHORT_HOLD_MS) : askedMs;
  return Math.max(MIN_ENTRY_MS, Math.min(SET_PIECE_HOLD_CAP_MS, scaleForSpeed(beat, speed)));
}

/**
 * R2785000: gives the first entries of one action (one call) that `claimOf` claims, at most
 * `SET_PIECES_PER_ACTION`, their `setPiece`, adding its hold to the entry's `durationMs` ahead of its
 * motion; the queue pins it against the burst budget. A later claim in the same action, an entry that
 * plays no time, Reduce motion, the effects off and Big moments' "off" hold nothing. R2800000: a
 * Mythic's entrance whose own wipe in the action is claimed yields to it, claiming nothing. R3338000: so
 * does one whose own signature is, and an entry whose entrance yielded may still be claimed for another
 * set piece (a Terminus Trap's firing is its own signature's entry). R3405000: a Mythic takes over once an
 * action, so a later copy's entrance of one that took over yields too. R7053000: a win piece's claim
 * (`ownBeat`) holds the `gameOver` entry alone, outside the per-action count (`ownBeat`).
 */
export function setPieceEntries(
  entries: readonly AnimationEntry[],
  claimOf: SetPieceClaimer,
  opts: { reduced: boolean; bigMoments: FxBigMoments; speed: number },
): AnimationEntry[] {
  let held = 0;
  // R2800000, R3338000: a Mythic whose own wipe or signature in this action is a set piece yields its takeover to it;
  // R3337003: and so does one whose play lays an Anomaly, to its rift (Anomaly Found! prints Mythic).
  const own = new Set<string | null | undefined>();
  for (const entry of entries) {
    if (claimOf(entry) !== null) own.add(entry.wipe?.sourceId ?? entry.signature?.sourceId ?? entry.rift?.sourceId);
  }
  // R3405000: one card takes over once an action: a second copy's entrance (a flood of Yile's Viruses) yields.
  const tookOver = new Set<string>();
  return entries.map((given) => {
    const entrance = given.entrance;
    const yields = entrance?.tier === "mythic" && (own.has(entrance.instanceId) || tookOver.has(entrance.defId));
    if (entrance?.tier === "mythic" && !yields) tookOver.add(entrance.defId);
    const entry = yields ? { ...given, entrance: { ...entrance, yielded: true as const } } : given;
    if (opts.reduced) return entry;
    // R7053000: the game is over and no clock runs, so a win piece holds as a beat of its own.
    if (entry.type === "gameOver") return ownBeat(entry, claimOf(entry), opts);
    if (held >= SET_PIECES_PER_ACTION || entry.durationMs <= 0) return entry;
    const claim = claimOf(entry);
    if (claim === null || claim.ownBeat === true) return entry;
    const holdMs = setPieceHoldMs(claim.holdMs, opts.bigMoments, opts.speed, claim.shortHoldMs);
    if (holdMs <= 0) return entry;
    held += 1;
    return { ...entry, setPiece: { key: claim.key, holdMs }, durationMs: entry.durationMs + holdMs };
  });
}

/**
 * R7053000: a `gameOver` entry a win piece claims (`ownBeat`), held for its beat (Big moments and the
 * speed set it, as every set piece's) and then its landing, `tailMs` at the speed; any other claim, and a
 * hold of nothing (Big moments "off"), leaves it as it was.
 */
function ownBeat(entry: AnimationEntry, claim: SetPieceClaim | null, opts: { bigMoments: FxBigMoments; speed: number }): AnimationEntry {
  if (claim?.ownBeat !== true) return entry;
  const holdMs = setPieceHoldMs(claim.holdMs, opts.bigMoments, opts.speed, claim.shortHoldMs);
  if (holdMs <= 0) return entry;
  const landMs = scaleForSpeed(claim.tailMs ?? 0, opts.speed);
  return { ...entry, setPiece: { key: claim.key, holdMs }, durationMs: entry.durationMs + holdMs + landMs };
}

/** R2722001: the entrance a card of this public rarity (a token's printed one) makes, or null. */
function entranceTierOf(info: ReturnType<EntranceResolver>): EntryEntrance["tier"] | null {
  const rarity = info?.printedRarity ?? info?.rarity;
  if (rarity === "Mythic") return "mythic";
  return rarity === "Legendary" ? "legendary" : null;
}

function isTrapType(type: CardType): boolean {
  return type === "Trap" || type === "Field Trap";
}

/**
 * R2722002: the card `event` makes its entrance for on the seat it was planned for, or null: a
 * face-up play of a Unit or Spell (never a set, never a Trap's), a Unit put onto the field without a
 * play (R3405000: or a Mythic Field Spell put there face up), or a hidden card's first firing the seat
 * reads. Every one names its card in the seat's own event (R202).
 */
function entranceAt(event: GameEvent, resolve: EntranceResolver): { instanceId: string; defId: string; player: PlayerId; reveal: boolean } | null {
  switch (event.type) {
    case "cardPlayed": {
      if (isFaceDownSet(event)) return null;
      const info = resolve(event.defId);
      return info === null || isTrapType(info.type) ? null : { instanceId: event.instanceId, defId: event.defId, player: event.player, reveal: false };
    }
    case "summoned": {
      if (event.defId === HIDDEN_ID) return null;
      const card = { instanceId: event.instanceId, defId: event.defId, player: event.player, reveal: false };
      if (event.row === "units") return card;
      // R3405000: a Mythic Field Spell put onto the field face up without a play (The Cane, by Pareto
      // Optimality) enters as it lands; one set face down (its fresh id's `formerId`, R227) never does, and a
      // played one entered on its `cardPlayed` already (`seen`).
      if (event.formerId !== undefined) return null;
      const info = resolve(event.defId);
      return info?.type === "Field Spell" && info.rarity === "Mythic" ? card : null;
    }
    case "trapFired":
      return firstReveal(event) ? { instanceId: event.instanceId, defId: event.defId, player: event.controller, reveal: true } : null;
    default:
      return null;
  }
}

/**
 * R2722001: gives each entry where a readable Legendary or Mythic card makes its entrance its
 * `entrance`, once per play or reveal (`seen`, kept by the queue across actions, so a played Unit's
 * `summoned` in a batch after a prompt adds none, while its next play enters again). It holds nothing:
 * a Mythic's entrance claims its entry as the takeover set piece (`takeoverClaim`, R2785000).
 */
export function entranceEntries(
  entries: readonly AnimationEntry[],
  resolve: EntranceResolver,
  opts: { seen: Set<string> },
): AnimationEntry[] {
  return entries.map((entry) => {
    for (const event of entry.events) {
      const card = entranceAt(event, resolve);
      // A face-up play is always a fresh entrance, as its intro is (R1350): a card bounced and played
      // again keeps its id but enters again. Its own `summoned`, a reveal or a firing enter once.
      if (card === null || (event.type !== "cardPlayed" && opts.seen.has(card.instanceId))) continue;
      const info = resolve(card.defId);
      if (info === null) continue;
      const tier = entranceTierOf(info);
      if (tier === null) continue;
      opts.seen.add(card.instanceId);
      // A played Unit lands in the zone its own summoned names in the same entry: the entrance centres there.
      // R3389000: so does a Field Spell landing face up in its backrow zone (R3332000), never one set face down.
      const field = info.type === "Field Spell";
      const landing = entry.events.find(
        (e) => e.type === "summoned" && e.instanceId === card.instanceId && (e.row === "units" || (field && e.formerId === undefined)),
      );
      const anchor = targetFor(landing ?? event, entry.view);
      return { ...entry, entrance: { tier, ...card, anchor } };
    }
    return entry;
  });
}

/**
 * R10183000: gives each entry whose Unit play charges (`chargeOf`) its charge, ahead of the entry's
 * motion and inside its `durationMs`. Runs after `entranceEntries` and `setPieceEntries`, so an
 * entry with an entrance or a set piece (which `chargeOf` also refuses) keeps its own beat; a lone
 * summon, a cast (`entry.cast`), a cast on draw (`castOnDrawAt` over the batch, or `onDraw`) and a
 * backrow landing never charge. The beat is `UNIT_CHARGE_MS` at the viewer's speed (R201), never
 * under reduced motion or with the effects off (no stand-in is drawn there, so it would be an
 * empty wait), and never pinned: the burst budget squeezes it with its entry.
 */
export function chargeEntries(
  entries: readonly AnimationEntry[],
  events: readonly GameEvent[],
  chargeOf: ChargeResolver,
  opts: { reduced: boolean; speed: number },
): AnimationEntry[] {
  if (opts.reduced) return [...entries];
  const ms = scaleForSpeed(UNIT_CHARGE_MS, opts.speed);
  if (ms <= 0) return [...entries];
  return entries.map((entry) => {
    const [played, next] = entry.events;
    if (entry.cast !== undefined) return entry;
    if (entry.events.length !== 2 || played?.type !== "cardPlayed" || next?.type !== "summoned") return entry;
    if (played.onDraw === true) return entry;
    const at = events.indexOf(played);
    if (at >= 0 && castOnDrawAt(events, at)) return entry;
    if (chargeOf(entry) === null) return entry;
    return { ...entry, charge: { ms }, durationMs: entry.durationMs + ms };
  });
}

export function pileTestid(pile: Pile): string {
  if (pile.pile === "library") return animTestid.library(pile.side);
  return pile.pile === "graveyard" ? animTestid.graveyard(pile.side) : animTestid.exile(pile.side);
}

/**
 * Entries the burst budget never squeezes: each stands for many events, holds a cast up to be read, or
 * is a batch of coins or dice whose suspense is the point (R2652001).
 */
function pinned(entry: AnimationEntry): boolean {
  // R2785000 (from R2722001's takeover): a set piece's hold is the action's one capped beat, never squeezed.
  // R3338000: so is a Terminus card's signature run, one entry for many events.
  return (
    entry.cast !== undefined ||
    entry.zone !== undefined ||
    entry.sweep !== undefined ||
    entry.wipe !== undefined ||
    entry.rift !== undefined ||
    entry.type === "rolled" ||
    entry.heroic === true ||
    entry.setPiece !== undefined ||
    entry.signature !== undefined ||
    // R8519000: a cause beat keeps its minimum whatever its effects are squeezed to; R8519002: a merged run its count.
    entry.beat !== undefined ||
    entry.merged !== undefined
  );
}

function frameMap(entries: readonly (readonly [string | null, GameEventType])[]): Map<string, GameEventType> {
  const map = new Map<string, GameEventType>();
  for (const [id, type] of entries) {
    if (id !== null) map.set(id, type);
  }
  return map;
}

function isSummonOfPlay(played: GameEvent, next: GameEvent | undefined): next is Extract<GameEvent, { type: "summoned" }> {
  return played.type === "cardPlayed" && next?.type === "summoned" && next.instanceId === played.instanceId;
}

/** R97: whether two ids may name the same card, the sentinel matching either. */
export function sameCard(a: string, b: string): boolean {
  return a === b || a === HIDDEN_ID || b === HIDDEN_ID;
}

/** Where an event plays: its row's element, else the pile a card the board does not draw lies in (`runs.ts`). */
function frameFor(event: GameEvent, view: PlayerView, plays: PlayTracker): string | null {
  const own = targetFor(event, view);
  if (own !== null) return own;
  const pile = pileOf(event, view, plays.current());
  return pile === null ? null : pileTestid(pile);
}

/**
 * Turns an event stream into entries, collapsing each `cardPlayed` + `summoned` pair; `reducedMotion` zeroes
 * every duration. `plays` remembers the plays still resolving from one batch to the next; a caller without
 * one gets a fresh tracker, which reads casts inside this batch alone. `wipeOf` names the cards with a set
 * piece, whose hook's run of removals plays as one wipe (R2800000); by default none does. R3338000:
 * `signatureOf` names a Terminus card's signature moment, its hook's run of those event types (one entry)
 * or its first cast (`"cast"`); by default none has one. R8519002: `chain`, the batch's causes, merges a long
 * chain's repeats that no other grouping takes; without one every event plans as it always did. R10440001: with
 * `steps`, the boards along the batch, each entry is planned against the newest one before it.
 */
export function planEntries(
  events: readonly GameEvent[],
  view: PlayerView,
  reducedMotion: boolean,
  plays: PlayTracker = createPlayTracker(),
  wipeOf: (defId: string) => boolean = () => false,
  signatureOf: (defId: string) => readonly GameEventType[] | "cast" | null = () => null,
  landedOf?: LandedResolver,
  chain: CausePlan | null = null,
  steps: readonly TrailStep[] = [],
): AnimationEntry[] {
  const out: AnimationEntry[] = [];
  /** R10440001: the board this far into the batch, where an entry's cards are found. */
  let base = view;
  const timed = (ms: number): number => (reducedMotion ? 0 : ms);
  const take = (from: number, length: number): GameEvent[] => {
    const run = events.slice(from, from + length);
    for (const event of run) plays.see(event);
    return run;
  };
  // Issue #8515: only a Unit a later event sends to attack gets a stand-in, so an ordinary
  // landing keeps its present look.
  const attackers =
    landedOf === undefined
      ? null
      : new Set(
          events.flatMap((event) => (event.type === "attackDeclared" ? [event.attackerId] : [])),
        );
  let landed: LandedUnit[] = [];
  let overlay: PlayerView = view;
  const landedSnapshot = (): readonly LandedUnit[] | undefined => (landed.length === 0 ? undefined : [...landed]);
  /** Fold qualifying landings in `run` into the overlay, in order, skipping occupied lanes. */
  const landRun = (run: readonly GameEvent[]): void => {
    if (landedOf === undefined || attackers === null) return;
    for (const item of run) {
      const landing = landingOf(item);
      if (landing === null || !attackers.has(landing.instanceId)) continue;
      if (landed.some((kept) => kept.instanceId === landing.instanceId)) continue;
      const unit = landedOf(landing);
      if (unit === null) continue;
      const place = landedPlace(base, landing);
      const units = place.side === "you" ? overlay.you.units : overlay.opponent.units;
      const at = place.lane - 1;
      if (at < 0 || at >= units.length || units[at] !== null) continue;
      landed = [...landed, { instanceId: landing.instanceId, side: place.side, row: place.row, lane: place.lane, unit }];
      overlay = withLanded(base, landed);
    }
  };
  let i = 0;
  while (i < events.length) {
    const event = events[i];
    if (event === undefined) {
      i += 1;
      continue;
    }

    const step = stepBy(steps, i);
    if (step !== null && step.view !== base) {
      base = step.view;
      // This board holds every landing so far, or has seen it go: one landing after it finds its lane open.
      landed = [];
      overlay = base;
    }

    const dealt = handDealAt(events, i, overlay);
    if (dealt !== null) {
      const { side, chips } = dealt.deal;
      const run = take(i, dealt.length);
      out.push({
        events: run,
        type: chips.length === 0 ? "handCleared" : "drawn",
        durationMs: timed(handDealMs(dealt.deal)),
        frames: frameMap([
          [animTestid.library(side), "drawn"],
          ...(run.some((e) => e.type === "handCleared") ? [[animTestid.hand(side), "handCleared"] as const] : []),
          ...(chips.some((chip) => chip.kind === "mana") ? [[animTestid.mana(side), "manaChanged"] as const] : []),
          ...(chips.some((chip) => chip.kind === "valor") ? [[jlardsTestid.valor(side), dealt.glory.length > 0 ? "gloryReached" : "valorChanged"] as const] : []),
        ]),
        view: overlay,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        deal: dealt.deal,
      });
      i += dealt.length;
      continue;
    }

    const sweep = sweepAt(events, i, overlay);
    if (sweep !== null) {
      const run = take(i, sweep.length);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(SWEEP_MS),
        frames: frameMap(run.map((e) => [targetFor(e, entryView), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        sweep: sweep.sweep,
      });
      i += sweep.length;
      continue;
    }

    // R2800000: a set-piece card's hook removing cards, one run of them, plays as one pinned entry.
    const wiped = wipeAt(events, i, overlay, plays.hook(), wipeOf);
    if (wiped !== null) {
      const run = take(i, wiped.length);
      plays.closeHook();
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(WIPE_MS),
        frames: frameMap(run.map((e) => [frameFor(e, entryView, plays), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        wipe: wiped.wipe,
      });
      i += wiped.length;
      continue;
    }

    // R3338000: a Terminus card's signature, one run of its hook's events, plays as one pinned entry.
    const signed = signatureRunAt(events, i, plays.hook(), signatureOf);
    if (signed !== null) {
      const run = take(i, signed.length);
      plays.closeHook();
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(SIGNATURE_RUN_MS),
        frames: frameMap(run.map((e) => [frameFor(e, entryView, plays), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        signature: signed.signature,
      });
      i += signed.length;
      continue;
    }

    // R2801000: pieces fusing one after another into one Starship play as one fuse run.
    const fusing = fuseRunAt(events, i, overlay);
    if (fusing !== null) {
      const run = take(i, fusing.length);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: "starshipFused",
        durationMs: timed(starshipFuseMs(fusing.fuse.pieces.length)),
        frames: frameMap(run.map((e) => [frameFor(e, entryView, plays), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        fuse: fusing.fuse,
      });
      i += fusing.length;
      continue;
    }

    // R2801000: a Starship's launch, which its set piece claims.
    const launch = launchAt(events, i, overlay);
    if (launch !== null) {
      const run = take(i, 1);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: [event],
        type: event.type,
        durationMs: durationFor(event.type, reducedMotion),
        frames: frameMap([[frameFor(event, entryView, plays), event.type]]),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        launch,
      });
      i += 1;
      continue;
    }

    // R3337003: an Anomaly's lay, its side's cards going and its board's coming, plays as one pinned
    // entry its set piece claims. The board's own swap motion yields to it (no frame for the board).
    const rifted = riftAt(events, i, overlay, plays.current());
    if (rifted !== null) {
      const run = take(i, rifted.length);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(ANOMALY_LAND_MS),
        frames: frameMap(run.slice(1).map((e) => [frameFor(e, entryView, plays), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        rift: rifted.rift,
      });
      i += rifted.length;
      continue;
    }

    // #1443: one volley's same-source damage flies as one entry that starts together, behind
    // FX_FLAVOR_LIVE (off until part 8). Sweeps still win (checked first).
    if (FX_FLAVOR_LIVE) {
      const volley = volleyAt(events, i, overlay);
      if (volley !== null) {
        const run = take(i, volley.length);
        landRun(run);
        const entryView = overlay;
        out.push({
          events: run,
          type: "damage",
          durationMs: durationFor("damage", reducedMotion),
          frames: frameMap(run.map((e) => [targetFor(e, entryView), e.type] as const)),
          view: entryView,
          ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        });
        i += volley.length;
        continue;
      }
    }

    const pileRun = pileRunAt(events, i, overlay, plays.current());
    if (pileRun !== null && pileRun.whole) {
      const run = take(i, pileRun.length);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(ZONE_IMPACT_MS),
        frames: frameMap([[pileTestid(pileRun.pile), event.type]]),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        zone: { ...pileRun.pile, count: pileRun.count, events: pileRun.length },
      });
      i += pileRun.length;
      continue;
    }

    // A cast: its announce, its `cardPlayed` and, for a Unit, the `summoned` that lands it.
    const played = event.type === "cardAnnounced" ? events[i + 1] : event;
    const casting =
      played?.type === "cardPlayed" &&
      played.costPaid === 0 &&
      plays.current() !== undefined &&
      (event.type === "cardPlayed" || (event.type === "cardAnnounced" && sameCard(event.instanceId, played.instanceId)));
    if (casting && played.type === "cardPlayed") {
      const at = event === played ? i : i + 1;
      const next = events[at + 1];
      const landing = isSummonOfPlay(played, next) ? [next] : [];
      const length = at - i + 1 + landing.length;
      const run = events.slice(i, i + length);
      let cast: { by: string; ordinal: number } | null = null;
      let signature: EntrySignature | undefined;
      for (const seen of run) {
        const made = plays.see(seen);
        if (made === null) continue;
        cast = { by: made.by.defId, ordinal: made.ordinal };
        // R3338000: a card whose signature is its casts (The Big Crunch) signs its first.
        if (made.ordinal === 1 && signatureOf(made.by.defId) === "cast") {
          signature = { by: made.by.defId, sourceId: made.by.instanceId, player: made.by.player };
        }
      }
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: "cardPlayed",
        durationMs: timed(CAST_ENTRY_MS),
        // A cast never marks the hand region: the card did not come from a hand, and lifting one for each of
        // ten casts would say it did.
        frames: frameMap([
          [locateInstance(entryView, played.instanceId), played.type],
          ...landing.map((e) => [targetFor(e, entryView), e.type] as const),
        ]),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        cast: cast ?? { by: HIDDEN_ID, ordinal: 1 },
        ...(signature === undefined ? {} : { signature }),
      });
      i += length;
      continue;
    }

    const next = events[i + 1];
    if (isSummonOfPlay(event, next)) {
      const run = take(i, 2);
      landRun(run);
      const entryView = overlay;
      const frames = frameMap([
        [frameFor(event, entryView, plays), event.type],
        [frameFor(next, entryView, plays), next.type],
      ]);
      out.push({
        events: [event, next],
        type: event.type,
        // The pair's duration is the `cardPlayed` duration: one motion, one span of time.
        durationMs: durationFor(event.type, reducedMotion),
        frames,
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
      });
      i += 2;
      continue;
    }
    const repeats = mergeRunAt(events, i, chain);
    if (repeats !== null) {
      const run = take(i, repeats.length);
      landRun(run);
      const entryView = overlay;
      out.push({
        events: run,
        type: event.type,
        durationMs: timed(MERGED_ENTRY_MS),
        frames: frameMap(run.map((e) => [frameFor(e, entryView, plays), e.type] as const)),
        view: entryView,
        ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
        merged: repeats.merged,
      });
      i += repeats.length;
      continue;
    }
    // R10019000: a cue the view names, or an Activate a Heroic ability granted, holds its pop-up's time.
    const heroic = heroicAbilityOf(event, overlay);
    // R2657001: a face-up Field Trap firing again reveals nothing, so it plays as an activation does
    // (the `activated` row's time and its flare, fx/cues.ts), never the reveal's flip and hold.
    const shown = firesAgain(event) ? "activated" : event.type;
    const run = take(i, 1);
    landRun(run);
    const entryView = overlay;
    const frames = frameMap([[frameFor(event, entryView, plays), shown]]);
    out.push({
      events: [event],
      type: shown,
      durationMs: heroic === null ? (event.type === "heroicOption" ? 0 : durationFor(shown, reducedMotion)) : timed(HEROIC_OPTION_MS),
      frames,
      view: entryView,
      ...(landedSnapshot() === undefined ? {} : { landed: landedSnapshot() }),
      ...(heroic === null ? {} : { heroic: true }),
    });
    i += 1;
  }
  return out;
}

/** R10182000: how long `entry` holds the queue: to its contact for a lunge that hands over, else its whole time. */
export function spanMs(entry: Pick<AnimationEntry, "durationMs" | "handover">): number {
  return entry.handover !== undefined ? Math.round(FX_LUNGE_CONTACT_AT * entry.durationMs) : entry.durationMs;
}

/**
 * R10182000: marks each lunge whose way home can play under the next timed entry, and adds its attacker
 * to that entry's frames as `attackDeclared`, so the motion runs on without restarting. A lunge plays
 * whole when nothing timed follows, when the next entry frames the attacker itself (its CSS motion would
 * replace the lunge), is shorter than the way home, or is a set piece (whose hold delays every motion).
 * Zero-length entries (a hook's marker) are passed over, and under reduced motion every entry is one.
 */
export function handOverEntries(entries: readonly AnimationEntry[]): AnimationEntry[] {
  const out = [...entries];
  for (const [i, entry] of entries.entries()) {
    if (entry.type !== "attackDeclared" || entry.durationMs <= 0) continue;
    const attackers = [...entry.frames].filter(([, type]) => type === "attackDeclared").map(([id]) => id);
    const j = entries.findIndex((next, k) => k > i && next.durationMs > 0);
    const next = out[j];
    if (next === undefined || attackers.length === 0 || next.setPiece !== undefined) continue;
    if (next.durationMs < entry.durationMs - spanMs({ durationMs: entry.durationMs, handover: attackers })) continue;
    if (attackers.some((id) => next.frames.has(id))) continue;
    // `out[i]`, not `entry`: a lunge before this one may have added its attacker to these frames.
    out[i] = { ...(out[i] ?? entry), handover: attackers };
    out[j] = { ...next, frames: new Map([...next.frames, ...attackers.map((id) => [id, "attackDeclared"] as const)]) };
  }
  return out;
}

/** The catalog card whose Iron Mandate gives other cards "Activate: Rotate this pile" (R5865992). */
export const IRON_MANDATE_CARD = "vainglorious-069";
export const IRON_MANDATE_OPTION = "ironMandate";
/** R5865992: that Activate's id (the engine's `ROTATE_PILE_ABILITY`). */
export const ROTATE_PILE_ABILITY = "rotatePile";

/** A Heroic ability a pop-up names: the card as the event names it, and the ability's key. */
export type HeroicAbility = {
  instanceId: string;
  /** The card that cast or used it, whose name the pop-up shows. */
  defId: string;
  option: string;
  player: PlayerId;
  /** True only for the cue of a Mighty play (R5865400). */
  mighty: boolean;
};

/** The kept Heroic options of the Unit `instanceId` names: a Heroic card is a Unit, and its Activate is used from the field. */
function grantsOf(view: PlayerView, instanceId: string): readonly string[] | undefined {
  for (const seat of [view.you, view.opponent]) {
    for (const unit of unitsShown(seat)) {
      if (unit?.instanceId === instanceId) return unit.heroic?.options;
    }
  }
  return undefined;
}

/**
 * R10019000: the Heroic ability `event` begins, read against the view it is planned on: a `heroicOption`
 * cue, or an `activated` whose ability is one the card's Heroic options granted (its ids are their keys), or
 * a pile's rotation, Iron Mandate's. Null for anything else, and for a card the view hides (R97).
 */
export function heroicAbilityOf(event: GameEvent, view: PlayerView): HeroicAbility | null {
  if (event.type !== "heroicOption" && event.type !== "activated") return null;
  const { instanceId, defId, player } = event;
  if (defId === HIDDEN_ID || instanceId === HIDDEN_ID) return null;
  if (event.type === "heroicOption") return { instanceId, defId, player, option: event.option, mighty: event.mighty === true };
  if (event.ability === ROTATE_PILE_ABILITY) return { instanceId, defId, player, option: IRON_MANDATE_OPTION, mighty: false };
  return grantsOf(view, instanceId)?.includes(event.ability) === true ? { instanceId, defId, player, option: event.ability, mighty: false } : null;
}

/**
 * R2657001: a `trapFired` for a face-up Field Trap firing again (`again`) reveals nothing: a Field Trap
 * reveals once. Its entry, effect and sound are a plain trigger's, and no showcase holds it up.
 */
export function firesAgain(event: GameEvent): boolean {
  return event.type === "trapFired" && event.again === true;
}

/* The runner */

export type AnimationQueue = {
  /**
   * Plans `events` against `view` and appends them; starts the pump if it is idle. R8519000: `context` is
   * their causes, which add the cause beats; without one they play as they always did. R10440001: and the
   * boards along them, each handed to `onShow` as the entries before it end.
   */
  enqueue(events: readonly GameEvent[], view: PlayerView, context?: BatchContext): void;
  /** Elements currently mid-animation, for `data-animating` (M5-T4). */
  animating(): AnimatingMap;
  inFlight(): AnimationEntry | null;
  pending(): number;
  idle(): boolean;
  /**
   * Finishes every remaining entry at once: nothing is left animating and `onSettled` fires, so
   * the caller swaps straight to the latest view (seat switch, reconnect, or a skip click).
   */
  drain(): void;
  /** Same as `drain`, without firing `onSettled` — for tearing the queue down. */
  reset(): void;
  /**
   * R2785000: a tap, a click or Space ends the set piece in flight at once and starts the next entry,
   * as its timer would have. False, doing nothing, when the entry in flight is no set piece.
   */
  skip(): boolean;
  /** Called on every change to `animating()`; returns its own unsubscribe. */
  subscribe(listener: () => void): () => void;
  /** Lifecycle signals for the effects layer. Synchronous; returns its own unsubscribe. */
  subscribeSignals(listener: (signal: RunnerSignal) => void): () => void;
  /**
   * Replaces the options that read the caller's latest render (`LiveQueueOptions`); the ones not named
   * keep their values. `Game` calls it from a layout effect, so no render builds a callback that reads a ref.
   */
  configure(live: LiveQueueOptions): void;
};

/** The options a queue reads when it uses them, which `configure` can replace after it is built. */
export type LiveQueueOptions = Pick<
  AnimationQueueOptions,
  "onSettled" | "onShow" | "slamOf" | "chargeOf" | "entranceOf" | "setPieceOf" | "landedOf" | "maxBatchMs" | "drawRevealIn"
>;

/**
 * What the effects layer hears from the runner (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, S4). It listens and
 * never answers: no signal listener can hold, extend or reschedule an entry (R200).
 */
export type RunnerSignal =
  | { kind: "start"; entry: AnimationEntry } // an entry went in flight (durationMs > 0 only)
  | { kind: "idle" } // emitted each time the pump fires onSettled
  /**
   * R2789000: an entry that plays with no duration (reduced motion) though its row has one. It holds
   * nothing and waits for nothing; the effects layer draws its still callouts, the one effect that survives it.
   */
  | { kind: "still"; entry: AnimationEntry }
  /**
   * R3407002: an entry whose row has no duration either (a hook's `hookResolving` marker, an emote, the
   * game's end). It draws nothing, but the effects layer remembers its events, so the hook entry a marker
   * opens (R2797000) is open for the events after it, as it is for every entry that plays.
   */
  | { kind: "pass"; entry: AnimationEntry }
  /**
   * drain() ran. `entries` are the ones it cut short, in order: the entry in flight, then every one
   * still waiting. A drained game over never plays its killing blow, so the effects layer replays it.
   */
  | { kind: "drain"; entries: readonly AnimationEntry[] }
  | { kind: "skip"; entry: AnimationEntry } // R2785000: skip() ended this set piece, which was in flight
  | { kind: "show" } // R10440001: `onShow` has the next board; the page draws it after the next entry's start
  | { kind: "reset" }; // reset() ran

export type AnimationQueueOptions = {
  now?: () => number;
  /** Injected timer, so tests are synchronous and never race a real clock. */
  schedule?: (fn: () => void, ms: number) => void;
  reducedMotion?: boolean;
  /** Fired once each time the queue goes from busy to empty. */
  onSettled?: () => void;
  /**
   * R10440001: the board to stand on once an entry is over, before the next one's marks are published, so one
   * paint has both. `drain` and `reset` fire none.
   */
  onShow?: (board: PlayerView) => void;
  burstBudgetMs?: number;
  /** A cast's own segment of the budget (issue #124, `CAST_BUDGET_MS`). */
  castBudgetMs?: number;
  minEntryMs?: number;
  /** R9261000: the most a batch may take whatever the speed, under both budgets above. Absent: they alone hold. */
  maxBatchMs?: number;
  /**
   * Read at every enqueue (R201). An `intensity` of "off" takes no set piece's hold, and `bigMoments`
   * (absent: "full") sets how long one holds (R2785000).
   */
  settings?: () => Pick<FxSettings, "speed" | "motion"> & Partial<Pick<FxSettings, "intensity" | "bigMoments">>;
  /** #185: the tier a landing Unit slams at, read at every enqueue. Absent: nothing slams. */
  slamOf?: SlamResolver;
  /** R10183000: the tier a played Unit charges at, read at every enqueue. Absent: nothing charges. */
  chargeOf?: ChargeResolver;
  /** R2722001: a readable card's type and rarity, for its entrance and a Mythic's takeover. Absent: none. */
  entranceOf?: EntranceResolver;
  /** R2785000: the set piece an entry is, asked before the takeover's claim (`takeoverClaim`). Absent: only the takeover. */
  setPieceOf?: SetPieceClaimer;
  /** R2785000: false on a board that plays no effects (the Duos teammate's, R2095000): no set piece holds it. */
  setPieces?: boolean;
  /** R2800000: the cards with a set piece, whose hook's removals play as one wipe (`planEntries`). Absent: none. */
  wipeOf?: (defId: string) => boolean;
  /** R3338000: a Terminus card's signature moment (`planEntries`). Absent: none has one. */
  signatureOf?: (defId: string) => readonly GameEventType[] | "cast" | null;
  /** Issue #8515: the stand-in Unit a landing draws, read at every enqueue. Absent: no stand-in. */
  landedOf?: LandedResolver;
  /**
   * R10185000: the newest view of a board that shows draws large, read at every enqueue; null (or absent: a
   * board with no reveal) marks nothing.
   */
  drawRevealIn?: () => PlayerView | null;
};

const EMPTY_ANIMATING: AnimatingMap = new Map<string, GameEventType>();

/**
 * How long one action's animations may hold the board back, and the shortest an entry may be squeezed to.
 * An attack that kills a unit and hands the turn on (R82) is five seconds of a stale board, so a burst past
 * the budget plays proportionally faster, with a floor so no event flashes past unseen. A burst inside it
 * keeps the table's exact durations, as every M5-T4 acceptance row needs.
 */
export const BURST_BUDGET_MS = 2_400;
export const MIN_ENTRY_MS = 120;
/** R10182000: the least time an attacker is left unmarked under the entry its lunge handed over to: two frames. */
export const LUNGE_RELEASE_GAP_MS = 32;

/**
 * R201: the viewer's effects speed divides every non-zero duration, never below `MIN_ENTRY_MS`. A
 * speed of 1 returns the table value untouched, so the default schedules exactly BUILD M5-T4's.
 */
export function scaleForSpeed(durationMs: number, speed: number): number {
  const s = normalizeSpeed(speed);
  if (durationMs <= 0 || s === 1) return durationMs;
  return Math.max(MIN_ENTRY_MS, Math.round(durationMs / s));
}

/** R97's sentinel: what a redacted event names in place of a card (the engine's `HIDDEN_ID`). */
export const HIDDEN_ID = "hidden";

/**
 * The fields R97 rewrites with a card's identity (the engine's `view_for.rs`), besides the ids that become
 * the sentinel, each only when the event's own `instanceId` is the one hidden: `costChanged` blanks its
 * `cost` (R177), `cardAnnounced` reads a face-down card as a Trap (R448). `fatigue` (R315) is public. A
 * type or field missing here makes its two copies stop matching, so `newEventsSince` animates the whole
 * window again.
 */
const REWRITTEN_WITH_IDENTITY: Partial<Record<GameEventType, readonly string[]>> = {
  cardResolved: ["radiant"],
  // R1046: a Cloaked card set face-down hides its `x` and `embiggened` too, shown again once it is revealed;
  // R7600000: a Smoothie's Fruits (`runs`) go with its identity.
  cardPlayed: ["formerId", "x", "embiggened", "runs"],
  // R2783001: the keyword a Unit came back by is the card's.
  summoned: ["formerId", "via"],
  // R4395001, R4423000, R2783001: what it stood as, what it died as and the keyword it died by, with its face.
  destroyed: ["radiant", "animated", "diedAs", "via"],
  // R5355000: a burned card's face.
  burned: ["radiant"],
  controlChanged: ["formerId"],
  buffed: ["attack", "health"],
  costChanged: ["cost"],
  counterChanged: ["value"],
  degraded: ["change"],
  upgraded: ["change"],
  numberChanged: ["value"],
  cardAnnounced: ["cardType"],
  radiantSet: ["zone"],
  deradianted: ["zone"],
  libraryOverflow: ["radiant"],
  marketBought: ["radiant"],
};

/** R2783001: the fields that go with a hidden `sourceId` instead: a hit's keyword is its source's. */
const REWRITTEN_WITH_SOURCE: Partial<Record<GameEventType, readonly string[]>> = {
  damage: ["via"],
  damageAbsorbed: ["via"],
};

const NOTHING_REWRITTEN: readonly string[] = [];

/**
 * Whether two copies of an event, from two views, are the same occurrence. R97 judges a card by where it
 * sits NOW, so an event still in the window can change between views: the sentinel matches any id, and
 * where either copy hides the `instanceId`, `REWRITTEN_WITH_IDENTITY` is not compared, nor
 * `REWRITTEN_WITH_SOURCE` where either hides the `sourceId`.
 */
export function sameOccurrence(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a === "string" && typeof b === "string") return a === HIDDEN_ID || b === HIDDEN_ID;
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((item, i) => sameOccurrence(item, b[i]));
  }
  if (!isRecord(a) || !isRecord(b)) return false;
  const type = a["type"] as GameEventType;
  const skipped = (id: string, fields: Partial<Record<GameEventType, readonly string[]>>): readonly string[] =>
    a[id] === HIDDEN_ID || b[id] === HIDDEN_ID ? (fields[type] ?? NOTHING_REWRITTEN) : NOTHING_REWRITTEN;
  const rewritten = [...skipped("instanceId", REWRITTEN_WITH_IDENTITY), ...skipped("sourceId", REWRITTEN_WITH_SOURCE)];
  // A field one copy lacks matches only another that lacks it: nothing else is the same as undefined.
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    if (!rewritten.includes(key) && !sameOccurrence(a[key], b[key])) return false;
  }
  return true;
}

/**
 * The events in `next` that the runner has not been given yet. SPEC §10.8 gives a view "the last N events"
 * (`VIEW_EVENT_LIMIT` in `crates/engine/src/view_for.rs`), a sliding WINDOW over the match, so passing it
 * whole would re-animate what already played. The window moves by whole actions, so the shared events are
 * the longest suffix of `prev` that is a prefix of `next`, compared with `sameOccurrence` because R97
 * re-redacts the window for every view. Windows with nothing in common make all of `next` new. It returns
 * the very objects `next` holds, so the sound director, which diffs views with this same function, can
 * match the runner's entries by identity.
 */
export function newEventsSince(prev: readonly GameEvent[], next: readonly GameEvent[]): GameEvent[] {
  // Stryker disable next-line MethodExpression: a longer overlap reads past the start of `prev` or the end of `next`, where an undefined meets an event, which it never matches, so the search finds what it finds from the shorter one
  const most = Math.min(prev.length, next.length);
  // Stryker disable next-line EqualityOperator: an overlap of 0 compares nothing and hands over next.slice(0), all of `next`, as the line after the loop does
  for (let overlap = most; overlap > 0; overlap -= 1) {
    const from = prev.length - overlap;
    let matches = true;
    for (let i = 0; i < overlap && matches; i += 1) matches = sameOccurrence(prev[from + i], next[i]);
    if (matches) return next.slice(overlap);
  }
  return [...next];
}

export function createAnimationQueue(options: AnimationQueueOptions = {}): AnimationQueue {
  const schedule =
    options.schedule ??
    ((fn: () => void, ms: number): void => {
      setTimeout(fn, ms);
    });
  const reducedMotion = options.reducedMotion ?? prefersReducedMotion();
  const readSettings = options.settings ?? getFxSettings;
  let live: LiveQueueOptions = {
    onSettled: options.onSettled,
    onShow: options.onShow,
    slamOf: options.slamOf,
    chargeOf: options.chargeOf,
    entranceOf: options.entranceOf,
    setPieceOf: options.setPieceOf,
    landedOf: options.landedOf,
    maxBatchMs: options.maxBatchMs,
    drawRevealIn: options.drawRevealIn,
  };
  const burstBudgetMs = options.burstBudgetMs ?? BURST_BUDGET_MS;
  const castBudgetMs = options.castBudgetMs ?? CAST_BUDGET_MS;
  const minEntryMs = options.minEntryMs ?? MIN_ENTRY_MS;
  // `options.now` is deliberately unread: `schedule` owns every deadline, so the runner keeps no
  // timestamps and stays free of a clock it would have to mock.

  const queue: AnimationEntry[] = [];
  let current: AnimationEntry | null = null;
  /** R10182000: the attackers still going home from a lunge that handed over, and the time that takes. */
  let homing: { ids: readonly string[]; ms: number } | null = null;
  /** R10182000: `current`'s marks less the attackers who are home; null while it shows all of them. */
  let released: AnimatingMap | null = null;
  /** The plays still resolving, across batches (issue #124): a cast can come in the batch after a prompt. */
  const plays = createPlayTracker();
  /** R2722001: the cards whose entrance this queue has made, so each makes it once. */
  const entered = new Set<string>();
  /** Bumped by `drain`/`reset` so a timer already in flight cannot resurrect a cleared queue. */
  let epoch = 0;
  let owed = false;
  const listeners = new Set<() => void>();
  const signalListeners = new Set<(signal: RunnerSignal) => void>();

  function notify(): void {
    for (const listener of [...listeners]) listener();
  }

  function signal(value: RunnerSignal): void {
    for (const listener of [...signalListeners]) listener(value);
  }

  /** Fires `onSettled` if a batch is owed one; reports whether it did. */
  function settle(): boolean {
    if (!owed) return false;
    owed = false;
    live.onSettled?.();
    return true;
  }

  function show(entry: AnimationEntry): void {
    if (entry.show === undefined || live.onShow === undefined) return;
    live.onShow(entry.show);
    signal({ kind: "show" });
  }

  /** Squeezes `queue[from..to)` to fit `budgetMs`; a pinned entry keeps its time, out of the budget first. */
  function squeeze(from: number, to: number, budgetMs: number): void {
    const segment = queue.slice(from, to);
    let fixed = 0;
    let total = 0;
    for (const entry of segment) {
      if (pinned(entry)) fixed += entry.durationMs;
      // R10182000: a lunge that hands over takes only the time to its contact.
      else total += spanMs(entry);
    }
    const room = Math.max(0, budgetMs - fixed);
    if (total <= room) return;
    const factor = room / total;
    const squeezed = segment.map((entry) =>
      entry.durationMs <= 0 || pinned(entry)
        ? entry
        : {
            ...entry,
            durationMs: Math.max(minEntryMs, Math.round(entry.durationMs * factor)),
            // R10183000: the charge squeezes with its entry, or the lead would swallow the whole motion.
            ...(entry.charge === undefined ? {} : { charge: { ms: Math.max(0, Math.round(entry.charge.ms * factor)) } }),
          },
    );
    queue.splice(from, segment.length, ...squeezed);
  }

  /**
   * Squeeze what is still waiting so the backlog fits the burst budget. Issue #124: each cast starts a
   * segment of its own with `castBudgetMs`; what comes before the first cast keeps `budgetMs`. R10019000:
   * so does each Heroic pop-up, whose time comes on top of its segment's budget, so the effects between two
   * pop-ups are not squeezed to the floor. R8519000: and so does each cause beat.
   */
  function fitBudget(budgetMs: number, castBudgetMs: number): void {
    let start = 0;
    // A cast in flight has spent part of its segment already; a cast at the head starts its own in the loop.
    let budget = current?.cast === undefined ? budgetMs : Math.max(0, castBudgetMs - current.durationMs);
    // R8519000: a cause beat's effects have a share of their own beside it.
    if (current?.beat !== undefined) budget = Math.min(budgetMs, current.beat.effectsMs);
    for (const [k, entry] of queue.entries()) {
      if (entry.cast === undefined && entry.heroic !== true && entry.beat === undefined) continue;
      squeeze(start, k, budget);
      start = k;
      if (entry.beat !== undefined) budget = Math.min(budgetMs, entry.beat.effectsMs) + entry.durationMs;
      else budget = entry.cast !== undefined ? castBudgetMs : budgetMs + entry.durationMs;
    }
    squeeze(start, queue.length, budget);
  }

  function pump(): void {
    // Zero-duration entries (under reduced motion every event's, and `gameOver` always) are run
    // straight through in this loop: no timer is scheduled, so a full game's event queue drains
    // synchronously inside `enqueue` (BUILD M5-T4 acceptance). R8519003: under reduced motion a cause beat
    // is the one entry with a length, so a batch the view gives causes for holds for its beats alone.
    for (;;) {
      if (current !== null) return;
      const next = queue.shift();
      if (next === undefined) {
        notify();
        if (settle()) signal({ kind: "idle" });
        return;
      }
      if (next.durationMs <= 0) {
        signal({ kind: (animationRow(next.type)?.durationMs ?? 0) > 0 ? "still" : "pass", entry: next });
        show(next);
        continue;
      }
      current = next;
      released = null;
      const home = homing;
      homing = null;
      notify();
      // Captured before the signal, so a listener that drains or resets inside `start` leaves this
      // entry's timer a no-op instead of ending whatever runs next.
      const mine = epoch;
      signal({ kind: "start", entry: next });
      const span = spanMs(next);
      const end = (ms: number): void =>
        schedule(() => {
          if (mine !== epoch) return;
          current = null;
          if (next.handover !== undefined) homing = { ids: next.handover, ms: next.durationMs - span };
          show(next);
          pump();
        }, ms);
      const release = home === null ? 0 : Math.min(home.ms, span - LUNGE_RELEASE_GAP_MS);
      if (home === null || release <= 0) {
        end(span);
        return;
      }
      // R10182000: the attacker's mark goes once it is home, so its next lunge, in this batch or a later one,
      // starts its motion again.
      schedule(() => {
        if (mine !== epoch) return;
        released = new Map([...next.frames].filter(([id]) => !home.ids.includes(id)));
        notify();
        end(span - release);
      }, release);
      return;
    }
  }

  return {
    enqueue(events, view, context) {
      // Read live, so a change in the settings panel applies from the next action on (R201).
      const settings = readSettings();
      const reduced = reducedMotion || settings.motion === "reduce" || readPanelSettings().reduceMotion;
      const quiet = reduced || settings.intensity === "off";
      const landedOf = live.landedOf ?? options.landedOf;
      const chain = causePlan(events, context?.causes);
      const read = planEntries(events, view, reduced, plays, options.wipeOf, options.signatureOf, landedOf, chain, context?.steps);
      // R8519000: a fight played against a clock (R9261000) marks its causes and waits for none.
      const beats = live.maxBatchMs === undefined;
      const planned = chain === null ? read : causeEntries(read, events, chain, { speed: settings.speed, beats, latest: context?.latest });
      const claimOf: SetPieceClaimer = (entry) => live.setPieceOf?.(entry) ?? takeoverClaim(entry);
      // R10186000: copies land together, but a Legendary's, a Mythic's and a set piece's keep their own beat; a
      // fight played against a clock (R9261000, Battlegrounds') keeps its landings as they were.
      const alone = (entry: AnimationEntry): boolean =>
        claimOf(entry) !== null || entry.events.some((event) => event.type === "summoned" && entranceTierOf(live.entranceOf?.(event.defId) ?? null) !== null);
      const waved = beats ? waveEntries(planned, alone) : planned;
      const slammed = live.slamOf === undefined ? waved : slamEntries(waved, live.slamOf, reduced);
      const scaled = slammed.map((entry) => ({
        ...entry,
        // R8519000: a cast that is a beat holds the beat's time, which has the speed in it, and holds it under reduced motion too (R8519003).
        durationMs: entry.beat === undefined ? scaleForSpeed(entry.durationMs, settings.speed) : entry.beat.ms + scaleForSpeed(entry.slam?.anticipationMs ?? 0, settings.speed),
      }));
      // #3347: with the effects off there are no leaves to wait for, so the riffle takes no time (its sound stays).
      const riffled = riffleEntries(scaled, { reduced: quiet, speed: settings.speed });
      const entranced = live.entranceOf === undefined ? riffled : entranceEntries(riffled, live.entranceOf, { seen: entered });
      // R2785000: the action's set piece, if any entry is one; none on a silent board, reduced or with the effects off.
      const pieced =
        options.setPieces === false
          ? entranced
          : setPieceEntries(entranced, claimOf, {
              reduced: quiet,
              // R9952000: a view with a time of its own holds a short beat, or it would be cut off in the middle of it.
              // Stryker disable next-line StringLiteral: setPieceHoldMs reads only "off" and "short", so a Big moments of "" holds as "full" does
              bigMoments: live.maxBatchMs !== undefined && settings.bigMoments !== "off" ? "short" : (settings.bigMoments ?? "full"),
              speed: settings.speed,
            });
      // R10183000: the played Unit's charge, after the entrance and the set piece have run.
      const charged =
        live.chargeOf === undefined ? pieced : chargeEntries(pieced, events, live.chargeOf, { reduced: quiet, speed: settings.speed });
      // R10185000: the draws this seat is shown large, judged against the newest view: none where card motion is
      // not full (reduced motion, effects off, Low graphics).
      const newest = revealsDraws(reduced, settings.intensity) ? (live.drawRevealIn?.() ?? null) : null;
      const handed = handOverEntries(charged);
      const revealed = newest === null ? handed : drawRevealEntries(handed, events, view, newest);
      const waiting = queue.length;
      queue.push(...(chain === null ? revealed : withBeats(revealed)));
      owed = true;
      const speed = normalizeSpeed(settings.speed);
      const most = live.maxBatchMs ?? Infinity;
      fitBudget(Math.min(most, burstBudgetMs / speed), Math.min(most, castBudgetMs / speed));
      if (chain !== null) queue.push(...timeBeats(queue.splice(waiting)));
      if (context?.end !== undefined || context?.steps !== undefined) queue.push(...showSteps(queue.splice(waiting), events, context.steps ?? [], context.end));
      pump();
    },
    animating() {
      return current === null ? EMPTY_ANIMATING : (released ?? current.frames);
    },
    inFlight() {
      return current;
    },
    pending() {
      return queue.length;
    },
    idle() {
      return current === null && queue.length === 0;
    },
    drain() {
      epoch += 1;
      const cut = current === null ? [...queue] : [current, ...queue];
      queue.length = 0;
      current = null;
      homing = null;
      notify();
      settle();
      signal({ kind: "drain", entries: cut });
    },
    skip() {
      const entry = current;
      if (entry === null || entry.setPiece === undefined) return false;
      epoch += 1; // the skipped entry's timer finds a newer epoch and does nothing
      current = null;
      signal({ kind: "skip", entry });
      show(entry);
      pump();
      return true;
    },
    reset() {
      epoch += 1;
      queue.length = 0;
      current = null;
      homing = null;
      owed = false;
      plays.clear();
      entered.clear();
      notify();
      signal({ kind: "reset" });
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    subscribeSignals(listener) {
      signalListeners.add(listener);
      return () => {
        signalListeners.delete(listener);
      };
    },
    configure(next) {
      live = { ...live, ...next };
    },
  };
}

/* FINDINGS against SPEC §10.3 / §10.8: payloads that cannot name their own element
 * 1. §10.8 sends the events with the state *after* them, while BUILD M5-T4 updates the view after each
 *    animation completes, so rows prefer elements that exist in either view and fall back to a region.
 * 2. `attackDeclared` must "translate >= 20 px toward target", but nothing says which way: the keyframes
 *    translate along `--lunge-dir` (`animations.css`), which the attacker's component sets to `1` for the
 *    opponent's.
 * 3. `rotated` and `swapped` name no element, so they animate the whole `board`.
 */
