// R3407000: Stinkyscape #110 iKwzki (`stinkyscape-110`, a Mythic Unit): entrance "ikwzkiClutch", bespoke
// "duoBond" (duoBond.ts), tile aura "duohalo" in Tech, takeover "ikwzki" (takeover.ts draws his own art,
// a cracked gamer hunched in his chair before a glowing monitor, headset on, RGB strip lit).
//
// - Entrance (after the takeover's hold): he queues up, a prismatic glow on his zone, and the screens come
//   alive: a prismatic mote burst at each corner of the board, each corner's Tech beam locking onto his zone
//   to land at the slam, where the clutch's mythic rays rise over his zone, a prismatic and a circuit ring
//   spread, a burst of motes settles and the board shakes a little.
// - His Cry and its bloom are duoBond.ts's: the party link to the permanent he Duos with and the knot of
//   motes there (`marked`), and the knot blooming as it turns Radiant (`radiantSet`).
//
// Moved from the issue's concept: the queue-up is a glow on his zone (no figure draws a controller); the
// tile's slow RGB glow is the aura (`duohalo`, its table entry), not a cue here.
//
// R202: it anchors on his zone and the board alone and names no card. Each beat starts inside its entry and
// ends within FX_MAX_TAIL_MS of it (R200).

import { testid } from "../../../game/contract.ts";
import { raysCue, ringCue, shakeCues, tid } from "../../build.ts";
import { FX_SLAM_AT } from "../../constants.ts";
import { motifBurst, motifShot, type CueSpec } from "../../motifs/build.ts";
import type { FxPoint } from "../../types.ts";
import { ENTRANCE_TRAUMA, type Entrance, type EntrancePlan } from "../recipe.ts";
import { entranceSpec, entranceTimes } from "./signature.ts";

/** His palettes: Tech's cyan screen glow, and Chaos's RGB (magenta, cyan, yellow) thrown as motes. */
const CYAN = "Tech";
const RGB = "Chaos";
/** The clutch's ring, RGB under the circuit one that follows it. */
const CLUTCH_RING = "prismatic";
/** The rays at the slam: a Mythic's own. */
const CLUTCH_RAYS = "mythic";

/** Every particle count his entrance throws at scale 1 (rule 9). */
const TUNING = {
  offer: { count: 10, power: 0.5 },
  corner: { count: 6, power: 0.5 },
  settle: { count: 18, power: 0.8 },
} as const;

/** His entrance's moments as fractions of its motion after the hold (the cyan ring `ringStep` after the slam). */
const TIMING = { offerAt: 0, cornerAt: 0, foldAt: 0.1, ringStep: 0.08 } as const;

/** The board's corners, where the scene folds in from. */
const CORNERS: readonly FxPoint[] = [
  { x: 0.08, y: 0.12 },
  { x: 0.92, y: 0.12 },
  { x: 0.08, y: 0.88 },
  { x: 0.92, y: 0.88 },
];

/** RGB motes: Chaos's colors thrown as Tech's circuit. */
function rgbSpec(p: EntrancePlan): CueSpec {
  const spec = entranceSpec(p, RGB);
  return { ...spec, look: { ...spec.look, particle: entranceSpec(p, CYAN).look.particle } };
}

export const ikwzkiClutch: Entrance = (p) => {
  const cyan = entranceSpec(p, CYAN);
  const rgb = rgbSpec(p);
  const { at, slam } = entranceTimes(p);
  const T = TIMING;
  const zone = tid(p.tgt);
  const fold = at(T.foldAt);
  return [
    motifBurst(rgb, zone, "point", at(T.offerAt), TUNING.offer),
    ...CORNERS.map((corner) => motifBurst(rgb, tid(testid.board, corner), "point", at(T.cornerAt), TUNING.corner)),
    ...CORNERS.map((corner) => motifShot(cyan, "beam", tid(testid.board, corner), zone, fold, Math.max(0, slam - fold))),
    raysCue(p.D, CLUTCH_RAYS, zone, slam),
    ringCue(p.D, CLUTCH_RING, zone, slam),
    ringCue(p.D, cyan.look.particle, zone, at(FX_SLAM_AT + T.ringStep)),
    motifBurst(rgb, zone, "area", slam, TUNING.settle),
    ...shakeCues(p.intensity, ENTRANCE_TRAUMA.ikwzkiClutch, slam),
  ];
};
