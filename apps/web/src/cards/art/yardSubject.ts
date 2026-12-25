// #9112: what the first load reads of the Training Grounds painter (traininggrounds.ts) without drawing:
// whose art an id draws, the Core card a Legacy card wears and the family and kind a name picks. The painter
// loads with the scene data (sceneData.ts), so this module never imports it; it re-exports what it held.

import type { CardType, Tag } from "@jackioh/shared";

export const TRAINING_GROUNDS_PREFIX = "traininggrounds-";

/**
 * The Legacy cards, the snapshots of docs/training-grounds-set.md TG2: each draws its Core card's
 * subject in the yard, with a touch of its own (`legacySvg`, R2724000), so the picture, the
 * `Legacy:` name and the tag set it apart (R503, R2511000).
 */
export const SNAPSHOT_ART: Readonly<Record<string, string>> = {
  "traininggrounds-041": "core-002",
  "traininggrounds-042": "core-005",
  "traininggrounds-043": "core-008",
  "traininggrounds-044": "core-012",
  "traininggrounds-045": "core-014",
  "traininggrounds-046": "core-016",
  "traininggrounds-047": "core-019",
  "traininggrounds-048": "core-013",
  "traininggrounds-049": "core-023",
  "traininggrounds-050": "core-026",
  "traininggrounds-051": "core-043",
  "traininggrounds-052": "core-049",
  "traininggrounds-053": "core-061",
  "traininggrounds-054": "core-066",
  "traininggrounds-055": "core-072",
  "traininggrounds-056": "core-089",
  "traininggrounds-057": "core-039",
  "traininggrounds-058": "core-044",
  "traininggrounds-059": "core-047",
  "traininggrounds-060": "core-058",
};

/** R2511000: what a Legacy card's name holds before its Core card's. */
export const LEGACY_PREFIX = /^Legacy: /;

/** The Core card whose picture a Legacy card wears, or null for any other id. */
export function snapshotArtOf(defId: string): string | null {
  return Object.hasOwn(SNAPSHOT_ART, defId) ? (SNAPSHOT_ART[defId] ?? null) : null;
}

/** Whether an id draws the set's own art: the held set's entries and its token, not its snapshots. */
export function isTrainingGroundsArt(defId: string): boolean {
  return defId.startsWith(TRAINING_GROUNDS_PREFIX) && snapshotArtOf(defId) === null;
}

// The families

export type YardFamily =
  | "dummy" | "ogre" | "knife" | "totem" | "felinor" | "rune" | "poster" | "golem" | "chaos" | "sky"
  | "seance" | "bean" | "gate" | "recruit" | "target";

export type YardSubject = { family: YardFamily; kind: string };

/** First match wins: a name's word and the family and kind it draws. */
const NAME_WORDS: readonly (readonly [string, YardFamily, string])[] = [
  ["golem", "golem", "golem"],
  ["dummy", "dummy", "dummy"],
  ["boulder", "ogre", "boulder"],
  ["clobber", "ogre", "club"],
  ["ravager", "ogre", "ravager"],
  ["goliath", "ogre", "goliath"],
  ["fan of knives", "knife", "fan"],
  ["knife", "knife", "juggler"],
  ["totem", "totem", "flame"],
  ["celestial", "sky", "both"],
  ["sun", "sky", "sun"],
  ["moon", "sky", "moon"],
  ["seance", "seance", "seance"],
  ["jelly bean", "bean", "bean"],
  ["floodgate", "gate", "gate"],
];

/** A Felinor's detail, by the word its name holds. */
const FELINOR_WORDS: readonly (readonly [string, string])[] = [
  ["flaming", "flaming"],
  ["right-hand", "paw"],
  ["quadrupling", "four"],
  ["guerilla", "guerilla"],
];

/** A Field Spell's poster, by the word its name holds. */
const POSTER_WORDS: readonly (readonly [string, string])[] = [
  ["ration", "rations"],
  ["level", "level"],
  ["recruit", "recruit"],
  ["corpse", "recycle"],
];

/** A recruit's detail, by the word its name holds. */
const RECRUIT_WORDS: readonly (readonly [string, string])[] = [
  ["spikey", "spiky"],
  ["trainer", "trainer"],
  ["leader", "leader"],
  ["protector", "protector"],
  ["tutorial", "master"],
  ["trigor", "three"],
  ["occidental", "west"],
  ["easterner", "east"],
];

function wordIn(lower: string, table: readonly (readonly [string, string])[], fallback: string): string {
  return table.find(([word]) => lower.includes(word))?.[1] ?? fallback;
}

export function yardSubject(_defId: string, name: string | undefined, tags: readonly Tag[], type: CardType): YardSubject {
  const lower = (name ?? "").toLowerCase();
  if (tags.includes("Call to Chaos")) return { family: "chaos", kind: "die" };
  if (tags.includes("Felinor")) return { family: "felinor", kind: wordIn(lower, FELINOR_WORDS, "plain") };
  if (tags.includes("Jelly Bean")) return { family: "bean", kind: "bean" };
  const named = NAME_WORDS.find(([word]) => lower.includes(word));
  if (named !== undefined) return { family: named[1], kind: named[2] };
  if (type === "Trap" || type === "Field Trap") return { family: "rune", kind: lower.includes("rune") ? "runes" : "plate" };
  if (type === "Field Spell") return { family: "poster", kind: wordIn(lower, POSTER_WORDS, "notice") };
  if (type === "Unit") return { family: "recruit", kind: wordIn(lower, RECRUIT_WORDS, "recruit") };
  return { family: "target", kind: "target" };
}
