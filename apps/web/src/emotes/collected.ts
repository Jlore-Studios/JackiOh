// R10041002: the emotes an account collects, each the registry's account cosmetic `emote-<id>` (crates/shared/cosmetics.json).
// Ownership is the server's answer, handed in by the caller (CLAUDE.md rule 7).

import { COLLECTED_EMOTE_IDS, isCollectedEmote, type CollectedEmoteId, type EmoteId } from "@jackioh/shared";

import { COSMETICS, type CosmeticRarity } from "../wire/generated/cosmetics.ts";

const EMOTE_COSMETIC_PREFIX = "emote-";

export type EmoteCosmeticId = `emote-${CollectedEmoteId}`;

export function emoteCosmeticId(emote: CollectedEmoteId): EmoteCosmeticId {
  return `${EMOTE_COSMETIC_PREFIX}${emote}`;
}

/** The emote a registry id names, else null: another kind's id, or an emote this client does not know. */
export function emoteOfCosmetic(id: string): CollectedEmoteId | null {
  return COLLECTED_EMOTE_IDS.find((emote) => emoteCosmeticId(emote) === id) ?? null;
}

function entryOf(emote: CollectedEmoteId): (typeof COSMETICS)[number] {
  const id = emoteCosmeticId(emote);
  const found = COSMETICS.find((cosmetic) => cosmetic.id === id);
  // The registry's check holds one entry per collected emote (crates/shared/src/cosmetics.rs).
  if (found === undefined) throw new Error(`the cosmetics registry has no ${id}`);
  return found;
}

export function collectedName(emote: CollectedEmoteId): string {
  return entryOf(emote).name;
}

/** R10041003: a chase emote's rarity (Legendary or Mythic), whose sticker is bigger; null for an Epic one. */
export function chaseRarityOf(emote: CollectedEmoteId): CosmeticRarity | null {
  const entry = entryOf(emote);
  return entry.chase ? entry.rarity : null;
}

/** Whether the account `owns` answers for may bring `emote`: a free one is everybody's. */
export function ownsEmote(emote: EmoteId, owns: (cosmeticId: string) => boolean): boolean {
  return !isCollectedEmote(emote) || owns(emoteCosmeticId(emote));
}
