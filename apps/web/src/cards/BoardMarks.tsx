// R8394000: the Death and Durability icons, board-only marks apart from the keyword chips (no slot, no "+n").

import type { ReactElement } from "react";

import type { Keyword } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";

/** The Durability left, from the card's keywords (R5236031); null without. */
export function durabilityOf(keywords: readonly Keyword[]): { keyword: Keyword; left: number } | null {
  for (const keyword of keywords) if (keyword.kind === "Durability") return { keyword, left: keyword.n };
  return null;
}

/** The marks' props: the face's keywords with their words, and the view's `hasDeath`. */
export function boardMarksOf(keywords: readonly Keyword[], words: readonly string[], hasDeath: boolean | undefined): BoardMarksProps {
  const found = durabilityOf(keywords);
  return {
    hasDeath: hasDeath === true,
    durability: found === null ? null : found.left,
    durabilityWords: found === null ? undefined : words[keywords.indexOf(found.keyword)],
  };
}

export type BoardMarksProps = {
  /** `UnitView.hasDeath`. */
  hasDeath: boolean;
  /** The Durability left (`durabilityOf`), or null for a card without Durability. */
  durability: number | null;
  /** "Durability 2" in the face's words (R1301). */
  durabilityWords?: string;
};


export function BoardMarks({ hasDeath, durability, durabilityWords }: BoardMarksProps): ReactElement | null {
  if (!hasDeath && durability === null) return null;
  const durabilityLabel = durabilityWords ?? `Durability ${formatNumber(durability ?? 0)}`;
  return (
    <span className="board-marks">
      {hasDeath && (
        <span className="board-mark" data-mark="death" role="img" aria-label={t("Death")} title={t("Death")}>
          <Icon name="skull" />
        </span>
      )}
      {durability !== null && (
        <span className="board-mark" data-mark="durability" data-n={durability} role="img" aria-label={durabilityLabel} title={durabilityLabel}>
          <Icon name="tools" />
          <span aria-hidden="true" className="board-mark-n">
            {formatNumber(durability)}
          </span>
        </span>
      )}
    </span>
  );
}
