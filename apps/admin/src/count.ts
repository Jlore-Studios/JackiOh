/** Digit groups for a count, in a fixed locale so the grouping does not follow the browser's. */
const GROUPED = new Intl.NumberFormat("en-US", { maximumFractionDigits: 20 });

/** A count with its digits grouped by thousands; a fraction keeps every digit it has. */
export function count(value: number): string {
  return GROUPED.format(value);
}

/** The singular word only for exactly one; zero and every other number take the plural. */
export function plural(value: number, one: string, many: string): string {
  return value === 1 ? one : many;
}

/** What a figure the server did not send reads as, in a table and in a chart's readout. */
export const NONE = "—";
