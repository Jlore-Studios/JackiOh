// The fight the server decided, played again by this browser's engine from its input (R9261000). Only the views may
// reach the screen: the input beside them names the enemy's face-down Traps.
//
// R10022000: the card game's board marks a Unit's stats against its definition, and a fight's cards are the catalog's, so
// the views define each at the numbers the fight gives it (`input.numbers`, and nothing else of the input).

import { CATALOG } from "@jackioh/cards";
import type { BgFightView, CombatInput, CombatReplay, PerkFiring } from "@jackioh/run";
import type { CardDefs, GameEvent, PlayerView } from "@jackioh/shared";

import { newEventsSince } from "../game/animations.ts";
import { battlegrounds } from "../wasm/index.ts";
import { COMBAT_SUM_MS, COMBAT_SUM_SHARE } from "./config.ts";
import { bgConstants, bgContent } from "./content.ts";

export type Playback =
  /** Every perk that fired, by the replay step it fired on: the strip lights the granting augment then. */
  | { kind: "steps"; views: readonly PlayerView[]; firings: readonly PerkFiring[] }
  /** The engine could not play it on the host either: a tie, with nothing to show. */
  | { kind: "unplayed" }
  /** This engine came to something else than the host's, whose result is the one that counts. */
  | { kind: "mismatch" };

type Cause = NonNullable<PlayerView["causes"]>[number];

/** Nobody has a turn in a fight, though the engine opens it with one for each side. */
const isTurn = (event: GameEvent): boolean => event.type === "turnStarted";

/** `view` without its turns' starts, each cause still beside its event and naming its parent. */
export function withoutTurns(view: PlayerView): PlayerView {
  if (!view.events.some(isTurn)) return view;
  const place = new Map<number, number>();
  view.events.forEach((event, index) => {
    if (!isTurn(event)) place.set(index, place.size);
  });
  const events = view.events.filter((event) => !isTurn(event));
  if (view.causes === undefined) return { ...view, events };
  const causes = view.events.flatMap((event, index): Cause[] => {
    if (isTurn(event)) return [];
    const { parent, ...cause } = view.causes?.[index] ?? {};
    const moved = parent === undefined ? undefined : place.get(parent);
    // What a turn's start caused is a root of its own once that is gone.
    if (moved === undefined) return [parent === undefined ? cause : { ...cause, depth: 0 }];
    return [{ ...cause, parent: moved }];
  });
  return { ...view, events, causes };
}

/**
 * `view`, the replay's step `at`, with each event marked by the step it is of: its newest `fresh` its own, the others
 * the step before's. The board, its sounds and its log each find what is new by comparing events (`newEventsSince`), and
 * a Unit that attacks again as it did before makes the same ones.
 */
function marked(view: PlayerView, at: number, fresh: number): PlayerView {
  const own = view.events.length - fresh;
  return { ...view, events: view.events.map((event, index) => ({ ...event, playbackStep: index < own ? at - 1 : at })) };
}

/** How many steps back a view's events reach: the log draws when the page has time, and may miss a few boards. */
const REACH = 4;

/**
 * `view` with the events of the steps before it ahead of its own. The engine's window may hold nothing but the step's,
 * and the log says that some are missing between two boards it is shown that share none (R745).
 */
function joined(view: PlayerView, before: PlayerView, steps: readonly PlayerView[]): PlayerView {
  const shared = view.events.length - newEventsSince(before.events, view.events).length;
  const oldest = steps.at(-REACH);
  const known = oldest === undefined ? 0 : before.events.length - newEventsSince(oldest.events, before.events).length;
  const cut = Math.min(known, before.events.length - shared);
  const kept = before.events.slice(cut);
  const events = [...kept, ...view.events.slice(shared)];
  if (view.causes === undefined || before.causes === undefined) return { ...view, events, causes: undefined };
  const moved = ({ parent, ...cause }: Cause, by: number): Cause => {
    if (parent === undefined) return cause;
    return parent + by < 0 ? { ...cause, depth: 0 } : { ...cause, parent: parent + by };
  };
  const causes = [...before.causes.slice(cut).map((cause) => moved(cause, -cut)), ...view.causes.slice(shared).map((cause) => moved(cause, kept.length - shared))];
  return { ...view, events, causes };
}

/** What a fight's board and log say nothing of: the engine's bookkeeping, and the piles and prices of the card game. */
const UNSEEN: ReadonlySet<GameEvent["type"]> = new Set([
  "hookResolving",
  "critRolled",
  "manaChanged",
  "jadeChanged",
  "resourceGained",
  "drawn",
  "addedToHand",
  "shuffledIn",
  "costChanged",
  "libraryOverflow",
  "burned",
]);

/** Whether nothing is seen to happen from `before` to `view`, whose newest events are `fresh`. */
function still(before: PlayerView, view: PlayerView, fresh: readonly GameEvent[]): boolean {
  const lanes = ({ you, opponent }: PlayerView): string => JSON.stringify([you.units, you.backrow, opponent.units, opponent.backrow]);
  return fresh.every(({ type }) => UNSEEN.has(type)) && (fresh.length === 0 || lanes(before) === lanes(view));
}

/** The boards to show in order, one for each step in which something is seen to happen (R10317002). */
export function stepsOf({ steps: played, fresh }: Pick<CombatReplay, "steps" | "fresh">): PlayerView[] {
  const steps: PlayerView[] = [];
  for (const view of played.map((step, at) => withoutTurns(marked(step.view, at, fresh[at] ?? 0)))) {
    const last = steps.at(-1);
    if (last === undefined) steps.push(view);
    else if (!still(last, view, newEventsSince(last.events, view.events))) steps.push(joined(view, last, steps));
    // Nothing to play: the newer board, with the older one's events, which are the ones the next step is told apart from.
    else steps[steps.length - 1] = { ...view, events: last.events, causes: last.causes };
  }
  return steps;
}

/** The blows that ended a fight played here, told by the event itself: one looks like any other. */
const endings = new WeakSet<GameEvent>();

/** Whether `event` is the last attack of its fight. */
export const endsFight = (event: GameEvent): boolean => endings.has(event);

function markEnding(views: readonly PlayerView[]): void {
  for (let at = views.length - 1; at > 0; at -= 1) {
    const fresh = newEventsSince(views[at - 1]?.events ?? [], views[at]?.events ?? []);
    const blow = fresh.findLast((event) => event.type === "attackDeclared");
    if (blow === undefined) continue;
    endings.add(blow);
    return;
  }
}

/** R10317001: the Units this mode calls by another name than their card has, which the fight's log would say. */
function renamed(): CardDefs {
  const units = Object.values(bgContent().units).flatMap(({ def: id, name }) => {
    const def = CATALOG[id];
    return def === undefined || def.name === name ? [] : [[id, { ...def, name }] as const];
  });
  return Object.fromEntries(units);
}

/** R10022000: the catalog's definitions of the cards in `numbers`, each face at the Attack and Health given there. */
function defsAt(numbers: NonNullable<CombatInput["numbers"]>): CardDefs {
  const defs: CardDefs = renamed();
  for (const [defId, { base, radiant }] of Object.entries(numbers)) {
    const def = defs[defId] ?? CATALOG[defId];
    if (def !== undefined) defs[defId] = { ...def, base: { ...def.base, ...base }, radiant: { ...def.radiant, ...radiant } };
  }
  return defs;
}

/**
 * `views` with the fight's definitions, under those the engine made itself (a fused card, a Starship), which have the
 * fight's numbers already. Views with none of their own share one object, so no card is drawn again for it (#3633).
 */
function definedAt(views: readonly PlayerView[], numbers: NonNullable<CombatInput["numbers"]>): PlayerView[] {
  const fight = defsAt(numbers);
  return views.map((view) => ({ ...view, defs: view.defs === undefined ? fight : { ...fight, ...view.defs } }));
}

let latest: { key: string; playback: Playback } | null = null;

/** The last fight asked for is kept, since its screen and its music both read it. */
export function playbackOf(fight: BgFightView): Playback {
  const key = JSON.stringify([fight.input, fight.side, fight.result.hash, fight.unplayed]);
  if (latest?.key !== key) latest = { key, playback: played(fight) };
  return latest.playback;
}

function played({ input, side, result, unplayed }: BgFightView): Playback {
  if (unplayed === true) return { kind: "unplayed" };
  try {
    const answer = battlegrounds({ replayCombat: { input, seat: side } });
    if (answer.answer !== "replay" || answer.replay.result.hash !== result.hash) return { kind: "mismatch" };
    const views = definedAt(stepsOf(answer.replay), input.numbers ?? {});
    markEnding(views);
    return { kind: "steps", views, firings: answer.replay.perkFirings ?? [] };
  } catch {
    return { kind: "mismatch" };
  }
}

/** When a fight's time is up. */
export function combatEnds(now: number, deadline: number | null): number {
  const whole = bgConstants().combatSecondsMax * 1000;
  return now + Math.max(0, Math.min(whole, deadline === null ? whole : deadline - now));
}

/** When the last step has to be over, so the damage is seen too before the phase's time is up. */
export function playbackEnds(now: number, deadline: number | null): number {
  const ends = combatEnds(now, deadline);
  return ends - Math.min(COMBAT_SUM_MS, (ends - now) * COMBAT_SUM_SHARE);
}

/** How long step `at` of `plan` (pace.ts) lasts: its own time, or its share of what is left where less is. */
export function slotOf(now: number, ends: number, plan: readonly number[], at: number): number {
  const own = plan[at] ?? 0;
  const needed = plan.slice(at).reduce((sum, ms) => sum + ms, 0);
  return needed === 0 ? 0 : own * Math.min(1, Math.max(0, ends - now) / needed);
}
