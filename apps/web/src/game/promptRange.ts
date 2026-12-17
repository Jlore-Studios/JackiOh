// How the choice dialog writes its pick count: "2" or "1–3" (§10.6). Pure: two bounds in, a string out.

import { formatNumber } from "../i18n/i18n.ts";

/**
 * The range of picks a prompt asks for, in the reader's digits: the one number when the bounds are
 * equal, otherwise both joined by an en dash (U+2013). Both pickers of the choice dialog write it
 * this way, so a locale or dash fix lands in one place.
 */
export function pickRange(min: number, max: number): string {
  return min === max ? formatNumber(min) : `${formatNumber(min)}–${formatNumber(max)}`;
}
