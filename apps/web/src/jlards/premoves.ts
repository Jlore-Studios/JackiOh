// The queue of premoves (docs/jlore-jlards.md JJ9): what a player lined up on the other player's turn, and how it runs
// as theirs starts. Pure and apart from React (usePremoves.ts holds one). It decides no rule (CLAUDE.md rule 7): what
// may be queued is the engine's list (`JlardsView.premoves`), from which `narrow` only takes what an earlier queued
// move has used up, and whether a move is legal is the engine's answer to it when it runs.

import type { ActionBody, CardView, PlayerView } from "@jackioh/shared";

import { attackerTestid, playSourceTestid, zoneKey } from "../game/actions.ts";
import { newEventsSince } from "../game/animations.ts";
import { cardInView } from "../game/cardInView.ts";
import { testid, type Highlight } from "../game/contract.ts";
import { jlardsTestid } from "./testids.ts";

export const PREMOVE_TYPES = ["play", "attack", "switchPosition", "activate", "activatePower", "trade", "disenchant", "buy", "endTurn"] as const;

export type Premove = Extract<ActionBody, { type: (typeof PREMOVE_TYPES)[number] }>;

/** `label` is the move in the player's words as it was queued, so a move whose card has left still has its name. */
export type QueuedMove = { body: Premove; label: string };

/** Why the queue stopped, for the notice: the move it names, by its number, and how many after it were dropped. */
export type Stop = { n: number; label: string; dropped: number; why: { kind: "refused"; reason: string } | { kind: "question" } | { kind: "turnOver" } };

export type PremoveQueue = {
  /** What is still to run, in order. */
  moves: readonly QueuedMove[];
  /** How many have run, so what is left keeps its numbers. */
  ran: number;
  /** The last one that ran. */
  last: QueuedMove | null;
  /** While `moves[0]` waits for its answer: the view it was sent against, and the error that stood then. */
  sent: { view: PlayerView; error: string | null } | null;
  /** The turn the first move was queued on: a view of an earlier turn is another game's. */
  since: number;
  stop: Stop | null;
};

export const NO_PREMOVES: PremoveQueue = { moves: [], ran: 0, last: null, sent: null, since: 0, stop: null };

export function isPremove(body: ActionBody): body is Premove {
  return (PREMOVE_TYPES as readonly string[]).includes(body.type);
}

export function queueMove(queue: PremoveQueue, move: QueuedMove, turn: number): PremoveQueue {
  return { ...queue, moves: [...queue.moves, move], since: queue.moves.length === 0 ? turn : queue.since, stop: null };
}

/** Takes back the move numbered `n` and all after it; one already sent stays, since it cannot be unsent. */
export function takeBack(queue: PremoveQueue, n: number): PremoveQueue {
  const keep = Math.max(n - queue.ran - 1, queue.sent === null ? 0 : 1);
  return keep === 0 ? NO_PREMOVES : { ...queue, moves: queue.moves.slice(0, keep) };
}

function stopped(queue: PremoveQueue, why: Stop["why"], at: { n: number; label: string }, dropped: number): PremoveQueue {
  return { ...NO_PREMOVES, since: queue.since, stop: { ...at, why, dropped } };
}

export type RunBoard = {
  view: PlayerView;
  /** The board shows `view` and may act on it. */
  ready: boolean;
  /** The route's refusal line (`GameProps.error`). */
  error: string | null;
};

/** The notice of a stop lasts that turn, and that of a turn cut short the other player's. */
function isOld(stop: Stop | null, view: PlayerView): boolean {
  return stop !== null && (view.active === view.viewer) === (stop.why.kind === "turnOver");
}

/**
 * One step of the queue against what the board knows now: the queue after it, and the move to send, if any. Nothing is
 * sent before the player's own turn or while a question is open, and one move waits for the last one's answer. An
 * accepted move is one that left an event: a new view alone may be a reconnection's.
 */
export function stepQueue(queue: PremoveQueue, { view, ready, error }: RunBoard): { queue: PremoveQueue; send?: Premove } {
  const [head, ...rest] = queue.moves;
  if (view.result !== null || view.turn < queue.since) return { queue: NO_PREMOVES };
  if (head === undefined) return { queue: queue.ran > 0 || isOld(queue.stop, view) ? NO_PREMOVES : queue };
  if (queue.sent !== null) {
    if (newEventsSince(queue.sent.view.events, view.events).length > 0) {
      return stepQueue({ ...queue, moves: rest, ran: queue.ran + 1, last: head, sent: null }, { view, ready, error });
    }
    if (error === null || error === "") return queue.sent.error === null ? { queue } : { queue: { ...queue, sent: { ...queue.sent, error: null } } };
    if (error === queue.sent.error && view === queue.sent.view) return { queue };
    return { queue: stopped(queue, { kind: "refused", reason: error }, { n: queue.ran + 1, label: head.label }, rest.length) };
  }
  const { last } = queue;
  if (last !== null) {
    const at = { n: queue.ran, label: last.label };
    if (view.active !== view.viewer) {
      // The engine ends a turn with nothing left to do by itself, and that is all a queued End turn asked for.
      return { queue: head.body.type === "endTurn" ? NO_PREMOVES : stopped(queue, { kind: "turnOver" }, at, queue.moves.length) };
    }
    if (view.pending !== null) return { queue: stopped(queue, { kind: "question" }, at, queue.moves.length) };
  }
  if (view.active !== view.viewer || view.phase !== "main" || view.pending !== null || !ready) return { queue };
  return { queue: { ...queue, sent: { view, error: error === "" ? null : error } }, send: head.body };
}

/** The attacks a unit may still queue: its own number a turn, one where the view names none. */
function attacksOf(view: PlayerView, attackerId: string): number {
  return view.you.units.find((unit) => unit?.instanceId === attackerId)?.attacks?.of ?? 1;
}

function abilityKey(body: Extract<Premove, { type: "activate" | "activatePower" }>): string {
  return `${body.instanceId}:${body.type === "activate" ? (body.ability ?? "") : ""}`;
}

/** The uses an ability has a turn, as far as the view says; Infinity for an unlimited one. */
function usesOf(view: PlayerView, body: Extract<Premove, { type: "activate" }>): number {
  const standing = cardInView(view, body.instanceId)?.activations?.find(({ ability }) => ability === body.ability);
  return standing === undefined ? 1 : (standing.usesLeft ?? Infinity);
}

/** Moves whose outcome may give mana, Buys or Prophet, which the client cannot tell. */
const MAY_GIVE: ReadonlySet<Premove["type"]> = new Set(["play", "attack", "activate", "activatePower"]);

/** What the queued moves have used up. */
function usedBy(moves: readonly Premove[]) {
  const cards = new Set<string>();
  const zones = new Set<string>();
  const count = new Map<string, number>();
  const add = (key: string): void => {
    count.set(key, (count.get(key) ?? 0) + 1);
  };
  let over = false;
  for (const body of moves) {
    switch (body.type) {
      case "play":
        cards.add(body.instanceId);
        if (body.zone !== undefined && body.equip !== true) zones.add(zoneKey(body.zone));
        break;
      case "trade":
      case "disenchant":
        cards.add(body.instanceId);
        break;
      case "attack":
        add(`attack:${body.attackerId}`);
        break;
      case "switchPosition":
        add(`switch:${body.instanceId}`);
        break;
      case "activate":
      case "activatePower":
        add(`use:${abilityKey(body)}`);
        break;
      case "buy":
        add(`buy:${body.pile}`);
        break;
      case "endTurn":
        over = true;
        break;
    }
    if ("tributes" in body) for (const id of body.tributes ?? []) cards.add(id);
  }
  return { cards, zones, times: (key: string): number => count.get(key) ?? 0, over };
}

/**
 * The engine's list less what the queue has used up: a card played, traded or given as a Tribute, a lane taken, a
 * unit's attack or switch, an ability's uses, a pile's last copy, and everything after End turn. A move that costs more
 * than the queue leaves goes too, unless a queued move may give the rest: then it may be queued, unlit (`isShort`).
 */
export function narrow(view: PlayerView, offered: readonly ActionBody[], moves: readonly Premove[]): readonly ActionBody[] {
  if (moves.length === 0) return offered;
  const used = usedBy(moves);
  if (used.over) return [];
  const left = moves.some(({ type }) => MAY_GIVE.has(type)) ? null : leftOf(view, moves);
  return offered.filter((body) => {
    if (left !== null && isShort(view, left, body)) return false;
    if ("instanceId" in body && used.cards.has(body.instanceId)) return false;
    if ("tributes" in body && body.tributes?.some((id) => used.cards.has(id)) === true) return false;
    if ("targets" in body && body.targets?.some((target) => target.pick === "instance" && used.cards.has(target.instanceId)) === true) return false;
    switch (body.type) {
      case "play":
        return body.zone === undefined || !used.zones.has(zoneKey(body.zone));
      case "attack":
        return (
          !used.cards.has(body.attackerId) &&
          used.times(`switch:${body.attackerId}`) === 0 &&
          used.times(`attack:${body.attackerId}`) < attacksOf(view, body.attackerId)
        );
      case "switchPosition":
        return used.times(`switch:${body.instanceId}`) + used.times(`attack:${body.instanceId}`) === 0;
      case "activate":
        return used.times(`use:${abilityKey(body)}`) < usesOf(view, body);
      case "activatePower":
        return used.times(`use:${abilityKey(body)}`) === 0;
      case "buy": {
        const pile = view.jlards?.piles.find(({ id }) => id === body.pile);
        return pile === undefined || used.times(`buy:${body.pile}`) < pile.left;
      }
      default:
        return true;
    }
  });
}

/** What a player can spend, and what a move spends of it. */
export type Purse = { mana: number; buys: number; prophet: number };

const NOTHING: Purse = { mana: 0, buys: 0, prophet: 0 };

function playCost(card: CardView | null, body: Extract<Premove, { type: "play" }>): number {
  if (card === null) return 0;
  if (body.embiggen === true && card.embiggenCost !== undefined) return card.embiggenCost;
  return card.cost + (card.fixedX === undefined ? (body.x ?? 0) : 0);
}

/** What the view says a move costs now, for the count alone: the engine takes the price when the move runs. */
export function costOf(view: PlayerView, body: ActionBody): Purse {
  if (body.type === "play") return { ...NOTHING, mana: playCost(cardInView(view, body.instanceId), body) };
  if (body.type === "activatePower") {
    return { ...NOTHING, mana: view.you.hero.powers.find(({ instanceId }) => instanceId === body.instanceId)?.x ?? 0 };
  }
  if (body.type !== "buy") return NOTHING;
  const pile = view.jlards?.piles.find(({ id }) => id === body.pile);
  if (pile === undefined) return NOTHING;
  const price = body.radiant === true ? (pile.radiantPrice ?? pile.price) : pile.price;
  return pile.kind === "prophet" ? { ...NOTHING, prophet: price } : { mana: price, buys: 1, prophet: 0 };
}

/** What the queue leaves to spend; below zero where it counts on a card to give more. */
export function leftOf(view: PlayerView, moves: readonly Premove[]): Purse {
  const have = { mana: view.you.mana.current, buys: view.jlards?.you.buys ?? 0, prophet: view.jlards?.you.prophet ?? 0 };
  return moves.reduce((left, body) => {
    const cost = costOf(view, body);
    return { mana: left.mana - (view.you.infiniteMana === true ? 0 : cost.mana), buys: left.buys - cost.buys, prophet: left.prophet - cost.prophet };
  }, have);
}

/** Whether `body` costs more than the queue leaves, so it runs only if a queued card gives the rest. */
export function isShort(view: PlayerView, left: Purse, body: ActionBody): boolean {
  const cost = costOf(view, body);
  return (cost.mana > left.mana && view.you.infiniteMana !== true && cost.mana > 0) || (cost.buys > 0 && cost.buys > left.buys) || (cost.prophet > 0 && cost.prophet > left.prophet);
}

/** `highlight` without the green of a card whose every listed play is short: it may still be queued. */
export function withoutShortGlow(highlight: Highlight, view: PlayerView, left: Purse, listed: readonly ActionBody[]): Highlight {
  if (highlight.glow === undefined) return highlight;
  const paid = new Set<string>();
  const short = new Set<string>();
  for (const body of listed) {
    if (body.type === "play") (isShort(view, left, body) ? short : paid).add(playSourceTestid(view, body.instanceId));
  }
  const glow = new Set([...highlight.glow].filter((at) => !short.has(at) || paid.has(at)));
  return { ...highlight, glow };
}

/** The view as the queue leaves it to spend, for the board's own counts. */
export function withLeft(view: PlayerView, left: Purse): PlayerView {
  if (view.jlards === undefined) return view;
  return {
    ...view,
    you: { ...view.you, mana: { ...view.you.mana, current: left.mana } },
    jlards: { ...view.jlards, you: { ...view.jlards.you, buys: left.buys, ...(view.jlards.you.prophet === undefined ? {} : { prophet: left.prophet }) } },
  };
}

/** A queued move's mark on the board: its number, its words, and the card it would lay in a lane. */
export type PremoveMark = { n: number; label: string; ghost?: { defId: string; radiant: boolean } };

/** Where a queued move is marked, by the testid of what it is on: the card it plays and its lane, the attacker, the pile, End turn. */
export function marksOf(view: PlayerView, queue: PremoveQueue): ReadonlyMap<string, readonly PremoveMark[]> {
  const marks = new Map<string, PremoveMark[]>();
  queue.moves.forEach(({ body, label }, index) => {
    const mark: PremoveMark = { n: queue.ran + index + 1, label };
    const put = (at: string, over: Partial<PremoveMark> = {}): void => {
      marks.set(at, [...(marks.get(at) ?? []), { ...mark, ...over }]);
    };
    switch (body.type) {
      case "play": {
        put(testid.handCard(body.instanceId));
        const card = cardInView(view, body.instanceId);
        const side = body.zone?.player === undefined || body.zone.player === view.viewer ? "you" : "opponent";
        if (body.zone !== undefined && card !== null) {
          put(testid.zone(side, body.zone.row, body.zone.lane), { ghost: { defId: card.defId, radiant: card.radiant } });
        }
        break;
      }
      case "trade":
      case "disenchant":
        put(testid.handCard(body.instanceId));
        break;
      case "attack":
        put(attackerTestid(view, body.attackerId));
        break;
      case "switchPosition":
      case "activate":
      case "activatePower":
        put(testid.card(body.instanceId));
        break;
      case "buy":
        put(jlardsTestid.pile(body.pile));
        break;
      case "endTurn":
        put(testid.endTurn);
        break;
    }
  });
  return marks;
}
