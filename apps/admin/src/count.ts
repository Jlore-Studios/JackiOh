/** Digit groups for a count, in a fixed locale so the grouping does not follow the browser's. */
const GROUPED = new Intl.NumberFormat("en-US", { maximumFractionDigits: 20 });

/** A count with its digits grouped by thousands; a fraction keeps every digit it has. */
export function count(value: number): string {
  return GROUPED.format(value);
}
