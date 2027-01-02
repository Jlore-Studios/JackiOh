// How the Battlegrounds pages print a figure (#9263).

import { formatNumber, t } from "../i18n/i18n.ts";

/** A share, 0 to 1, as whole percent. */
export function rateText(rate: number): string {
  return formatNumber(rate, { style: "percent", maximumFractionDigits: 0 });
}

const PLACE_DIGITS = 2;

export function placeText(place: number): string {
  return formatNumber(place, { minimumFractionDigits: PLACE_DIGITS, maximumFractionDigits: PLACE_DIGITS });
}

/** A lone place in words ("Place 3"), formatted for the reader's language. */
export function placeWords(place: number): string {
  return t("Place {place}", { place: formatNumber(place) });
}

/** A place of a count in words ("Place 3 of 8"), formatted for the reader's language. */
export function placeOfWords(place: number, count: number): string {
  return t("Place {place} of {count}", { place: formatNumber(place), count: formatNumber(count) });
}
