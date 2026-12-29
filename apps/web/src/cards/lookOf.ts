// R9249053: a Battlegrounds rewrite wears its original's look. Its catalog line names the original
// (`CardDef.lookOf`), and the pictures, the effects, the sounds and the flavour line all find it here, so a
// rewrite has no picture, sound, effects or flavour entry of its own. Presentation only (CLAUDE.md rule 7).

import type { CardDef } from "@jackioh/shared";

import { currentCatalog } from "../game/currentCatalog.ts";
import { wasmLoaded } from "../wasm/index.ts";
import { cardOfPast, type DefOf } from "./fused.ts";

/** The definition a look is read from: `defOf`'s, else the module's catalog's once it is in (ungated screens draw first). */
export function lookDef(defId: string, defOf: DefOf | null = null): CardDef | undefined {
  return defOf?.(defId) ?? (wasmLoaded() ? currentCatalog().cards[defId] : undefined);
}

/** R9249053: the card whose look `defId` wears: its `lookOf`, else itself; R9534002: a past version's is its card's. */
export function lookIdOf(defId: string, defOf: DefOf | null = null): string {
  const card = cardOfPast(defId);
  return lookDef(card, defOf)?.lookOf ?? card;
}

/**
 * R9962000: the card whose picks a seat's copy of `defId` wears: a rewrite's `lookOf`, else itself. A past version wears
 * none of its card's, so it is not `lookIdOf`.
 */
export function pickIdOf(defId: string): string {
  return lookDef(defId)?.lookOf ?? defId;
}

/** R9249053: `[id, entry]` for each card of `defs`, in order: its own entry, else the one of the card it wears. */
export function lookEntries<Entry>(
  defs: Readonly<Record<string, Pick<CardDef, "lookOf">>>,
  entryOf: (defId: string) => Entry | undefined,
): [string, Entry][] {
  return Object.entries(defs).flatMap(([id, { lookOf }]): [string, Entry][] => {
    const entry = entryOf(id) ?? (lookOf === undefined ? undefined : entryOf(lookOf));
    return entry === undefined ? [] : [[id, entry]];
  });
}
