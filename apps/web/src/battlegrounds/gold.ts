// Every Battlegrounds bare-gold reading in words, so a wording fix lands once.

import { formatNumber, t } from "../i18n/i18n.ts";

/** An amount of gold in words ("3 gold"), formatted for the reader's language. */
export function goldWords(amount: number): string {
  return t("{amount} gold", { amount: formatNumber(amount) });
}
