// R6368000, R6371000: the format a player picks beside "More cards from", read from the engine's
// format table (`FORMAT_TABLE`, generated: CLAUDE.md rule 9), never restated here. The client sends the
// pick as intent and enforces nothing: the server pairs, resolves and deals by it (R6370000).

import { FORMAT_TABLE, SHIPPED_SETS } from "./engineConfig.ts";
import type { Format } from "./generated/Format.ts";
import type { FormatPick } from "./generated/FormatPick.ts";
import type { FormatRow } from "./generated/FormatRow.ts";
import type { SetName } from "./generated/SetName.ts";
import type { LeanPick } from "./catalog.ts";
import { LEAN_NEWEST } from "./catalog.ts";

export type { Format, FormatPick, FormatRow };

/** The default pick, and the wire's absent value: every shipped set. */
export const FORMAT_ALL = "all";

/** The pick that draws one format on the match seed. */
export const FORMAT_RANDOM = "random";

/** The rows, in the table's order. */
export function formatRows(): readonly FormatRow[] {
  return FORMAT_TABLE;
}

/** Whether a value is a format's id (not `"all"` or `"random"`). */
export function isFormat(value: unknown): value is Format {
  return typeof value === "string" && FORMAT_TABLE.some((row) => row.format === value);
}

/** Whether a value is a pick the server reads: `"all"`, `"random"` or a format's id. */
export function isFormatPick(value: unknown): value is FormatPick {
  return value === FORMAT_ALL || value === FORMAT_RANDOM || isFormat(value);
}

/** A format's row, or undefined for `"all"` and `"random"`. */
export function formatRow(pick: FormatPick): FormatRow | undefined {
  return FORMAT_TABLE.find((row) => row.format === pick);
}

/** The sets a pick deals from: a format's; null for `"all"` and `"random"`, which name no one format. */
export function formatSets(pick: FormatPick): readonly SetName[] | null {
  return formatRow(pick)?.sets ?? null;
}

/** The newest set a format holds (R6368000: the last shipped set its row lists); null with no one format. */
export function newestInFormat(pick: FormatPick): SetName | null {
  const sets = formatSets(pick);
  if (sets === null) return null;
  const shipped = SHIPPED_SETS.filter((set) => sets.includes(set));
  return shipped[shipped.length - 1] ?? null;
}

/**
 * R6371000: the lean a format admits. A remembered lean outside the format reads as none (the stored one
 * is kept, so All sets restores it); "newest" follows the format's newest set. `"all"` and `"random"` filter
 * nothing: a drawn format's server drops a lean outside it (R6370000).
 */
export function leanInFormat(lean: LeanPick | null, pick: FormatPick): LeanPick | null {
  if (lean === null) return null;
  const sets = formatSets(pick);
  if (sets === null || lean === LEAN_NEWEST) return lean;
  return sets.includes(lean) ? lean : null;
}

/** The picks the picker lists after "All sets": "Random format", then each format. */
export function formatPicks(): FormatPick[] {
  return [FORMAT_RANDOM, ...FORMAT_TABLE.map((row) => row.format)];
}

/** What a request carries: the pick, or nothing for All sets (the wire's absent value, as an absent `leanSet`). */
export function formatField(pick: FormatPick): { format?: FormatPick } {
  return pick === FORMAT_ALL ? {} : { format: pick };
}
