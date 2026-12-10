// A card's definition by id, for the tests that read the catalog.

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

export function def(id: string): CardDef {
  const found = CATALOG[id];
  if (found === undefined) throw new Error(`the catalog has no ${id}`);
  return found;
}
