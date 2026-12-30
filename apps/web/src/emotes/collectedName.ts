// R10041002: a collected emote's name in English, the registry's. A module apart from `collected.ts`, which the settings
// sync reads: the names are no part of the first load (#3499, `cards/cosmeticNames.ts`).

import type { CollectedEmoteId } from "@jackioh/shared";

import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";
import { emoteCosmeticId } from "./collected.ts";

export function collectedName(emote: CollectedEmoteId): string {
  const id = emoteCosmeticId(emote);
  return COSMETIC_NAMES[id] ?? id;
}
