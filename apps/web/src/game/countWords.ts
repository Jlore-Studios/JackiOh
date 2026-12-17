// The one singular/plural rule for "N card(s)" (#7903): the deck workshop's counts and the result screen's
// "Their hand" both read it. A leaf: it imports only `i18n`, so the game bundle never pulls the workshop
// (and `@jackioh/validator` with it).
//
// Each shape keeps its own literal keys, the dot included, so a language that orders the words otherwise
// translates the whole phrase (`zh-CN.json`); the dot is never joined on outside `t()`.

import { formatNumber, t } from "../i18n/i18n.ts";

/** "1 card", "12 cards" (`dot`: "· 1 card", "· 12 cards"), the number in the reader's digits. The language is read at call time. */
export function cardsWord(count: number, opts?: { dot?: boolean }): string {
  const n = { count: formatNumber(count) };
  if (opts?.dot === true) return count === 1 ? t("· {count} card", n) : t("· {count} cards", n);
  return count === 1 ? t("{count} card", n) : t("{count} cards", n);
}
