// What changes a fight, step by step (#9952): a Trap that springs, a Divine Shield that breaks, a Unit that comes back,
// a Starship that launches, a Unit whose Charge comes before the first turn, and what a card does as the fight starts,
// with the Units it does it to (R10317002). Read off the views the board plays.

import type { GameEvent, PlayerView, Row, UnitView } from "@jackioh/shared";

import { newEventsSince } from "../../game/animations.ts";

export type MomentKind = "trap" | "shield" | "reborn" | "starship" | "charge" | "start";
type Player = PlayerView["viewer"];
type Place = { by: Player; zone: { row: Row; lane: number } };
/** `by` is whose side of the board it is on, and `zone` where; `hits` are the Units it reaches. */
export type Moment = Place & { kind: MomentKind; hits?: Place[] };

const REBORN = "Reborn";
const CHARGE = "Charge";

type Standing = Place & { unit: UnitView };

function unitsOf(view: PlayerView | undefined): Map<string, Standing> {
  const all = [view?.you, view?.opponent].flatMap((side) =>
    side === undefined
      ? []
      : (["units", "backrow"] as const).flatMap((row) =>
          side[row].flatMap((slot, index): Standing[] => {
            const unit = slot === null ? null : "faceDown" in slot ? (slot.faceDown ? null : slot.unit) : slot;
            return unit == null ? [] : [{ unit: unit as UnitView, by: side.player, zone: { row, lane: index + 1 } }];
          }),
        ),
  );
  return new Map(all.map((one) => [one.unit.instanceId, one]));
}

/** Where a card of either row stands, a Unit or not. */
function placeOf(view: PlayerView | undefined, id: string): Place | undefined {
  for (const side of view === undefined ? [] : [view.you, view.opponent]) {
    for (const row of ["units", "backrow"] as const) {
      const at = side[row].findIndex((slot) => slot !== null && "instanceId" in slot && slot.instanceId === id);
      if (at >= 0) return { by: side.player, zone: { row, lane: at + 1 } };
    }
  }
  return undefined;
}

/** The Unit an event does something to, for those that a card's text causes. */
function reached(event: GameEvent): string | undefined {
  if (event.type === "damage" || event.type === "damageAbsorbed") return event.targetId;
  if (event.type === "divineShieldLost" || event.type === "buffed" || event.type === "keywordGranted") return event.instanceId;
  return event.type === "marked" && event.added ? event.instanceId : undefined;
}

/** What each card with a text for the start of combat does in a step, whose events are `fresh`. */
function startsIn(fresh: readonly GameEvent[], before: PlayerView | undefined): Moment[] {
  const starts = new Map<string, { from: Place; hits: Map<string, Place> }>();
  let acting: string | null = null;
  for (const event of fresh) {
    if (event.type === "hookResolving") {
      const from = placeOf(before, event.sourceId);
      acting = event.hook === "startOfTurn" && from !== undefined ? event.sourceId : null;
      if (acting !== null && from !== undefined && !starts.has(acting)) starts.set(acting, { from, hits: new Map() });
      continue;
    }
    const id = reached(event);
    const hit = id === undefined || id === acting ? undefined : placeOf(before, id);
    if (id !== undefined && hit !== undefined && acting !== null) starts.get(acting)?.hits.set(id, hit);
  }
  return [...starts.values()].map(({ from, hits }) => ({ kind: "start", ...from, hits: [...hits.values()] }));
}

/** What happened in each view since the one before it. */
export function freshOf(views: readonly PlayerView[]): GameEvent[][] {
  return views.map((view, at) => (at === 0 ? [] : newEventsSince(views[at - 1]?.events ?? [], view.events)));
}

export function momentsOf(views: readonly PlayerView[]): Moment[][] {
  /** The Units whose Charge has come; null once a Unit has attacked in its turn. */
  let charged: Set<string> | null = new Set();
  return freshOf(views).map((fresh, at) => {
    const before = unitsOf(views[at - 1]);
    const moments: Moment[] = startsIn(fresh, views[at - 1]);
    for (const event of fresh) {
      if (event.type === "trapFired") {
        moments.push({ kind: "trap", by: event.controller, zone: { row: event.row, lane: event.lane } });
      } else if (event.type === "starshipLaunched") {
        const ship = unitsOf(views[at]).get(event.instanceId);
        moments.push({ kind: "starship", by: event.player, zone: ship?.zone ?? { row: "backrow", lane: 1 } });
      } else if (event.type === "summoned" && event.via === REBORN) {
        moments.push({ kind: "reborn", by: event.player, zone: { row: event.row, lane: event.lane } });
      } else if (event.type === "divineShieldLost") {
        const hit = before.get(event.instanceId);
        if (hit !== undefined) moments.push({ kind: "shield", by: hit.by, zone: hit.zone });
      } else if (event.type === "attackDeclared" && !event.forced && charged !== null) {
        const attacker = before.get(event.attackerId);
        const charges = attacker?.unit.keywords.some(({ kind }) => kind === CHARGE) === true && !charged.has(event.attackerId);
        if (attacker !== undefined && charges) {
          charged.add(event.attackerId);
          moments.push({ kind: "charge", by: attacker.by, zone: attacker.zone });
        } else if (!charged.has(event.attackerId)) charged = null;
      }
    }
    return moments;
  });
}
