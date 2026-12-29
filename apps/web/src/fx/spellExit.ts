// R10184000 (issue #10184): a Spell played from the hand leaves it in its own way, its outline drawn, filled with light and
// burst into motes of its flavor's colors, so its effect (the entries after its `cardPlayed`) reads as coming out of the
// card. The exit is inside the `cardPlayed` entry and paces nothing (R200): the burst is at FX_SPELL_BURST_AT of the
// entry's own motion, after a set piece's hold (R2785000). Pure, like `cues.ts`, which plans its cues; `stage.ts` asks the
// same question to hide the card at the burst. R202: a card the viewer cannot read, or one set face-down, is never an exit.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { animTestid, targetFor, type AnimationEntry } from "../game/animations.ts";
import { isFaceDownSet } from "../game/entrance.ts";
import { frac, ringCue, tid, tunedBurst } from "./build.ts";
import { FX_SPELL_BURST_AT } from "./constants.ts";
import { flavorLookOf } from "./flavorSource.ts";
import type { FlavorLook } from "./flavors.ts";
import { lookOf } from "./looks.ts";
import type { FxCue, FxPlanEnv } from "./types.ts";

/** The burst's and the accent's base particle counts and power (rule 9): the card's own, or a card-sized one at a hand of backs. */
const SPELL_EXIT_TUNING = {
  card: { count: 32, power: 1.2 },
  hand: { count: 18, power: 0.9 },
  accent: { count: 14, power: 0.9 },
} as const;

type CardPlayed = Extract<GameEvent, { type: "cardPlayed" }>;

export type SpellExit = {
  /** The hand card (the viewer's own), or the other seat's hand region. */
  testid: string;
  form: "card" | "hand";
  look: FlavorLook;
  /** When the exit starts (a set piece's hold is over) and when it bursts, ms into the entry. */
  startMs: number;
  burstMs: number;
};

/**
 * The exit `event` plays in `entry`, or null: only a Spell (never a Field Spell) played out of a hand and read by this seat.
 * A card set face-down (a Cloaked Spell too, R227), a card another card cast (in its play, or by a Death, an Activate, a Trap or any
 * other hook, which `entry.cast` does not mark: `paidPlay`), a cast on draw or from a deck (R502,
 * R3920001) and a play from the graveyard (B5 E11) did not leave a hand, so they keep today's cues.
 */
export function spellExitOf(entry: AnimationEntry, event: GameEvent, view: PlayerView, env: FxPlanEnv): SpellExit | null {
  if (event.type !== "cardPlayed" || entry.cast !== undefined || !leftAHand(event, env)) return null;
  if (env.card(event.defId)?.type !== "Spell") return null;
  const look = flavorLookOf(event.defId, event.instanceId, view);
  const at = targetFor(event, view);
  if (look === null || at === null) return null;
  const hand = at === animTestid.hand("opponent");
  if (!hand && !at.startsWith("hand-card-")) return null;
  const startMs = entry.setPiece?.holdMs ?? 0;
  const burstMs = startMs + frac(FX_SPELL_BURST_AT, entry.durationMs - startMs);
  return { testid: at, form: hand ? "hand" : "card", look, startMs, burstMs };
}

function leftAHand(event: CardPlayed, env: FxPlanEnv): boolean {
  // A cast costs 0 (R70), so only a 0-cost play needs its payment looked up.
  const played = event.costPaid > 0 || env.memory.paidPlay(event);
  return played && !isFaceDownSet(event) && event.from === undefined && event.onDraw !== true && !env.memory.castOnDraw(event);
}

/** The exit's cues: the outline and fill over the card until the burst, then the burst (and its family's accent, and a ring on the card). */
export function spellExitCues(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  const cues: FxCue[] = [];
  for (const event of entry.events) {
    const exit = spellExitOf(entry, event, view, env);
    if (exit === null || event.type !== "cardPlayed") continue;
    const at = tid(exit.testid);
    const [core, rim, glow] = exit.look.colors;
    cues.push({
      kind: "spellExit",
      at,
      form: exit.form,
      tint: { core, rim, glow: glow ?? rim },
      delayMs: exit.startMs,
      durationMs: exit.burstMs - exit.startMs,
    });
    const spread = exit.form === "card" ? "area" : "point";
    cues.push({ ...tunedBurst(env.intensity, exit.look.particle, at, spread, exit.burstMs, SPELL_EXIT_TUNING[exit.form]), colors: exit.look.colors });
    const family = lookOf(env.card(event.defId));
    if (family !== undefined) {
      const accentSpread = exit.form === "card" ? "ring" : "point";
      cues.push(tunedBurst(env.intensity, family.preset, at, accentSpread, exit.burstMs, SPELL_EXIT_TUNING.accent));
    }
    if (exit.form === "card") cues.push(ringCue(entry.durationMs, exit.look.particle, at, exit.burstMs));
  }
  return cues;
}
