// What changes a fight, step by step (#9952, R10354003): a Trap that springs, a Divine Shield that breaks, a hit that is
// weaker than its attacker, stats a card changes, a Unit that comes back, a Starship that launches and a Unit whose
// Charge comes before the first turn. Read off the views the board plays.

import type { GameEvent, PlayerView, Row, UnitView } from "@jackioh/shared";

import { newEventsSince } from "../../game/animations.ts";

export type MomentKind = "trap" | "shield" | "reborn" | "back" | "freed" | "changed" | "blocked" | "starship" | "charge";
type Player = PlayerView["viewer"];
/** `by` is whose side of the board it is on, and `zone` where. `change` is what its stats changed by, `amount` how much of a hit it did not take. */
export type Moment = { kind: MomentKind; by: Player; zone: { row: Row; lane: number }; change?: Stats; amount?: number };
type Stats = { attack: number; health: number };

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

/**
 * What a card that weakens a Unit does to the stats of each Unit it changes at once: a swap is told on both. One that only
 * strengthens has the board's own mark.
 */
function changesOf({ events, causes }: PlayerView, fresh: readonly GameEvent[]): Map<string, Stats> {
  const groups = new Map<string, Map<string, Stats>>();
  events.forEach((event, index) => {
    if (event.type !== "buffed" || !fresh.includes(event)) return;
    const cause = causes?.[index];
    const key = `${cause?.sourceId ?? ""}@${String(cause?.parent ?? "")}`;
    const group = groups.get(key) ?? new Map<string, Stats>();
    const before = group.get(event.instanceId) ?? { attack: 0, health: 0 };
    groups.set(key, group.set(event.instanceId, { attack: before.attack + event.attack, health: before.health + event.health }));
  });
  const weakening = [...groups.values()].filter((group) => [...group.values()].some(({ attack, health }) => attack < 0 || health < 0));
  return new Map(weakening.flatMap((group) => [...group]));
}

export function momentsOf(views: readonly PlayerView[]): Moment[][] {
  /** The Units whose Charge has come; null once a Unit has attacked in its turn. */
  let charged: Set<string> | null = new Set();
  const [fell, held] = [new Set<string>(), new Set<string>()];
  let landed: Moment[] = [];
  return freshOf(views).map((fresh, at) => {
    const before = unitsOf(views[at - 1]);
    const now = views[at];
    // A Unit that comes back after the blow lands as its step ends, so the next one says it.
    const moments = landed;
    landed = [];
    let struck = false;
    const attacks = new Map([...before].map(([id, { unit }]) => [id, unit.attack]));
    const changes = now === undefined ? new Map<string, Stats>() : changesOf(now, fresh);
    for (const [id, change] of changes) {
      const unit = before.get(id) ?? unitsOf(now).get(id);
      if (unit !== undefined) moments.push({ kind: "changed", by: unit.by, zone: unit.zone, change });
    }
    for (const event of fresh) {
      if (event.type === "buffed") attacks.set(event.instanceId, (attacks.get(event.instanceId) ?? 0) + event.attack);
      else if (event.type === "destroyed") fell.add(event.instanceId);
      else if (event.type === "held") held.add(event.instanceId);
      else if (event.type === "attackDeclared") struck = true;
      if (event.type === "trapFired") {
        moments.push({ kind: "trap", by: event.controller, zone: { row: event.row, lane: event.lane } });
      } else if (event.type === "starshipLaunched") {
        const ship = unitsOf(views[at]).get(event.instanceId);
        moments.push({ kind: "starship", by: event.player, zone: ship?.zone ?? { row: "backrow", lane: 1 } });
      } else if (event.type === "summoned" && event.via === REBORN) {
        moments.push({ kind: "reborn", by: event.player, zone: { row: event.row, lane: event.lane } });
      } else if (event.type === "summoned" && (fell.has(event.instanceId) || held.has(event.instanceId))) {
        const kind = held.has(event.instanceId) ? "freed" : "back";
        const where = struck && at + 1 < views.length ? landed : moments;
        where.push({ kind, by: event.player, zone: { row: event.row, lane: event.lane } });
        fell.delete(event.instanceId);
        held.delete(event.instanceId);
      } else if (event.type === "damage" && event.combat && event.crit !== true) {
        const hit = before.get(event.targetId);
        const amount = (attacks.get(event.sourceId ?? "") ?? 0) - event.amount;
        // Its Armor, which its face shows, says the rest itself, and what a card did to it goes before.
        if (hit !== undefined && amount > hit.unit.armor && !changes.has(event.targetId)) moments.push({ kind: "blocked", by: hit.by, zone: hit.zone, amount });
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
