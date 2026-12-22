// CSSOM serializes a number at six significant digits (https://drafts.csswg.org/cssom/#serialize-a-css-component-value),
// and so does jsdom since 31: a test that reads one back from a style compares it with `cssNumber`'s.

const CSS_SIGNIFICANT_DIGITS = 6;

/** `value` as a style reads it back. */
export function cssNumber(value: number): number {
  return Number(value.toPrecision(CSS_SIGNIFICANT_DIGITS));
}
