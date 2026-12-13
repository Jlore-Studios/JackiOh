// "More cards from" (R1372, R1373, R924000): the picker beside every random deck a player is dealt
// (R2031000). It deals nothing (CLAUDE.md rule 7): with a pick, the dealer leans on that set, at least
// `AI_DECK.leanMinShare` of the deck (R1370). "Newest" names the set from `newestShippedSet()` (R1371)
// and the dealer resolves it when it deals; the other choices are the sets that ship (R1420).
// The online pick (every one but practice's, which `routes/practice.tsx` keeps) is kept on the device
// (`playLean.ts`), so a pick made in one carries to the next. The share is read from WASM (rule 9), so
// a screen that may paint before the engine loads shows the picker through `LeanSetPickerLazy.tsx` (#778).

import { useId, type ReactElement } from "react";

import { AI_DECK } from "@jackioh/ai";
import { DECK_SIZE } from "@jackioh/engine/config";
import {
  FORMAT_ALL,
  FORMAT_RANDOM,
  LEAN_NEWEST,
  formatSets,
  isLeanPick,
  leanInFormat,
  leanPicks,
  leanSetOf,
  newestInFormat,
  newestShippedSet,
  type FormatPick,
  type LeanPick,
} from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { NO_LEAN } from "./playLean.ts";

import "./leanNewest.css";

export { PLAY_LEAN_NEWEST_KEY, PLAY_LEAN_SET_KEY, readPlayLean, writePlayLean } from "./playLean.ts";

export function leanLabel(): string {
  return t("More cards from");
}

/** R924000: "newest" names the set it is now; R6371000: in a format, the newest set the format holds. */
export function leanChoiceLabel(pick: LeanPick | null, format: FormatPick = FORMAT_ALL): string {
  if (pick === null) return t("No set in particular");
  if (pick === LEAN_NEWEST) return t("The newest set ({set})", { set: t(newestInFormat(format) ?? newestShippedSet()) });
  return t(pick);
}

/** R6371000: the choices after "none": every shipped set, or only the chosen format's sets. */
export function leanChoices(format: FormatPick = FORMAT_ALL): LeanPick[] {
  const sets = formatSets(format);
  return leanPicks().filter((pick) => pick === LEAN_NEWEST || sets === null || (sets as readonly string[]).includes(pick));
}

/** The cards a deck of `size` holds from the set at least (R1370: rounded up, as the deck builder rounds). */
export function leanFloor(size: number = DECK_SIZE): number {
  return Math.ceil(size * AI_DECK.leanMinShare);
}

/** The line under the picker when it holds a pick: what it asks of the deal. */
export function leanNote(pick: LeanPick, size: number = DECK_SIZE, format: FormatPick = FORMAT_ALL): string {
  const newest = newestInFormat(format);
  if (pick === LEAN_NEWEST && newest !== null) return leanNote(newest, size);
  // R6371000: a Random format's draw is not known when the pick is made, so the share is conditional.
  if (format === FORMAT_RANDOM) {
    return t("At least {floor} of the cards in your deck come from {set}, if the format drawn holds it.", {
      floor: formatNumber(leanFloor(size)),
      set: t(leanSetOf(pick)),
    });
  }
  return t("At least {floor} of your {size} cards come from {set}.", {
    floor: formatNumber(leanFloor(size)),
    size: formatNumber(size),
    set: t(leanSetOf(pick)),
  });
}

export type LeanSetPickerProps = {
  value: LeanPick | null;
  onChange(pick: LeanPick | null): void;
  /** On the `<select>` itself, as the lobby's mode radios carry theirs. */
  testid: string;
  disabled?: boolean;
  /** R6371000: the format the game is dealt in: the choices are its sets and "newest" its newest. */
  format?: FormatPick;
};

export function LeanSetPicker({
  value: kept,
  onChange,
  testid,
  disabled = false,
  format = FORMAT_ALL,
}: LeanSetPickerProps): ReactElement {
  const noteId = useId();
  // R6371000: a remembered lean outside the format reads as none; the one kept is left alone.
  const value = leanInFormat(kept, format);
  return (
    <label className="lean-newest" data-pick={value ?? "none"}>
      <span className="lean-newest__text">
        <span className="lean-newest__label">{leanLabel()}</span>
        <select
          className="lean-newest__input"
          data-testid={testid}
          value={value ?? NO_LEAN}
          disabled={disabled}
          aria-describedby={value === null ? undefined : noteId}
          onChange={(event) => {
            const picked = event.currentTarget.value;
            onChange(isLeanPick(picked) ? picked : null);
          }}
        >
          <option value={NO_LEAN}>{leanChoiceLabel(null)}</option>
          {leanChoices(format).map((pick) => (
            <option key={pick} value={pick}>
              {leanChoiceLabel(pick, format)}
            </option>
          ))}
        </select>
        {value === null ? null : (
          <span className="lean-newest__note" id={noteId}>
            {leanNote(value, DECK_SIZE, format)}
          </span>
        )}
      </span>
    </label>
  );
}
