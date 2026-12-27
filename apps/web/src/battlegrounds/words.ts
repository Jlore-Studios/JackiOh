// How the Battlegrounds pages print a figure (#9263).

import { formatNumber } from "../i18n/i18n.ts";

/** A share, 0 to 1, as whole percent. */
export function rateText(rate: number): string {
  return formatNumber(rate, { style: "percent", maximumFractionDigits: 0 });
}
