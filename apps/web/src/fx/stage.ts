// Stage directions (S7; B46–B48) bridge BUILD M5-T4's stale board with holds, conceals, and targeted lunges.
// R200: never pace or reschedule entries; FxLayer ends holds and conceals with the view or FX_HOLD_MAX_MS.
// R202: stand-ins show only viewer-visible cards, otherwise a card-shaped light. Pure, like `cues.ts`.

import { hasKeyword, type GameEvent, type PlayerView } from "@jackioh/shared";

import { flavorOfId } from "../cards/flavor.ts";
import { ANOMALY_SET_PIECE, animTestid, landingOf, locateInstance, slamFor, targetFor, type AnimationEntry } from "../game/animations.ts";
import { sideOf, testid } from "../game/contract.ts";
import {
  FX_CONCEAL_AT,
  FX_FLAVOR_LIVE,
  FX_HOLD_MAX_MS,
  FX_LUNGE_CONTACT_AT,
  FX_MIND_CONTROL_FLIGHT_FRACTION,
  FX_SHOT_LAUNCH_AT,
  FX_SHOT_SHAKE_TRAUMA,
  FX_SLAM_AT,
} from "./constants.ts";
import { frac, tid } from "./build.ts";
import { flavorLook, type FlavorLook } from "./flavors.ts";
import { spellExitOf } from "./spellExit.ts";
import { starshipBroadside } from "./starship.ts";
import type { FxAnchor, FxCue, FxPlanEnv, FxShotCue } from "./types.ts";
import { unitsShown } from "../game/twoMan.ts";

/** The contact spark's base count and power (rule 9). */
const STAGE_TUNING = {
  contactSpark: { count: 14, power: 1 },
} as const;

const HERO_TARGET = /^hero-(p1|p2)$/;

function attackTarget(targetId: string, view: PlayerView): string | null {
  const hero = HERO_TARGET.exec(targetId)?.[1];
  if (hero === "p1" || hero === "p2") return testid.hero(sideOf(view, hero));
  return locateInstance(view, targetId);
}

type Ctx = { entry: AnimationEntry; view: PlayerView; env: FxPlanEnv; D: number };

/**
 * #1442: the look of the shot `attackerId` fires, when `view` shows it with Ranged, else `null`; only its
 * public `defId` and `keywords` are read (R202; CLAUDE.md rule 7). R1081000: a Unit standing in a backrow
 * zone attacks as any Unit does, and the view carries it as its face-up slot's `unit`.
 */
function rangedLook(attackerId: string, view: PlayerView): FlavorLook | null {
  for (const side of [view.you, view.opponent]) {
    const standing = side.backrow.map((slot) => (slot !== null && slot.faceDown === false ? slot.unit : undefined));
    for (const unit of [...unitsShown(side), ...standing]) {
      if (unit === null || unit === undefined || unit.instanceId !== attackerId) continue;
      return hasKeyword(unit.keywords, "Ranged") ? flavorLook(flavorOfId(unit.defId, view.defs), unit.instanceId) : null;
    }
  }
  return null;
}

/** R2789000: whether `view` shows `attackerId` with Flying (a Unit standing in a backrow zone included, R1081000). */
function flies(attackerId: string, view: PlayerView): boolean {
  for (const side of [view.you, view.opponent]) {
    const standing = side.backrow.map((slot) => (slot !== null && slot.faceDown === false ? slot.unit : undefined));
    for (const unit of [...unitsShown(side), ...standing]) {
      if (unit !== null && unit !== undefined && unit.instanceId === attackerId) return hasKeyword(unit.keywords, "Flying");
    }
  }
  return false;
}

/** #1443: one flavor shot, timed as in `shotCues`; a non-combat damage's volley (cues.ts) fires it on its own. */
export function shotCue(
  look: FlavorLook,
  from: FxAnchor,
  to: FxAnchor,
  delayMs: number,
  flightMs: number,
  density: number,
): FxShotCue {
  return { kind: "shot", shot: look.projectile, colors: look.colors, preset: look.particle, from, to, delayMs, flightMs, density };
}

/** #1442: a Ranged attacker's still lunge; its shot leaves during the hang and lands on the lunge's contact (R10182000). */
function shotCues(look: FlavorLook, attacker: string, target: string, c: Ctx): FxCue[] {
  const launch = frac(FX_SHOT_LAUNCH_AT, c.D);
  const contact = frac(FX_LUNGE_CONTACT_AT, c.D);
  const cues: FxCue[] = [
    { kind: "lunge", attacker, target, delayMs: 0, durationMs: c.D, still: true },
    shotCue(look, tid(attacker), tid(target), launch, contact - launch, c.env.intensity),
  ];
  if (look.projectile.motion === "arc" && look.projectile.shake === true) {
    const trauma = Math.min(1, FX_SHOT_SHAKE_TRAUMA * c.env.intensity);
    if (trauma > 0) cues.push({ kind: "shake", trauma, delayMs: contact });
  }
  return cues;
}

function stageOf(event: GameEvent, c: Ctx): FxCue[] {
  const { entry, view, D } = c;
  const hold = (from: FxAnchor | null, to: string, landMs: number, set = false): FxCue => ({
    kind: "hold",
    from,
    to: tid(to),
    delayMs: 0,
    landMs,
    durationMs: FX_HOLD_MAX_MS,
    // R10183000: the stand-in charges before it flies, landing on `landMs` all the same.
    ...(entry.charge === undefined ? {} : { chargeMs: entry.charge.ms }),
    ...(set ? { set: true as const } : {}),
  });
  const conceal = (id: string, mode: "now" | "after" | "under", delayMs = mode === "now" ? 0 : frac(FX_CONCEAL_AT, D)): FxCue => ({
    kind: "conceal",
    testid: id,
    mode,
    delayMs,
    durationMs: FX_HOLD_MAX_MS,
  });

  switch (event.type) {
    case "cardPlayed": {
      const paired = entry.events.some((e) => e.type === "summoned" && e.instanceId === event.instanceId);
      const at = targetFor(event, view);
      if (paired || at === null || !at.startsWith("hand-card-")) return [];
      // R10184000: a Spell's exit draws over its card (which steps under the layer) and bursts it away, so it goes at the
      // burst, not after its own lift.
      const exit = spellExitOf(entry, event, view, c.env);
      return exit === null ? [conceal(at, "after")] : [conceal(at, "under", exit.startMs), conceal(at, "now", exit.burstMs)];
    }
    case "summoned": {
      const zone = targetFor(event, view);
      // R3337003: an Anomaly's held set piece lands its board's cards out of its rift itself (fx/anomaly.ts).
      if (zone === null || (entry.rift !== undefined && entry.setPiece?.key === ANOMALY_SET_PIECE)) return [];
      // #2111, R2111000: whatever lands in a backrow zone is set, not slammed.
      const set = event.row === "backrow";
      const played = entry.events.find(
        (e): e is Extract<GameEvent, { type: "cardPlayed" }> => e.type === "cardPlayed" && e.instanceId === event.instanceId,
      );
      // R10183000: the flight starts after the charge (and a slam's anticipation) and lands on
      // the same slam beat the queue holds the board for; never the set piece's hold, which its own
      // entry draws instead. R10186000: every copy of a wave lands on that one beat.
      const landing = landingOf(event);
      const slam = landing === null ? undefined : slamFor(entry, landing);
      const wait = (slam?.anticipationMs ?? 0) + (entry.charge?.ms ?? 0);
      const landMs = wait + frac(FX_SLAM_AT, D - wait);
      // R502: a card cast as it was drawn never was in a hand, so it comes out of its Deck pile.
      if (played !== undefined && c.env.memory.castOnDraw(played)) {
        return [hold(tid(animTestid.library(sideOf(view, played.player))), zone, landMs, set)];
      }
      if (played !== undefined && event.instanceId !== "hidden") {
        // R227: a card set face-down took a fresh id, and its hand card still has the old one.
        const inHand = locateInstance(view, event.formerId ?? event.instanceId);
        if (inHand !== null && inHand.startsWith("hand-card-")) {
          return [hold(tid(inHand), zone, landMs, set), conceal(inHand, "now")];
        }
      }
      if (played !== undefined && sideOf(view, played.player) === "opponent") {
        // Out of a hand the viewer only sees as backs: a back flies to the zone (R202).
        return [hold(tid(animTestid.hand("opponent")), zone, landMs, set)];
      }
      return [hold(null, zone, landMs, set)];
    }
    case "destroyed":
    case "exiled":
    case "bounced": {
      const at = targetFor(event, view);
      return at !== null && at.startsWith("card-") ? [conceal(at, "after")] : [];
    }
    case "discarded": {
      const at = targetFor(event, view);
      return at !== null && at.startsWith("hand-card-") ? [conceal(at, "after")] : [];
    }
    case "controlChanged": {
      const zone = targetFor(event, view);
      if (zone === null || event.instanceId === "hidden") return [];
      const from = locateInstance(view, event.instanceId);
      if (from === null || !from.startsWith("card-")) return [];
      return [hold(tid(from), zone, frac(FX_MIND_CONTROL_FLIGHT_FRACTION, D)), conceal(from, "now")];
    }
    case "attackDeclared": {
      const attacker = targetFor(event, view);
      const target = attackTarget(event.targetId, view);
      if (attacker === null || target === null || attacker === target) return [];
      // R3334002: a launched Starship fires its broadside where it stands (starship.ts draws the guns),
      // or, with no weapons, rams prow first.
      const broadside = starshipBroadside(view, event.attackerId);
      if (broadside !== null && broadside.length > 0) return [{ kind: "lunge", attacker, target, delayMs: 0, durationMs: D, still: true }];
      const look = broadside === null && FX_FLAVOR_LIVE ? rangedLook(event.attackerId, view) : null;
      if (look !== null) return shotCues(look, attacker, target, c);
      const tuning = STAGE_TUNING.contactSpark;
      return [
        // R2789000: a Flying attacker's lunge arcs over the lane.
        {
          kind: "lunge",
          attacker,
          target,
          delayMs: 0,
          durationMs: D,
          ...(flies(event.attackerId, view) ? { arc: true as const } : {}),
          ...(broadside === null ? {} : { ram: true as const }),
        },
        {
          kind: "burst",
          preset: "spark",
          at: tid(target),
          delayMs: frac(FX_LUNGE_CONTACT_AT, D),
          count: Math.max(1, Math.round(tuning.count * c.env.intensity)),
          spread: "point",
          power: tuning.power,
        },
      ];
    }
    default:
      return [];
  }
}

export function planStage(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  if (!(env.intensity > 0)) return [];
  const cues: FxCue[] = [];
  for (const event of entry.events) cues.push(...stageOf(event, { entry, view, env, D: entry.durationMs }));
  return cues;
}
