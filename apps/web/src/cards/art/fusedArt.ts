// R9157000, R3045000: a card something is fused into keeps its own art. The art reads a card's id, name and
// tags: the delivered file, the Stinkyscape check, the Legacy check, the seed, `themeFor`; a fused card's id is in
// none of those tables, so the card it still is is resolved first (`CardArt` calls it), and the faces that hand
// CardArt a fused card's id need no change. A Starship in play draws its own, from its pieces and its launch
// (R2249000). Presentation only (CLAUDE.md rule 7).

import type { CardDef, Tag } from "@jackioh/shared";

import { currentCatalog } from "../../game/currentCatalog.ts";
import { wasmLoaded } from "../../wasm/index.ts";
import { fusedParts, identityOf, type DefOf } from "../fused.ts";
import { lookDef, lookIdOf } from "../lookOf.ts";

/** What an art window is drawn from: a card's id, its (English) name and its tags. */
export type ArtSubject = { defId: string; name: string | undefined; tags: readonly Tag[] };

/**
 * R9157000: the card whose art `subject` draws: the card the others were fused into (`identityOf`), read through
 * `defOf`. A card that is no fusion, a Fused token (R9157001) and one `defOf` lacks draw as they are given.
 * R9249053: a Battlegrounds rewrite then draws the card its `lookOf` names.
 */
export function artSubjectOf(subject: ArtSubject, defOf: DefOf | null): ArtSubject {
  const id = identityOf(subject.defId);
  const hostDef = id === subject.defId ? undefined : defOf?.(id);
  const host = hostDef === undefined ? subject : { defId: id, name: hostDef.name, tags: hostDef.tags };
  const worn = lookIdOf(host.defId, defOf);
  const def = worn === host.defId ? undefined : lookDef(worn, defOf);
  return def === undefined ? host : { defId: worn, name: def.name, tags: def.tags };
}

/**
 * R3345000, R3045000, R179: the catalog card whose picture the full-screen view draws for `defId`, or null when none
 * can be found. A fused id (`t-N:(a+b)`, nested for a fusion of fusions) is in no catalog, so its planes would all
 * be `url("")` and the view a black screen. A catalog card draws as itself, a card others were fused into as the
 * card it is (R9157000), and cards fused together as the last ingredient the catalog knows. An id that is no fusion
 * is left as it is. A digest id (R468) of cards fused together hides them, so it has no art: null.
 */
/**
 * #4180: the module's catalog where the caller's definitions do not reach, or null before the
 * module is in (ungated screens draw first, so this never throws): then only `defOf` answers,
 * and a plain card still resolves to itself (`fusedParts` answers `[id]` for one).
 */
function knownCards(): Readonly<Record<string, CardDef>> | null {
  return wasmLoaded() ? currentCatalog().cards : null;
}

export function fullScreenArtId(defId: string, defOf: DefOf | null): string | null {
  const catalog = knownCards();
  if (catalog?.[defId] !== undefined) return lookIdOf(defId, defOf);
  const lookup: DefOf = (id) => defOf?.(id) ?? catalog?.[id];
  const host = identityOf(defId);
  if (catalog?.[host] !== undefined) return lookIdOf(host, lookup);
  const parts = fusedParts(host, lookup);
  if (parts === null) return null;
  if (parts.length < 2) return defId;
  const last = parts.findLast((id) => catalog?.[id] !== undefined);
  return last === undefined ? null : lookIdOf(last, lookup);
}
