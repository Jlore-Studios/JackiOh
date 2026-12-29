// R3389000 (#3389): each signature's bed, `sfx.ts` recipes laid across its card's entrance entry, sent as
// it starts (director.ts), like a set piece's (R2800000), beside its sting (R3332002). Keys only on the
// entry's `entrance`, a card the seat reads (R202). At most SIGNATURE_BED_MAX_STEPS, inside SFX_MAX_VOICES.

import type { AnimationEntry } from "../game/animations.ts";
import type { SfxId, SfxParams, SoundCue } from "./types.ts";

/** One sound of a signature's bed: its recipe, its params and when it plays, as a share of the entry. */
export type SignatureBedStep = { id: SfxId; at: number; params?: SfxParams };

/** R3389000: the most sounds a signature's bed lays. */
export const SIGNATURE_BED_MAX_STEPS = 4;

/** R3389000: every signature's bed, by its card's id. */
export const SIGNATURE_BEDS: Readonly<Record<string, readonly SignatureBedStep[]>> = {
  // Palantir: a glassy hum as the orb opens, then a shutter's click.
  "classic-004": [
    { id: "radiant", at: 0 },
    { id: "lock", at: 0.6 },
  ],
  // InfiniScepter: a crystal chime as it plants, a rising ring as its locket opens.
  "classic-007": [
    { id: "radiant", at: 0.1 },
    { id: "upgrade", at: 0.6 },
  ],
  // Income Tax: the strongbox slams, coins clatter, the quill scratches.
  "classic-009": [
    { id: "lock", at: 0 },
    { id: "goldBurst", at: 0.3 },
    { id: "steal", at: 0.6 },
  ],
  // Second Wind: a rushing gust, sand blown off, a long sigh of wind.
  "classic-028": [
    { id: "whoosh", at: 0 },
    { id: "sand", at: 0.5 },
    { id: "drain", at: 0.8 },
  ],
  // Joro: a silk zip, a boing as it lands, a cheeky chuckle.
  "classic-033": [
    { id: "whoosh", at: 0 },
    { id: "summon", at: 0.6 },
    { id: "emoteLaugh", at: 0.85 },
  ],
  // Back from the GY: a thunder rumble, the earth cracking, a chorus of groans.
  "classic-044": [
    { id: "impact", at: 0 },
    { id: "crumble", at: 0.3 },
    { id: "death", at: 0.7 },
  ],
  // Nature Titan: a deep wooden groan, a stone thud, the heal's birdsong.
  "classic-045": [
    { id: "tapWood", at: 0 },
    { id: "summon", at: 0.6, params: { slamTier: "huge" } },
    { id: "heal", at: 0.85 },
  ],
  // Spell Tyrant: a commanding horn blast, then a whoosh as it rises.
  "classic-056": [
    { id: "horn", at: 0 },
    { id: "whoosh", at: 0.6 },
  ],
  // BOOM! Big Max: the fuse hisses, a huge boom, rubble rains.
  "classic-080": [
    { id: "fuse", at: 0 },
    { id: "overkill", at: 0.6 },
    { id: "crumble", at: 0.8 },
  ],
  // King Wagtoggle: a hearty laugh, a handshake slap, a riffle.
  "classic-085": [
    { id: "emoteLaugh", at: 0 },
    { id: "give", at: 0.4 },
    { id: "riffle", at: 0.7 },
  ],
  // In Too Deep: a deep water rumble, the rush down the shaft, a far bell.
  "classic-090": [
    { id: "drain", at: 0 },
    { id: "whoosh", at: 0.4 },
    { id: "notify", at: 0.9 },
  ],
  // Glitch (R9997000): a stuttering drop, the screen tearing, a crumble of pixels.
  "classic-t-glitch": [
    { id: "glitchDrop", at: 0 },
    { id: "cursorTear", at: 0.35 },
    { id: "crumble", at: 0.7 },
  ],
};

/** R3389000: the bed of the signature `entry` makes its entrance in; none otherwise. */
export function signatureBed(entry: Pick<AnimationEntry, "entrance" | "durationMs">): SoundCue[] {
  const defId = entry.entrance?.defId;
  const bed = defId === undefined ? undefined : SIGNATURE_BEDS[defId];
  if (bed === undefined) return [];
  return bed.map((step) => ({
    kind: "sfx",
    id: step.id,
    ...(step.params === undefined ? {} : { params: { ...step.params } }),
    delayMs: Math.round(step.at * entry.durationMs),
  }));
}
