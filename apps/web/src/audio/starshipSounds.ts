// R3334000–R3334003 (#3334): the Starship's moments, timed to fx/starship.ts and sent as the director
// starts the entry (director.ts): docking, a broadside per weapon kind (or a ram), the wreck (never inside
// a wipe). The launch's are its bed's (setPieceBeds.ts). It reads only the entry's view, so a Starship R97
// hides sounds nothing (R202), nor does a zero-length entry; cues.ts drops a row's sound only for events
// these replaced, so one voiced without them (Reduce Motion, a flush, a wipe) keeps its swing or sting.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { FX_LUNGE_CONTACT_AT } from "../fx/constants.ts";
import {
  STARSHIP_WRECK,
  broadsideFireMs,
  starshipBroadside,
  starshipFuseLandMs,
  starshipUnitOf,
  type BroadsideFire,
} from "../fx/starship.ts";
import type { AnimationEntry } from "../game/animations.ts";
import type { StarshipFuse } from "../game/runs.ts";
import type { SfxId, SoundCue } from "./types.ts";

/** R3334002: the sound of each way a mounted weapon fires. */
export const BROADSIDE_SOUNDS: { readonly [F in BroadsideFire]: SfxId } = {
  beam: "starshipBeam",
  repeater: "starshipRepeater",
  cannon: "starshipCannon",
  flak: "starshipFlak",
  launcher: "starshipLauncher",
};

/** An entry's Starship `cues` and the events whose row sound they replace (`standsFor`, cues.ts `starshipSounded`). */
export type StarshipSounds = { cues: readonly SoundCue[]; standsFor: readonly GameEvent[] };

const SILENT: StarshipSounds = { cues: [], standsFor: [] };

/** R3334000: a clank and weld as each piece docks, `amount` the pieces the ship holds once it has. */
function dockCues(fuse: StarshipFuse, D: number): SoundCue[] {
  if (fuse.anchor === null) return [];
  const n = fuse.pieces.length;
  return fuse.pieces.map((_, k) => ({ kind: "sfx", id: "starshipDock", params: { amount: fuse.count - n + k + 1 }, delayMs: starshipFuseLandMs(k, n, D) }));
}

/** R3334002: each weapon kind as its first gun fires; unarmed, the ram at contact. */
function broadsideCues(event: Extract<GameEvent, { type: "attackDeclared" }>, view: PlayerView, D: number): SoundCue[] {
  const guns = starshipBroadside(view, event.attackerId);
  if (guns === null) return [];
  if (guns.length === 0) return [{ kind: "sfx", id: "starshipRam", delayMs: Math.round(FX_LUNGE_CONTACT_AT * D) }];
  const heard = new Set<BroadsideFire>();
  const cues: SoundCue[] = [];
  guns.forEach((gun, j) => {
    const fire = gun.weapon.fire;
    if (heard.has(fire)) return;
    heard.add(fire);
    cues.push({ kind: "sfx", id: BROADSIDE_SOUNDS[fire], delayMs: broadsideFireMs(j, guns.length, D) });
  });
  return cues;
}

/** R3334003: the groan as a destroyed Starship's hull breaks, once for the entry; none inside a wipe. */
function wreckSounds(entry: AnimationEntry, view: PlayerView, D: number): StarshipSounds {
  if (entry.wipe !== undefined) return SILENT;
  const wrecked = entry.events.filter((event) => event.type === "destroyed" && starshipUnitOf(view, event.instanceId) !== null);
  return wrecked.length === 0 ? SILENT : { cues: [{ kind: "sfx", id: "starshipWreck", delayMs: Math.round(STARSHIP_WRECK.breakAt * D) }], standsFor: wrecked };
}

/** R3334000–R3334003: the Starship's sounds for `entry` as `view` shows it; none for a launch, a hidden ship or zero length. */
export function starshipSounds(entry: AnimationEntry, view: PlayerView): StarshipSounds {
  const D = entry.durationMs;
  if (!(D > 0)) return SILENT;
  if (entry.fuse !== undefined) return { cues: dockCues(entry.fuse, D), standsFor: [] };
  if (entry.launch !== undefined) return SILENT;
  const first = entry.events[0];
  // Stryker disable next-line OptionalChaining: every entry holds an event; the ?. is for noUncheckedIndexedAccess
  if (first?.type === "attackDeclared") {
    const cues = broadsideCues(first, view, D);
    return cues.length === 0 ? SILENT : { cues, standsFor: [first] };
  }
  return wreckSounds(entry, view, D);
}
