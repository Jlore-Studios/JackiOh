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
import { bgConstants } from "./content.ts";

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

/** The boards to show in order, one for each step in which something happens. */
export function stepsOf({ steps: played, fresh }: Pick<CombatReplay, "steps" | "fresh">): PlayerView[] {
  const steps: PlayerView[] = [];
  for (const view of played.map((step, at) => withoutTurns(marked(step.view, at, fresh[at] ?? 0)))) {
    const last = steps.at(-1);
    if (last === undefined || newEventsSince(last.events, view.events).length > 0) steps.push(view);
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

/** R10022000: the catalog's definitions of the cards in `numbers`, each face at the Attack and Health given there. */
function defsAt(numbers: NonNullable<CombatInput["numbers"]>): CardDefs {
  const defs: CardDefs = {};
  for (const [defId, { base, radiant }] of Object.entries(numbers)) {
    const def = CATALOG[defId];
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

/** When the last step has to be over, so the damage is seen too before the phase's time is up. */
export function playbackEnds(now: number, deadline: number | null): number {
  const whole = bgConstants().combatSecondsMax * 1000;
  const given = Math.max(0, Math.min(whole, deadline === null ? whole : deadline - now));
  return now + given - Math.min(COMBAT_SUM_MS, given * COMBAT_SUM_SHARE);
}

/** The most the step on screen may last: the time left, shared by the steps left, itself among them. */
export function slotOf(now: number, ends: number, stepsLeft: number): number {
  return Math.max(0, ends - now) / Math.max(1, stepsLeft);
}
