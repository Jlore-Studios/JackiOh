// R9663171: Vainglorious+ #21 Go Big or Go Home (`vaingloriousplus-021`, bespoke "jackpotFlips"), its signature.
// Cast: a coin spins up over its caster's hero (`coinSpin`, as Mid Loser's does). Text: each flip (`rolled`) is
// one step of the streak, read from the flips this play has rolled so far: heads throws a gold burst at the
// hero and a ring at the board's centre, both growing with the streak; tails, the streak goes up in gray smoke.
// The JACKPOT_HEADS-th heads is the jackpot: rays over the board, three gold bursts across it in turn, a rain of
// coins onto the hero and the shake of a Mythic's landing. The flip's own panel (the roll row) still plays.
// R202: a flip is public on both seats, and no cue names a card.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { ROLL_HEADS } from "@jackioh/engine/config";

import { frac, raysCue, ringCue, shakeCues, tunedBurst, viewportCenter } from "../../build.ts";
import { FX_LEGENDARY_TRAUMA } from "../../constants.ts";
import { FLAVOR_LOOKS } from "../../flavors.ts";
import { isHeads, keptFace } from "../../rolls.ts";
import type { FxAnchor, FxCue } from "../../types.ts";
import { coinSpin } from "../classicplus/midLoser.ts";
import { heroOf, type CardRecipe } from "../recipe.ts";

/** The heads in a row that pay the last prize, the card's own 8. */
export const JACKPOT_HEADS = 8;

/** Every particle count the streak throws, at intensity "normal" (rule 9). */
const TUNING = {
  /** One heads: this many particles, and HEADS_STEP more for each heads before it. */
  heads: { count: 8, power: 0.7 },
  bust: { count: 16, power: 0.6 },
  jackpot: { count: 30, power: 1.4 },
} as const;
const HEADS_STEP = 4;
/** From this many heads the centre rings too: the Terminus prizes, which exile the card. */
const HIGH_ROLL_HEADS = 6;

const LOOK = FLAVOR_LOOKS.Chaos;
const GOLD_COLORS = ["#fff4c2", "#ffd54a", "#c98a12"] as const;
const GRAY_COLORS = ["#e6e6e6", "#9a9a9a", "#5a5a5a"] as const;

const LAND_AT = 0.55;
/** The jackpot's three bursts: where across the board, and when. */
const JACKPOT_BURSTS: readonly { x: number; at: number }[] = [
  { x: 0.3, at: 0.6 },
  { x: 0.7, at: 0.7 },
  { x: 0.5, at: 0.8 },
];
/** The coins that rain onto the hero, one after another. */
const JACKPOT_COINS = [0.4, 0.5, 0.6] as const;

/** The heads in a row once `event` lands: the play's flips before it were all heads, or it would have ended. */
function streakOf(event: Extract<GameEvent, { type: "rolled" }>, rolledSoFar: number): { heads: number; bust: boolean } {
  const kept = event.rolls.map(keptFace);
  const heads = kept.filter(isHeads).length;
  return { heads: Math.max(0, rolledSoFar - 1) + heads, bust: heads < kept.length };
}

export const jackpotFlips: CardRecipe = (event, p, play) => {
  if (play.hook !== undefined) return null;
  const { D } = p;
  const i = p.env.intensity;
  const hero = heroOf(p.view, play);
  if (event.type === "cardPlayed") {
    if (event.instanceId !== play.instanceId) return null;
    return { cues: coinSpin(D, i, hero, 0), row: "keep" };
  }
  if (event.type !== "rolled" || event.kind !== "coin") return null;
  const { heads, bust } = streakOf(event, play.seen.rolled ?? 1);
  const land = frac(LAND_AT, D);
  if (bust) {
    return { cues: [{ ...tunedBurst(i, "smoke", hero, "area", land, TUNING.bust), colors: GRAY_COLORS }], row: "keep" };
  }
  const count = TUNING.heads.count + HEADS_STEP * (heads - 1);
  const cues: FxCue[] = [
    { ...tunedBurst(i, "gold", hero, "point", land, { ...TUNING.heads, count }), colors: GOLD_COLORS },
    ringCue(D, "gold", hero, land),
  ];
  if (heads >= HIGH_ROLL_HEADS) cues.push(ringCue(D, "gold", viewportCenter(), land));
  if (heads >= JACKPOT_HEADS) {
    cues.push(raysCue(D, "legendary", viewportCenter(), land));
    for (const { x, at } of JACKPOT_BURSTS) {
      const spot: FxAnchor = { kind: "viewport", at: { x, y: 0.5 } };
      cues.push({ ...tunedBurst(i, "gold", spot, "ring", frac(at, D), TUNING.jackpot), colors: [...GOLD_COLORS, ...LOOK.colors] });
    }
    for (const at of JACKPOT_COINS) cues.push(...coinSpin(D, i, hero, frac(at, D)));
    cues.push(...shakeCues(i, FX_LEGENDARY_TRAUMA, land));
  }
  return { cues, row: "keep" };
};

/** The gallery's streak: JACKPOT_HEADS flips, every one heads. */
export function jackpotFlipsFixture(_view: PlayerView, instanceId: string, player: PlayerId): GameEvent[] {
  return Array.from({ length: JACKPOT_HEADS }, () => ({
    type: "rolled" as const,
    player,
    instanceId,
    defId: "vaingloriousplus-021",
    kind: "coin" as const,
    sides: 2,
    rolls: [{ faces: [ROLL_HEADS], kept: 0 }],
  }));
}
