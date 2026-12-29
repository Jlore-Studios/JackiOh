// R9961000: the homescreen's hand when a visit's roll falls on Battlegrounds: four Units of four tavern tiers, the
// middle one Radiant, each printing whole on a fan card. `routes/landing.tsx` reaches this module through `import()`
// alone, so a player with no Battlegrounds games downloads none of it; it is also the door to the mode's switch.

import { CATALOG } from "@jackioh/cards";

import { overLimit } from "../cards/fit.ts";
import { fullArtSource, isFullArtCard } from "../cards/fullArt.ts";
import type { FaceModel } from "../cards/model.ts";
import { defaultLookOf, isFullBleed } from "../cards/versions.ts";
import type { Locale } from "../i18n/i18n.ts";
import { askBattlegroundsOpen } from "../net/battlegrounds.ts";
import { battlegroundsOpenNow } from "../net/battlegroundsOpen.ts";
import { below, FAN_FACES, FAN_RADIANT_AT, FAN_TEXT_LIMIT, shuffled, type RandomSource } from "../routes/landingFan.ts";
import { bgContent, bgEntry } from "./content.ts";
import { bgFace } from "./face.ts";


/**
 * R9249051: asks the server whether the mode is open, unless an answer is already in. A failed read rejects, unless an
 * account read said yes meanwhile.
 */
export async function askUnlessKnown(signal: AbortSignal): Promise<void> {
  if (battlegroundsOpenNow() !== null) return;
  await askBattlegroundsOpen(signal).catch((cause: unknown) => {
    if (battlegroundsOpenNow() !== true) throw cause;
  });
}

/** A card of the hand: a Unit's entry, by its id, and the face it shows. */
export type BgFanCard = { readonly id: string; readonly radiant: boolean };

/** What the card prints: the mode's own face (R9260002). */
export function bgFanFace({ id, radiant }: BgFanCard, locale?: Locale): FaceModel {
  const face = bgFace({ id, radiant }, locale);
  if (face === null) throw new Error(`no face for the Battlegrounds card ${id}`);
  return face;
}

/** Whether a face of the card `def` draws full art, printing no words: a full-art card's, or a Mythic's (R3343001). */
export function drawsFullArt(def: string): boolean {
  return isFullArtCard(def) || isFullBleed(defaultLookOf(fullArtSource(def)));
}

/**
 * The Units the hand is dealt from: no token, and none wearing art that with the Full-art cards setting on prints no
 * words. Whether one fits is asked as it is drawn (`fitsTheBgFan`).
 */
export function bgFanPool(): readonly string[] {
  return Object.values(bgContent().units)
    .filter((unit) => unit.token !== true && CATALOG[unit.def] !== undefined && !drawsFullArt(unit.def))
    .map((unit) => unit.id);
}

/** Whether both faces print their whole words on a fan card (R1017002's limit). */
export function fitsTheBgFan(id: string): boolean {
  return [false, true].every((radiant) => {
    const face = bgFanFace({ id, radiant });
    return !face.hasShortForm && !overLimit(face.text.full, FAN_TEXT_LIMIT);
  });
}

function tierOf(id: string): number {
  return bgEntry(id)?.entry.tier ?? 0;
}

/** One of `ids` that fits, each as likely as another, asking only about the ones drawn. */
function drawFitting(ids: readonly string[], random: RandomSource): string | undefined {
  const left = [...ids];
  while (left.length > 0) {
    const [id] = left.splice(below(random, left.length), 1);
    if (id !== undefined && fitsTheBgFan(id)) return id;
  }
  return undefined;
}

export function dealBgFan(random: RandomSource): BgFanCard[] {
  const byTier = new Map<number, string[]>();
  for (const id of bgFanPool()) byTier.set(tierOf(id), [...(byTier.get(tierOf(id)) ?? []), id]);
  const ids: string[] = [];
  for (const tier of shuffled([...byTier.keys()], random)) {
    if (ids.length === FAN_FACES) break;
    const id = drawFitting(byTier.get(tier) ?? [], random);
    if (id !== undefined) ids.push(id);
  }
  return ids.map((id, index) => ({ id, radiant: index === FAN_RADIANT_AT }));
}

/** Swaps one slot for a Unit of its tier that the hand is not showing; the Radiant face stays put. */
export function rotateBgFan(hand: readonly BgFanCard[], slot: number, random: RandomSource): BgFanCard[] {
  const at = ((slot % hand.length) + hand.length) % hand.length;
  const current = hand[at];
  if (current === undefined) return [...hand];
  const shown = new Set(hand.map(({ id }) => id));
  const next = drawFitting(
    bgFanPool().filter((id) => !shown.has(id) && tierOf(id) === tierOf(current.id)),
    random,
  );
  if (next === undefined) return [...hand];
  return hand.map((card, index) => (index === at ? { id: next, radiant: card.radiant } : card));
}
