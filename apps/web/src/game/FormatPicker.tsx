// The Format picker (R6371000): the pick beside "More cards from" at every door of All Random (R2031000),
// and the badge that names the format a game plays. The names and sets are the engine's `FORMAT_TABLE`
// (CLAUDE.md rule 9); it sends the pick as intent and enforces nothing (rule 7): the server pairs, draws
// and deals by it (R6370000). It reads no engine value, so the shell's dialog and toast hold it before
// the WebAssembly module is in (#778).

import type { ReactElement } from "react";

import { FORMAT_ALL, FORMAT_RANDOM, formatPicks, formatRow, isFormatPick, type FormatPick } from "@jackioh/shared";

import { joined, t } from "../i18n/i18n.ts";

import "./leanNewest.css";

export function formatLabel(): string {
  return t("Format");
}

/** A pick's name: "All sets", "Random format", or the format's own name from the table. */
export function formatName(pick: FormatPick): string {
  if (pick === FORMAT_ALL) return t("All sets");
  if (pick === FORMAT_RANDOM) return t("Random format");
  const row = formatRow(pick);
  return row === undefined ? pick : t(row.name);
}

/** A pick's name and the sets it deals from, as the picker lists it. */
export function formatChoiceLabel(pick: FormatPick): string {
  const row = formatRow(pick);
  if (row === undefined) return formatName(pick);
  return t("{format} ({sets})", { format: formatName(pick), sets: joined(row.sets.map((set) => t(set)), ", ") });
}

export type FormatPickerProps = {
  value: FormatPick;
  onChange(pick: FormatPick): void;
  /** On the `<select>` itself. */
  testid: string;
  disabled?: boolean;
  /** Where "Format" already names something else (the lobby's mode), the picker's own word. */
  label?: string;
};

export function FormatPicker({ value, onChange, testid, disabled = false, label }: FormatPickerProps): ReactElement {
  return (
    <label className="lean-newest format-pick" data-pick={value}>
      <span className="lean-newest__text">
        <span className="lean-newest__label">{label ?? formatLabel()}</span>
        <select
          className="lean-newest__input"
          data-testid={testid}
          value={value}
          disabled={disabled}
          onChange={(event) => {
            const picked = event.currentTarget.value;
            onChange(formatPicks().find((pick) => pick === picked) ?? FORMAT_ALL);
          }}
        >
          <option value={FORMAT_ALL}>{formatChoiceLabel(FORMAT_ALL)}</option>
          {formatPicks().map((pick) => (
            <option key={pick} value={pick}>
              {formatChoiceLabel(pick)}
            </option>
          ))}
        </select>
      </span>
    </label>
  );
}

export type FormatBadgeProps = {
  format: FormatPick | undefined;
  testid: string;
};

/** The small badge a game carries: nothing for All sets, so an old game wears none. */
export function FormatBadge({ format, testid }: FormatBadgeProps): ReactElement | null {
  // An id this build does not know (an older client, a newer server) draws no badge.
  if (format === undefined || format === FORMAT_ALL || !isFormatPick(format)) return null;
  return (
    <span className="format-badge" data-testid={testid} data-format={format} title={formatLabel()}>
      {formatName(format)}
    </span>
  );
}
