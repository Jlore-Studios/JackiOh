// R2800000: each board clear's set-piece bed (R2801000: and a Starship launch's), #2785: `sfx.ts` recipes
// laid across the hold, sent as the held entry starts (director.ts); the wipe sounds once after the hold.
// R3338000: a Terminus bed opens with an `organ` chord in its own key (R1883000), lays its moment's
// recipes and ends in a Mythic's `entrance`. It reads only the entry's set piece, keyed on a definition the
// seat reads (R202); no hold, no bed. R3334001: a launch's bed is the ignition and roar (sfx.ts).

import { STARSHIP_SET_PIECE, type AnimationEntry } from "../game/animations.ts";
import { FX_STARSHIP_LAND_AT } from "../fx/constants.ts";
import { isSetPieceKey, type SetPieceKey } from "../fx/setPieceKeys.ts";
import { STARSHIP_CINEMATIC } from "../fx/starship.ts";
import type { SfxId, SfxParams, SoundCue } from "./types.ts";

/** One sound of a bed, at a fraction of the hold or, `after`, of the motion that follows (R2801000). */
export type SetPieceBedStep = { id: SfxId; at: number; params?: SfxParams; after?: true };

/** R3338000: a Terminus bed's first step, its own organ chord (`amount`, sfx.ts ORGAN_ROOTS_HZ), at once. */
const organ = (amount: number): SetPieceBedStep => ({ id: "organ", at: 0, params: { amount } });

/** R3338000: a Terminus bed's last step, a Mythic's sting and its choir as the hold ends. */
const MYTHIC_CHOIR: SetPieceBedStep = { id: "entrance", at: 1, params: { mythic: true } };

/** R2800000: every set piece's bed; a missing one fails `typecheck`. */
export const SET_PIECE_BEDS: { readonly [K in SetPieceKey]: readonly SetPieceBedStep[] } = {
  // The Nether opens with a rush of air, drains the board into the vortex, and swallows it.
  nether: [
    { id: "whoosh", at: 0 },
    { id: "drain", at: 0.4 },
    { id: "death", at: 1 },
  ],
  // The Void's fold: its organ, the light drains, it folds in, and the Void stands alone in a Mythic's sting.
  voidFold: [
    organ(1),
    { id: "drain", at: 0 },
    { id: "whoosh", at: 0.5 },
    MYTHIC_CHOIR,
  ],
  // Every other board clear: the rush, the drain and a puff as the board empties.
  vortex: [
    { id: "whoosh", at: 0 },
    { id: "drain", at: 0.5 },
    { id: "poof", at: 1 },
  ],
  // R3338000: Olivian Expanse: the rift tears, seven stars glint, one is drawn out.
  terminusRift: [
    organ(2),
    { id: "whoosh", at: 0.2 },
    { id: "radiant", at: 0.5 },
    { id: "draw", at: 0.9 },
    MYTHIC_CHOIR,
  ],
  // Farewell: the light drains, each card it takes lifts softly into the lamp, and a puff of smoke.
  farewell: [
    organ(3),
    { id: "drain", at: 0.2 },
    { id: "brand", at: 0.5, params: { release: true } },
    { id: "poof", at: 0.85 },
    MYTHIC_CHOIR,
  ],
  // KY's Last Exam: the chalk scrawls down the slate and back, and the slate cracks under the stamp.
  lastExam: [
    organ(4),
    { id: "attack", at: 0.2 },
    { id: "draw", at: 0.45 },
    { id: "crumble", at: 0.85 },
    MYTHIC_CHOIR,
  ],
  // Event Horizon: a clock tick per turn banner, the second lower and longer, then a rush.
  eventHorizon: [
    organ(5),
    { id: "clockTick", at: 0.15, params: { amount: 5 } },
    { id: "clockTick", at: 0.55, params: { amount: 1 } },
    { id: "whoosh", at: 0.8 },
    MYTHIC_CHOIR,
  ],
  // Last Word: frost glints across the board, then cracks and shatters at its caster's hero.
  lastWord: [
    organ(6),
    { id: "radiant", at: 0.1 },
    { id: "shieldShatter", at: 0.5 },
    MYTHIC_CHOIR,
  ],
  // 1v1 Final Destination: chains clank and lock on the lanes, and the heroes' life drains to its mark.
  finalDestination: [
    organ(7),
    { id: "armorClank", at: 0.25 },
    { id: "lock", at: 0.5 },
    { id: "drain", at: 0.7 },
    MYTHIC_CHOIR,
  ],
  // The Big Crunch: everything is pulled into one point, and it implodes.
  bigCrunch: [
    organ(8),
    { id: "fuse", at: 0.3 },
    { id: "overkill", at: 0.8 },
    MYTHIC_CHOIR,
  ],
  // Dice of Doom: the d100 rattles in, Call to Chaos's roll with no ding, and lands heavily as it stops.
  diceOfDoom: [
    organ(9),
    { id: "chaosRoll", at: 0, params: { amount: 0 } },
    { id: "summon", at: 0.5, params: { slamTier: "large" } },
    MYTHIC_CHOIR,
  ],
};

/** R2801000, R3334001: a Starship launch's bed: ignition, roar, and a thud after the hold; `entrance` at liftoff. */
export const STARSHIP_LAUNCH_BED: readonly SetPieceBedStep[] = [
  { id: "starshipIgnite", at: STARSHIP_CINEMATIC.enginesFrom },
  { id: "starshipRoar", at: STARSHIP_CINEMATIC.climbAt },
  { id: "summon", at: FX_STARSHIP_LAND_AT, after: true, params: { slamTier: "huge" } },
];

function bedOf(key: string): readonly SetPieceBedStep[] {
  if (key === STARSHIP_SET_PIECE) return STARSHIP_LAUNCH_BED;
  return isSetPieceKey(key) ? SET_PIECE_BEDS[key] : [];
}

/** R2800000: an entry's held set-piece bed (R2801000's `after` steps included); none for other entries. */
export function setPieceBed(entry: Pick<AnimationEntry, "setPiece"> & Partial<Pick<AnimationEntry, "durationMs">>): SoundCue[] {
  const setPiece = entry.setPiece;
  if (setPiece === undefined) return [];
  const holdMs = setPiece.holdMs;
  const motionMs = Math.max(0, (entry.durationMs ?? holdMs) - holdMs);
  return bedOf(setPiece.key).map((step) => ({
    kind: "sfx",
    id: step.id,
    ...(step.params === undefined ? {} : { params: { ...step.params } }),
    delayMs: Math.round(step.after === true ? holdMs + step.at * motionMs : step.at * holdMs),
  }));
}
