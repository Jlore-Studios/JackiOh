// Drag to play, as data (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S9, B34, B35).
//
// A drag is two clicks with the pointer held down between them: the press is the click that
// picks the source up, the release is the click that puts it down. So this module adds no rule
// and asks no question about a card. It builds the interaction the source click would build
// (without settling it), asks `highlightFor` where that interaction may land, and on the drop
// hands the landing spot to the same `onClickTarget` a click would reach (CLAUDE.md rule 7).
//
// R384, R510: an activation is dragged the same way. An activation with no target to aim at has
// nothing to drag to: its press stays a click, except on a backrow card of yours, which is dragged
// onto the board as a spell with no target is (R658).
//
// R658: a play or an activation that a drop (or a click) has narrowed but not finished is lifted
// again from what it has picked so far, with everything picked kept.
//
// R5705000: a hand card is lifted for its Trade too. While `legal` lists its `trade`, or its view carries a
// `tradeReason`, the viewer's own Deck pile is a drop spot: a drop there sends that `trade`, or reports
// the reason and sends nothing, as the Trade control does (R1838000, R3768000). It lights only for a
// listed `trade`. A card with a Trade and no play is lifted for the Trade alone.
//
// R7760023: a hand card's Disenchant drops on the viewer's own Graveyard, sending the listed `disenchant` or
// reporting the reason (R7760020); it lights only for a listed one.
//
// R8750000: a pile lit for a drop is named in `Highlight.dropPiles`, so the board draws its wider drop area
// and mark. A targeted card with a listed `disenchant` or `trade` has no free drop: a near miss sends nothing.
//
// Pure: no DOM, no React, no state of its own.

import type { ActionBody, CardView, PlayerView } from "@jackioh/shared";
import { RANDOM_ATTACK_TARGET } from "@jackioh/engine/config";

import {
  IDLE,
  activationControlTestids,
  activationsFor,
  activationsOnField,
  highlightFor,
  isBuilding,
  onClickTarget,
  outstandingNeed,
  pickInPlay,
  playSourceTestid,
  type ActivationBody,
  type ClickResult,
  type Interaction,
} from "../actions.ts";
import { animTestid } from "../animations.ts";
import { testid, type ClickTarget, type Highlight } from "../contract.ts";

/** Pointer travel, in CSS px, before a press becomes a drag. Below it the press is a click. */
export const DRAG_THRESHOLD_PX = 8;

/** #7502: a ghost's position as the standalone `translate`, from its layer's origin (the ghost sits at 0, 0). */
export function ghostTranslate(at: { x: number; y: number }): string {
  return `${at.x}px ${at.y}px`;
}

export type DragKind = "play" | "attack" | "activate";
export type DragSource = Extract<ClickTarget, { on: "hand" } | { on: "unit" } | { on: "backrow" } | { on: "activate" }>;

type Playing = Extract<Interaction, { stage: "playing" }>;
type Attacking = Extract<Interaction, { stage: "attacking" }>;
type Activating = Extract<Interaction, { stage: "activating" }>;
type TradeBody = Extract<ActionBody, { type: "trade" }>;
type DisenchantBody = Extract<ActionBody, { type: "disenchant" }>;

/** R5705000: the viewer's own Deck pile, where a hand card's Trade is dropped. Never the opponent's. */
export const TRADE_DROP_TESTID = animTestid.library("you");

/** R5705000: a lifted hand card's Trade: the `trade` `legal` lists for it, else the engine's reason it has none. */
export type TradeDrop = { action: TradeBody } | { reason: string };

/** R7760023: the viewer's own Graveyard pile, where a hand card's Disenchant is dropped. Never the opponent's. */
export const DISENCHANT_DROP_TESTID = animTestid.graveyard("you");

/** R7760023: a lifted hand card's listed Disenchant, else the engine's reason it has none. */
export type DisenchantDrop = { action: DisenchantBody } | { reason: string };

export type DragPlan = {
  kind: DragKind;
  source: DragSource;
  /** `hand-card-<id>`, `card-<id>`, or the Activate control's (`activate-<id>`, `power`). */
  sourceTestid: string;
  /** What the drag holds while in flight: every candidate for the source, NOT settled. */
  lifted: Playing | Attacking | Activating;
  /** The testids a drop may land on. */
  dropTestids: ReadonlySet<string>;
  /** A drop anywhere on the board commits. */
  freeDrop: boolean;
  /** kind "attack" or "activate", or a play where no remaining candidate has a zone and some has targets. Otherwise a card ghost. */
  arrow: boolean;
  /**
   * R658: what a release on nothing (or a canceled drag) leaves, when it is not IDLE: a build lifted
   * again from its picks goes back to that build, so a missed drop never throws the picks away.
   */
  missed?: Interaction;
  /** R5705000: the lifted hand card's Trade, when it has one; `dropTestids` then holds `TRADE_DROP_TESTID`. */
  trade?: TradeDrop;
  /** R7760023: the lifted hand card's Disenchant, if any. */
  disenchant?: DisenchantDrop;
};

export type DropSpot =
  | { at: "target"; target: ClickTarget; testid: string }
  /** R5705000: the viewer's own Deck pile, offered only to a plan with a `trade`. */
  | { at: "deck" }
  /** R7760023: the viewer's own Graveyard pile, offered only to a plan with a `disenchant`. */
  | { at: "graveyard" }
  | { at: "board" }
  | { at: "outside" };

function dropSetFor(view: PlayerView, legal: readonly ActionBody[], lifted: Interaction): ReadonlySet<string> {
  return highlightFor(view, legal, lifted).glow ?? new Set<string>();
}

/** The viewer's own hand card, as the view shows it. */
function heldCard(view: PlayerView, instanceId: string): CardView | undefined {
  const hand = view.you.hand;
  return Array.isArray(hand) ? hand.find((card) => card.instanceId === instanceId) : undefined;
}

/** R5705000: what `legal` and the view say of this hand card's Trade, read and never decided (CLAUDE.md rule 7). */
function tradeDropFor(view: PlayerView, legal: readonly ActionBody[], instanceId: string): TradeDrop | undefined {
  const action = legal.find((body): body is TradeBody => body.type === "trade" && body.instanceId === instanceId);
  if (action !== undefined) return { action };
  const reason = heldCard(view, instanceId)?.tradeReason;
  return reason === undefined ? undefined : { reason };
}

/** R7760023: this hand card's Disenchant as `legal` and the view say (rule 7). */
function disenchantDropFor(view: PlayerView, legal: readonly ActionBody[], instanceId: string): DisenchantDrop | undefined {
  const action = legal.find((body): body is DisenchantBody => body.type === "disenchant" && body.instanceId === instanceId);
  if (action !== undefined) return { action };
  const reason = heldCard(view, instanceId)?.disenchantReason;
  return reason === undefined ? undefined : { reason };
}

function planPlay(
  view: PlayerView,
  legal: readonly ActionBody[],
  interaction: Interaction,
  source: Extract<ClickTarget, { on: "hand" }>,
): DragPlan | null {
  const candidates = legal.filter(
    (body): body is Extract<ActionBody, { type: "play" }> => body.type === "play" && body.instanceId === source.instanceId,
  );
  const trade = tradeDropFor(view, legal, source.instanceId);
  const disenchant = disenchantDropFor(view, legal, source.instanceId);
  // R9663030: a returned Unit that can't be played is lifted to attack, as a Unit on the field is.
  if (candidates.length === 0 && !isBuilding(interaction)) {
    const attack = attackPlan(view, legal, source, testid.handCard(source.instanceId));
    if (attack !== null) return { ...attack, ...(trade === undefined ? {} : { trade }), ...(disenchant === undefined ? {} : { disenchant }) };
  }
  if (candidates.length === 0 && trade === undefined && disenchant === undefined) return null;
  // R5705000, R7760023: the card's Trade and Disenchant ride along on its plan, each only when it has one.
  const extras = { ...(trade === undefined ? {} : { trade }), ...(disenchant === undefined ? {} : { disenchant }) };

  const sourceTestid = testid.handCard(source.instanceId);
  // A hand card the play (or activation) in flight names as a declared target (R81) is picked by
  // clicking it, so its press stays a click rather than lifting it as a play of its own.
  if (isBuilding(interaction) && dropSetFor(view, legal, interaction).has(sourceTestid)) return null;

  const lifted: Playing = { stage: "playing", instanceId: source.instanceId, candidates, picked: {} };
  // The lit zones are every candidate's: a drop on a set play's backrow zone still sets the card.
  const dropTestids = new Set(dropSetFor(view, legal, lifted));
  // R5705000: a card with a Trade may also be dropped on the Deck; R7760023: one with a Disenchant on the
  // Graveyard; with no play, nowhere else.
  if (trade !== undefined) dropTestids.add(TRADE_DROP_TESTID);
  if (disenchant !== undefined) dropTestids.add(DISENCHANT_DROP_TESTID);
  if (candidates.length === 0) return { kind: "play", source, sourceTestid, lifted, dropTestids, freeDrop: false, arrow: false, ...extras };

  // Nothing is picked yet, so every candidate is a remaining one. ME-ALTPLAY, R5107000: a free drop casts
  // face-up (`resolveDrop`), so the face-up plays alone decide whether a drop on the board is free and
  // whether the drag draws an arrow; the set plays only light their zones. With no face-up play listed,
  // nothing casts face-up and every candidate decides, as before.
  const faceUp = candidates.filter((candidate) => candidate.faceDown === undefined);
  const deciding: Playing = faceUp.length === 0 ? lifted : { ...lifted, candidates: faceUp };
  const oneWay = dropSetFor(view, legal, deciding).size === 0 || outstandingNeed(deciding) === null;

  let anyZone = false;
  let anyTargets = false;
  for (const candidate of faceUp) {
    if (candidate.zone !== undefined) anyZone = true;
    if (candidate.targets !== undefined && candidate.targets.length > 0) anyTargets = true;
  }

  const arrow = !anyZone && anyTargets;
  // R8750000: an arrow drag that could Disenchant or Trade is aimed at a pile, so a release that misses both
  // the pile and a target must not cast the card at the one target left.
  const aimsAtPile = arrow && [trade, disenchant].some((drop) => drop !== undefined && "action" in drop);

  return {
    kind: "play",
    source,
    sourceTestid,
    lifted,
    dropTestids,
    freeDrop: oneWay && !aimsAtPile,
    arrow,
    ...extras,
  };
}

function planAttack(
  view: PlayerView,
  legal: readonly ActionBody[],
  interaction: Interaction,
  source: Extract<ClickTarget, { on: "unit" }>,
): DragPlan | null {
  if (source.side !== "you") return null;
  // While a play or an activation is in flight a press on your own unit is a tribute or target click.
  if (isBuilding(interaction)) return null;
  // R384: a unit with nothing to attack with lifts its Activate ability instead, when it has one.
  if (!legal.some((body) => body.type === "attack" && body.attackerId === source.instanceId)) return planCardActivation(view, legal, source);
  return attackPlan(view, legal, source, testid.card(source.instanceId));
}

/** The attack drag of `source`, a Unit on the field or one in the hand (R9663030), or null with none to aim. */
function attackPlan(
  view: PlayerView,
  legal: readonly ActionBody[],
  source: Extract<ClickTarget, { on: "unit" } | { on: "hand" }>,
  sourceTestid: string,
): DragPlan | null {
  const candidates = legal.filter(
    (body): body is Extract<ActionBody, { type: "attack" }> =>
      // Stryker disable next-line ConditionalExpression: TypeScript's narrowing; only an attack names an attackerId, so any other body fails the second test all the same
      body.type === "attack" && body.attackerId === source.instanceId,
  );
  if (candidates.length === 0) return null;
  // R1200: while a Mayor acts the attack names no target, so there is nothing to drag it to.
  // Stryker disable next-line OptionalChaining: past `candidates.length === 1` the first candidate is there
  if (candidates.length === 1 && candidates[0]?.targetId === RANDOM_ATTACK_TARGET) return null;

  const lifted: Attacking = { stage: "attacking", attackerId: source.instanceId, candidates };
  return {
    kind: "attack",
    source,
    sourceTestid,
    lifted,
    dropTestids: dropSetFor(view, legal, lifted),
    freeDrop: false,
    arrow: true,
  };
}

/** R384: some candidate aims at something, so there is a target to drag the activation to. */
function aims(candidates: readonly ActivationBody[]): boolean {
  return candidates.some((body) => (body.targets?.length ?? 0) > 0);
}

/**
 * R384: an activation lifted from its control: every listed activation the control stands for
 * (`activationsFor`), unsettled, with the arrow. R658: with `unaimed` (a backrow card of yours), an
 * activation that aims at nothing is lifted as a card ghost and dropped anywhere on the board, as a
 * spell with no target is.
 */
function planActivation(
  view: PlayerView,
  legal: readonly ActionBody[],
  source: Extract<ClickTarget, { on: "activate" }> | Extract<ClickTarget, { on: "unit" } | { on: "backrow" }>,
  instanceId: string,
  ability: string | undefined,
  sourceTestid: string,
  unaimed = false,
): DragPlan | null {
  const candidates = activationsFor(legal, instanceId, ability);
  if (candidates.length === 0) return null;
  const aimed = aims(candidates);
  if (!aimed && !unaimed) return null;
  const lifted: Activating = {
    stage: "activating",
    instanceId,
    ...(ability === undefined ? {} : { ability }),
    candidates,
    picked: {},
  };
  const dropTestids = dropSetFor(view, legal, lifted);
  return {
    kind: "activate",
    source,
    sourceTestid,
    lifted,
    dropTestids,
    freeDrop: !aimed && (dropTestids.size === 0 || outstandingNeed(lifted) === null),
    arrow: aimed,
  };
}

/**
 * R384: a card you control pressed with nothing to attack with: the activation its one Activate
 * control would build. A card listing several abilities is dragged from the control of the one meant.
 */
function planCardActivation(
  view: PlayerView,
  legal: readonly ActionBody[],
  source: Extract<ClickTarget, { on: "unit" } | { on: "backrow" }>,
): DragPlan | null {
  const listed = activationsOnField(view, source.instanceId);
  if (listed !== null && listed.length > 1) return null;
  const unaimed = source.on === "backrow";
  return planActivation(view, legal, source, source.instanceId, undefined, testid.card(source.instanceId), unaimed);
}

/**
 * R658: a build in flight lifted again from one of its picks. `pressed` must be a pick the board shows
 * as selected, not the hand card of the play, whose press lifts it afresh. Null when nothing is picked
 * yet or nothing is left to aim at on the board (a picker's choice is next).
 */
function planContinue(
  view: PlayerView,
  legal: readonly ActionBody[],
  interaction: Interaction,
  pressed: string,
): DragPlan | null {
  if (!isBuilding(interaction)) return null;
  if (Object.keys(interaction.picked).length === 0) return null;
  // Stryker disable next-line ConditionalExpression: an activation's card stands on the field, so its hand (or pile) testid is never among the selected the next lines ask for, and a press on it is refused there all the same
  if (interaction.stage === "playing" && pressed === playSourceTestid(view, interaction.instanceId)) return null;
  const highlight = highlightFor(view, legal, interaction);
  if (!highlight.selected.has(pressed)) return null;
  // What is already picked still glows (every remaining candidate fixes it), but is not a place to go.
  // Stryker disable next-line ArrayDeclaration: highlightFor gives every build a glow, so the fallback is never read
  const dropTestids = new Set([...(highlight.glow ?? [])].filter((id) => !highlight.selected.has(id)));
  if (dropTestids.size === 0 || outstandingNeed(interaction) === null) return null;
  const source: DragSource =
    interaction.stage === "playing"
      ? { on: "hand", instanceId: interaction.instanceId }
      : {
          on: "activate",
          instanceId: interaction.instanceId,
          ...(interaction.ability === undefined ? {} : { ability: interaction.ability }),
        };
  return {
    kind: interaction.stage === "playing" ? "play" : "activate",
    source,
    sourceTestid: pressed,
    lifted: interaction,
    dropTestids,
    freeDrop: false,
    arrow: true,
    missed: interaction,
  };
}

/**
 * R658: with `pressed` (the testid pressed) one of the picks of a build in flight, the build itself,
 * lifted again with its picks kept; this comes before the source's own plan.
 */
export function planDrag(
  view: PlayerView,
  legal: readonly ActionBody[],
  interaction: Interaction,
  source: ClickTarget,
  pressed?: string,
): DragPlan | null {
  // Stryker disable next-line ConditionalExpression: planContinue answers null for a press that names nothing, since no testid it holds or reads is undefined
  if (pressed !== undefined) {
    const continued = planContinue(view, legal, interaction, pressed);
    if (continued !== null) return continued;
  }
  if (source.on === "hand") return planPlay(view, legal, interaction, source);
  if (source.on === "unit") return planAttack(view, legal, interaction, source);
  if (source.on === "backrow") {
    if (source.side !== "you" || isBuilding(interaction)) return null;
    return planCardActivation(view, legal, source);
  }
  if (source.on === "activate") {
    // The arrow starts from the control pressed: the card's own, or a Heroic Power's on the panel.
    const first = activationsFor(legal, source.instanceId, source.ability)[0];
    const control = first === undefined ? undefined : activationControlTestids(view, first)[0];
    const sourceTestid = control ?? testid.activate(source.instanceId, source.ability);
    return planActivation(view, legal, source, source.instanceId, source.ability, sourceTestid);
  }
  return null;
}

export function resolveDrop(
  view: PlayerView,
  legal: readonly ActionBody[],
  plan: DragPlan,
  spot: DropSpot,
): ClickResult {
  // R5705000: the Trade the Deck takes, or the engine's reason, as the Trade control (R1838000, R3768000).
  if (spot.at === "deck" && plan.trade !== undefined)
    return "action" in plan.trade ? { interaction: IDLE, action: plan.trade.action } : { interaction: IDLE, notice: plan.trade.reason };
  // R7760023: the Disenchant the Graveyard takes, or the engine's reason, as the Trade above.
  if (spot.at === "graveyard" && plan.disenchant !== undefined)
    return "action" in plan.disenchant
      ? { interaction: IDLE, action: plan.disenchant.action }
      : { interaction: IDLE, notice: plan.disenchant.reason };
  // Stryker disable next-line ConditionalExpression: TypeScript's narrowing; a board or outside spot carries no testid, so the drop set never has it
  if (spot.at === "target" && plan.dropTestids.has(spot.testid)) {
    const result = onClickTarget(view, legal, plan.lifted, spot.target);
    // Stryker disable next-line ConditionalExpression: onClickTarget leaves the board IDLE whenever it sends an action, never the lifted build, so the second test holds whenever the first does
    if (result.action !== undefined || result.interaction !== plan.lifted) return result;
    return { interaction: plan.missed ?? IDLE };
  }
  // ME-ALTPLAY: a free drop casts face-up; setting asks its timing through the picker.
  if (spot.at === "board" && plan.freeDrop)
    return pickInPlay(plan.lifted, plan.kind === "play" ? { faceDown: "up" } : {});
  return { interaction: plan.missed ?? IDLE };
}

/** R8750000: `highlight` with `pile` lit and named as a drop pile, which the board draws the wider area and mark on. */
function withDropPile(highlight: Highlight, pile: string): Highlight {
  return {
    ...highlight,
    glow: new Set([...(highlight.glow ?? []), pile]),
    dropPiles: new Set([...(highlight.dropPiles ?? []), pile]),
  };
}

/**
 * R5705000: the board's highlight with the viewer's Deck lit while `plan` (the drag last lifted) is still
 * in flight (`interaction` is its lift) and `legal` lists its card's `trade`. A refused Trade lights nothing.
 */
export function withTradeGlow(highlight: Highlight, plan: DragPlan | null, interaction: Interaction): Highlight {
  if (plan?.trade === undefined || !("action" in plan.trade) || interaction !== plan.lifted) return highlight;
  return withDropPile(highlight, TRADE_DROP_TESTID);
}

/** R7760023: the highlight with the viewer's Graveyard lit while `plan` is lifted and its `disenchant` listed. */
export function withDisenchantGlow(highlight: Highlight, plan: DragPlan | null, interaction: Interaction): Highlight {
  if (plan?.disenchant === undefined || !("action" in plan.disenchant) || interaction !== plan.lifted) return highlight;
  return withDropPile(highlight, DISENCHANT_DROP_TESTID);
}
