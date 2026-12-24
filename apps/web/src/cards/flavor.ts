// R1437000: which flavor a card draws, the one lookup every flavor effect reads (https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/8-flavor.md,
// #1436). A transient or custom definition (fused, crafted, custom) carries none, so it draws Physical,
// a fused one the card's it still is (R9157000), and cards fused together the first ingredient's.

import type { CardDef, CardDefs, Flavor } from "@jackioh/shared";

import { currentCatalog } from "../game/currentCatalog.ts";
import { identityOf } from "./fused.ts";

export const FLAVOR_FALLBACK = "Physical" satisfies Flavor;

/** `undefined` is a card no catalog knows, such as a hidden one. */
export function flavorOf(
  def: (Partial<Pick<CardDef, "id">> & Pick<CardDef, "flavor" | "ingredients">) | undefined,
  // #4180: the module's catalog (`game/currentCatalog.ts`), read in the call: flavor draws on the
  // board and in the inspect overlays, once the module is in.
  catalog: Readonly<CardDefs> = currentCatalog().cards,
): Flavor {
  if (def === undefined) return FLAVOR_FALLBACK;
  if (def.flavor !== undefined) return def.flavor;
  const identity = def.id === undefined ? undefined : identityOf(def.id);
  const drawn = identity === def.id ? def.ingredients?.[0]?.defId : identity;
  return (drawn === undefined ? undefined : catalog[drawn]?.flavor) ?? FLAVOR_FALLBACK;
}

/**
 * The flavor of the card `defId` names: the module catalog's entry, else the match's own
 * definition (`PlayerView.defs`, R243). It reads `currentCatalog()` and not `CatalogContext`,
 * because a replay's older catalog has no flavors (R1437000).
 */
export function flavorOfId(defId: string, matchDefs?: Readonly<CardDefs>): Flavor {
  return flavorOf(currentCatalog().cards[defId] ?? matchDefs?.[defId]);
}
