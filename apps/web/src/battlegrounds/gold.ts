// Every Battlegrounds bare-gold reading and hero-power price in words, so a wording fix lands once.

import { formatNumber, t } from "../i18n/i18n.ts";

/** An amount of gold in words ("3 gold"), formatted for the reader's language. */
export function goldWords(amount: number): string {
  return t("{amount} gold", { amount: formatNumber(amount) });
}

/** A hero power's price in words: "Passive" for one that needs no gold, else its gold, 0 included (R9964001). */
export function powerPriceWords(price: number | undefined): string {
  return price === undefined ? t("Passive") : goldWords(price);
}
