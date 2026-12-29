// R9997000: Classic's Glitch (`classic-t-glitch`), a Mythic Spell token's signature: bespoke "glitchOut", a cast of its
// own in place of the shared Mythic rays (R3389000). The card has no text, so the cast is the whole of it: as it is
// played (its own `cardPlayed`), static tears out of its caster's hero, a violet crack splits the air there, two rings
// stutter out one after the other and the pixels fall into the graveyard. It keeps a Spell's shorter budget
// (SIGNATURE_SPELL_SHARE).

import { animTestid } from "../../../game/animations.ts";
import { sideOf } from "../../../game/contract.ts";
import { shakeCues, tid } from "../../build.ts";
import type { FxPalette } from "../../flavors.ts";
import { motifBurst, motifRing, timesOf } from "../../motifs/build.ts";
import { heroOf, ownWindow, SIGNATURE_TRAUMA, type CardRecipe } from "../recipe.ts";
import { flourishSpec, type FlourishFixture } from "./flourish.ts";

/** The look its static is drawn in. */
const PALETTE: FxPalette = "Tech/glitch";

/** Every particle count it throws, at scale 1 (rule 9). */
const TUNING = {
  tear: { count: 10, power: 1.3 },
  pixels: { count: 6, power: 0.8 },
} as const;

/** Glitch tears the air at its caster's hero into static. */
export const glitchOut: CardRecipe = (event, p, play) => {
  if (event.type !== "cardPlayed" || event.instanceId !== play.instanceId || !ownWindow(p, play)) return null;
  const spec = flourishSpec(PALETTE, play, p.view, p.env);
  if (!(p.D > 0) || !(spec.scale > 0)) return null;
  const t = timesOf(p.D);
  const hero = heroOf(p.view, play);
  const grave = tid(animTestid.graveyard(sideOf(p.view, play.player)));
  return {
    cues: [
      motifBurst(spec, hero, "area", t.G, TUNING.tear, "spark"),
      { kind: "fracture", at: hero, delayMs: t.G, durationMs: p.D - t.G },
      motifRing(spec, p.D, hero, t.G),
      motifRing(spec, p.D, hero, t.T),
      motifBurst(spec, grave, "point", t.T, TUNING.pixels, "sparkle"),
      ...shakeCues(p.env.intensity, SIGNATURE_TRAUMA.glitchOut, t.G),
    ],
    row: "keep",
  };
};

/** The gallery's Glitch: it has no text, so its play holds nothing but its cast. */
export const glitchOutFixture: FlourishFixture = () => [];
