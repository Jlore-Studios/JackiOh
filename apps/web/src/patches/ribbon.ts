// The newest set's "New" ribbon (R1383): the newest shipped set's cards wear it in the Almanac and the
// deck builder for the patch that ships the set and the one after. Presentation only (rule 7); the window
// is counted in the history's own order (R105), never a version or date. A set the catalog holds before it
// ships (R1420) wears it only once a patch adds its cards.

import { PATCH_ADDED } from "#jackioh-patch-meta";
import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { newestShippedSet, type CardDefs, type SetName } from "@jackioh/shared";

import type { Patch, PatchChange } from "./source.ts";

/** R1383 */
export const NEW_RIBBON_PATCHES = 2;

export type RibbonPatch = Pick<Patch, "version"> & { readonly changes: readonly Pick<PatchChange, "id" | "kind">[] };

/** Oldest first, derived by the plugin from `crates/cards/patches/patches.json` (`cargo jackioh patches check`). */
export const PATCH_LOG: readonly RibbonPatch[] = PATCH_ADDED.map((patch) => ({
  version: patch.version,
  changes: patch.added.map((id) => ({ id, kind: "added" as const })),
}));

/** R1383: `newest` for the patch that added its first card and the patch after; a version the history lacks is in no window. */
export function ribbonSet(
  patches: readonly RibbonPatch[],
  version: string,
  cards: CardDefs,
  newest: SetName = newestShippedSet(),
): SetName | null {
  const shippedAt = patches.findIndex((patch) =>
    patch.changes.some((change) => change.kind === "added" && cards[change.id]?.set === newest),
  );
  const now = patches.findIndex((patch) => patch.version === version);
  if (shippedAt < 0 || now < shippedAt || now - shippedAt >= NEW_RIBBON_PATCHES) return null;
  return newest;
}

export const NEW_RIBBON_SET: SetName | null = ribbonSet(PATCH_LOG, CATALOG_VERSION, CATALOG);
