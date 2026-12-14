// E36: a card's lines of code, in the inspect overlays' meta and state notes ("27 lines of code").

import { formatNumber, t } from "../../i18n/i18n.ts";

export function locWords(loc: number): string {
  return loc === 1 ? t("{n} line of code", { n: formatNumber(loc) }) : t("{n} lines of code", { n: formatNumber(loc) });
}
