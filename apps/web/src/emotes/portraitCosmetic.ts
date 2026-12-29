// R1827000: a portrait's registry id, `portrait-<id>`, and back. A module of its own: the found notice's face is in
// the first load (#3499) and needs no more of `ownedPortraits.ts` than this.

import { isPortraitId, type PortraitId } from "@jackioh/shared";

const PORTRAIT_COSMETIC_PREFIX = "portrait-";

export function portraitCosmeticId(portrait: PortraitId): string {
  return `${PORTRAIT_COSMETIC_PREFIX}${portrait}`;
}

/** The portrait a registry id names, else null: another kind's id, or a portrait this client does not know. */
export function portraitOfCosmetic(id: string): PortraitId | null {
  if (!id.startsWith(PORTRAIT_COSMETIC_PREFIX)) return null;
  const portrait = id.slice(PORTRAIT_COSMETIC_PREFIX.length);
  return isPortraitId(portrait) ? portrait : null;
}
