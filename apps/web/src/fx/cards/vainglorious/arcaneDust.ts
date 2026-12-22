// R8566014: Vainglorious #200 In Pursuit of Arcane Dust (`vainglorious-200`, bespoke "dustRoulette"). Cast: a
// small arcane conjure at its caster's hero. Text: each Disenchant it answers with a Spell (its Whenever, or its
// quest reward's Activate) casts a random Spell (`cardAnnounced`, while the card's own hook resolves), and, as
// Classic+ Jogg's Box's roulette does, a sigil of dust spins up at the board's centre (a ring and an arcane
// burst) and launches at the opponent's side (a bolt), the cast card then shown by its own rows.
// R202: no cue names a card; the sigil is a bolt, never the random spell's face.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";

import { sideOf, testid } from "../../../game/contract.ts";
import { frac, ringCue, tid, tunedBurst } from "../../build.ts";
import { FLAVOR_LOOKS } from "../../flavors.ts";
import { motifShot, otherSide } from "../../motifs/build.ts";
import type { FxAnchor, FxCue } from "../../types.ts";
import { heroOf, type CardRecipe } from "../recipe.ts";

/** Every particle count the dust throws, at intensity "normal" (rule 9). */
const TUNING = {
  conjure: { count: 10, power: 0.7 },
  sigil: { count: 12, power: 0.8 },
  launch: { count: 8, power: 0.7 },
} as const;

const CENTER: FxAnchor = { kind: "viewport", at: { x: 0.5, y: 0.5 } };
const CONJURE_AT = 0;
const SIGIL_AT = 0.05;
const LAUNCH_AT = 0.2;
const LAUNCH_LAND_AT = 0.45;
const DUST_LOOK = FLAVOR_LOOKS.Nerd;

/** VG #200: a conjure on its cast; the roulette sigil on each random Spell its hooks cast. */
export const dustRoulette: CardRecipe = (event, p, play) => {
  const i = p.env.intensity;
  if (play.hook === undefined) {
    if (event.type !== "cardPlayed" || event.instanceId !== play.instanceId) return null;
    const hero = heroOf(p.view, play);
    const cues: FxCue[] = [
      ringCue(p.D, "arcane", hero, frac(CONJURE_AT, p.D)),
      { ...tunedBurst(i, "arcane", hero, "area", frac(CONJURE_AT, p.D), TUNING.conjure), colors: DUST_LOOK.colors },
    ];
    return { cues, row: "keep" };
  }
  if (event.type !== "cardAnnounced") return null;
  const foe = tid(testid.hero(otherSide(sideOf(p.view, event.player))));
  const cues: FxCue[] = [
    ringCue(p.D, "arcane", CENTER, frac(SIGIL_AT, p.D)),
    { ...tunedBurst(i, "sparkle", CENTER, "ring", frac(SIGIL_AT, p.D), TUNING.sigil), colors: DUST_LOOK.colors },
    motifShot({ look: DUST_LOOK, scale: i, row: "keep" }, "bolt", CENTER, foe, frac(LAUNCH_AT, p.D), frac(LAUNCH_LAND_AT - LAUNCH_AT, p.D)),
    { ...tunedBurst(i, "arcane", foe, "point", frac(LAUNCH_LAND_AT, p.D), TUNING.launch), colors: DUST_LOOK.colors },
  ];
  return { cues, row: "keep" };
};

/** The gallery's Dust: one Disenchant answered by a random (1) Cost Spell, announced, whose cast then plays. */
export function dustRouletteFixture(_view: PlayerView, _instanceId: string, player: PlayerId): GameEvent[] {
  return [{ type: "cardAnnounced", player, instanceId: "fx-dust-cast", defId: "core-005", cardType: "Spell", costPaid: 0, targets: [] }];
}
