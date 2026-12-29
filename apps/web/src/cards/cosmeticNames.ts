// Each cosmetic's name in the reader's language (R1295000). The names are a module apart from the registry
// (`wire/generated/cosmetics.ts`), which the first load carries: only screens loaded after it show one, so no
// module of the first load may import this (#3499, `net/first-load.test.ts`).

import { t } from "../i18n/i18n.ts";
import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";

/** An id this client does not know is its own name. */
export function cosmeticName(id: string): string {
  const name = COSMETIC_NAMES[id];
  return name === undefined ? id : t(name);
}
