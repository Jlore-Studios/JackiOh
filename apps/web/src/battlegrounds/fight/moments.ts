// What changes a fight, step by step (#9952): a Trap that springs, a Divine Shield that breaks, a Unit that comes back,
// a Starship that launches and a Unit whose Charge comes before the first turn. Read off the views the board plays.

import type { GameEvent, PlayerView, Row, UnitView } from "@jackioh/shared";

import { newEventsSince } from "../../game/animations.ts";

export type MomentKind = "trap" | "shield" | "reborn" | "starship" | "charge";
type Player = PlayerView["viewer"];
/** `by` is whose side of the board it is on, and `zone` where. */
export type Moment = { kind: MomentKind; by: Player; zone: { row: Row; lane: number } };

const REBORN = "Reborn";
const CHARGE = "Charge";

type Standing = { unit: UnitView; by: Player; zone: Moment["zone"] };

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

/** What happened in each view since the one before it. */
export function freshOf(views: readonly PlayerView[]): GameEvent[][] {
  return views.map((view, at) => (at === 0 ? [] : newEventsSince(views[at - 1]?.events ?? [], view.events)));
}

export function momentsOf(views: readonly PlayerView[]): Moment[][] {
  /** The Units whose Charge has come; null once a Unit has attacked in its turn. */
  let charged: Set<string> | null = new Set();
  return freshOf(views).map((fresh, at) => {
    const before = unitsOf(views[at - 1]);
    const moments: Moment[] = [];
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
