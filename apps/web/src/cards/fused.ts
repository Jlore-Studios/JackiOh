// What a fused definition is made of, and which card it still is, for how it looks (R3045000, R9157000). A card
// something is fused into stays itself, and the id the engine's Fuse writes marks it
// (crates/engine/src/catalog.rs `identity_of`): its art, flavor and picks are that card's (`cards/art/fusedArt.ts`,
// `flavor.ts`, `cosmetics.ts`, `chinese.ts`). Presentation only (CLAUDE.md rule 7).

import type { CardDef } from "@jackioh/shared";

/** A card's definition by id, wherever the reader finds it (`useDefResolver`, a catalog lookup). */
export type DefOf = (id: string) => CardDef | undefined;

/** The Dormant Starship's catalog id (Stinkyscape, R1852000); `cards/fused.test.ts` holds it to the catalog's. */
export const DORMANT_STARSHIP_ID = "stinkyscape-t-dormant-starship";

/** `/^t-\d+:/`, the head of a fused id (`catalog.rs` `fused_head_len`, R179). */
const FUSED_HEAD = /^t-\d+:/;
/** R468: a fused id past the cap spells a digest of its ingredients after its head, not their ids. */
const DIGEST_MARK = "#";
/** R469: the mark an ingredient that went in on its Radiant face carries in a readable id. */
const RADIANT_MARK = "*";
/** R9157000: the mark the ingredient the others were fused into carries, last; a digest names that card after it. */
const KEPT_MARK = "!";
const OPEN = "(";
const CLOSE = ")";
const JOIN = "+";

/** An ingredient as a fused id spells it (R179: a fused one in parentheses, its marks after it), as its id. */
function bareId(spelled: string): string {
  const unkept = spelled.endsWith(KEPT_MARK) ? spelled.slice(0, -KEPT_MARK.length) : spelled;
  const unmarked = unkept.endsWith(RADIANT_MARK) ? unkept.slice(0, -RADIANT_MARK.length) : unkept;
  return unmarked.startsWith(OPEN) && unmarked.endsWith(CLOSE) ? unmarked.slice(OPEN.length, -CLOSE.length) : unmarked;
}

/**
 * R179, R468: the ingredients a readable fused id spells, marks and all, split at its top-level `+` signs;
 * null for a digest, which spells none.
 */
function spelledIngredients(id: string): string[] | null {
  const body = id.replace(FUSED_HEAD, "");
  if (body.startsWith(DIGEST_MARK)) return null;
  const spelled: string[] = [];
  let depth = 0;
  let from = 0;
  for (let at = 0; at <= body.length; at++) {
    const mark = body.charAt(at);
    if (mark === OPEN) depth++;
    else if (mark === CLOSE) depth--;
    else if (at === body.length || (mark === JOIN && depth === 0)) {
      spelled.push(body.slice(from, at));
      from = at + JOIN.length;
    }
  }
  return spelled;
}

/**
 * The catalog cards a definition is made of, in ingredient order, a fusion of fusions walked to its
 * leaves: `[id]` for a card that is no fusion. A definition lists its ingredients (R468); one the reader
 * does not hold (the view carries the definitions its cards name, R243, not the ones inside them) is read
 * from its readable id (R179). Null when a digest hides some of them (R468).
 */
export function fusedParts(id: string, defOf: DefOf, inside: ReadonlySet<string> = new Set()): string[] | null {
  const listed = defOf(id)?.ingredients?.map((ingredient) => ingredient.defId);
  const ingredients = listed !== undefined && listed.length > 0 ? listed : FUSED_HEAD.test(id) ? spelledIngredients(id)?.map(bareId) ?? null : undefined;
  if (ingredients === undefined) return [id];
  if (ingredients === null || inside.has(id)) return null;
  const parts: string[] = [];
  for (const ingredient of ingredients) {
    const leaves = fusedParts(ingredient, defOf, new Set(inside).add(id));
    if (leaves === null) return null;
    parts.push(...leaves);
  }
  return parts;
}

/** R3538002: the mark a past version's id carries before its version (`<card>@<version>`, `catalog.rs` `PAST_ID_MARK`). */
const PAST_MARK = "@";

/**
 * R9157000, R9534002: the card `id` is: the one the others were fused into, walked through a fusion of fusions, and
 * the card a past version is of; itself for a catalog card and for cards fused together (R9157001), which are no
 * other card.
 */
export function identityOf(id: string): string {
  return cardOfPast(keptOf(id));
}

/** R9534002: the card a past version's id is of; any other id, a fused one's included, as it is. */
export function cardOfPast(id: string): string {
  const mark = pastMarkAt(id);
  return mark < 0 ? id : id.slice(0, mark);
}

/** Where a past version's id ends its card's and starts its version, -1 in any other. */
function pastMarkAt(id: string): number {
  return FUSED_HEAD.test(id) ? -1 : id.indexOf(PAST_MARK);
}

/** R9534000: the version of its card a past version is, a fused one's the card it still is; null for a current card. */
export function pastVersionOf(id: string): string | null {
  const kept = keptOf(id);
  const mark = pastMarkAt(kept);
  return mark < 0 ? null : kept.slice(mark + PAST_MARK.length);
}

/** R9534000: a past version's name, its version after it ("Grog [v0.6.7b]"), as the engine's `versioned_name` writes it. */
export function versionedName(name: string, version: string): string {
  return `${name} [${version}]`;
}

/** The ingredient the others were fused into, a past version's id kept whole. The engine's `identity_of`. */
function keptOf(id: string): string {
  if (!FUSED_HEAD.test(id)) return id;
  const spelled = spelledIngredients(id);
  if (spelled === null) {
    const mark = id.indexOf(KEPT_MARK);
    return mark < 0 ? id : id.slice(mark + KEPT_MARK.length);
  }
  const kept = spelled.find((ingredient) => ingredient.endsWith(KEPT_MARK));
  return kept === undefined ? id : keptOf(bareId(kept));
}
