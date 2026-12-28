// R8394000: the Death and Durability icons, board-only marks apart from the keyword chips (no slot, no "+n").
// R9491000: they are drawn apart from each other. Death is a large skull on the card's bottom edge (`DeathMark`, outside
// the face's clipped box, on every layout); Durability stays the small mark on the face, or in a phone's field badges.
// R9659001: beside it, the attacks left on a Unit with more than one a turn.

import type { ReactElement } from "react";

import type { AttacksView, Keyword } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";

/** The Durability left, from the card's keywords (R5236031); null without. */
export function durabilityOf(keywords: readonly Keyword[]): { keyword: Keyword; left: number } | null {
  for (const keyword of keywords) if (keyword.kind === "Durability") return { keyword, left: keyword.n };
  return null;
}

/** The marks' props, from the face's keywords and their words and, for a Unit, the view's `attacks`. */
export function boardMarksOf(keywords: readonly Keyword[], words: readonly string[], attacks?: AttacksView | null): BoardMarksProps {
  const found = durabilityOf(keywords);
  return {
    durability: found === null ? null : found.left,
    durabilityWords: found === null ? undefined : words[keywords.indexOf(found.keyword)],
    attacks: attacks ?? null,
  };
}

export type BoardMarksProps = {
  /** The Durability left (`durabilityOf`), or null for a card without Durability. */
  durability: number | null;
  /** "Durability 2" in the face's words (R1301). */
  durabilityWords?: string;
  /** R9659001: the attacks left, as the view sends them; null for a card that attacks once a turn or never. */
  attacks: AttacksView | null;
};

/** Whether any mark is drawn. */
export const hasBoardMarks = ({ durability, attacks }: BoardMarksProps): boolean => durability !== null || attacks !== null;

/** R9659001: the count in words, the mark's own and the inspect sheet's. */
export const attacksLeftWords = ({ left, of }: AttacksView): string => t("Attacks left: {left} of {of}", { left: formatNumber(left), of: formatNumber(of) });

export function BoardMarks(props: BoardMarksProps): ReactElement | null {
  if (!hasBoardMarks(props)) return null;
  const { durability, durabilityWords, attacks } = props;
  const durabilityLabel = durabilityWords ?? `Durability ${formatNumber(durability ?? 0)}`;
  const attacksLabel = attacks === null ? "" : attacksLeftWords(attacks);
  return (
    <span className="board-marks">
      {durability === null ? null : (
        <span className="board-mark" data-mark="durability" data-n={durability} role="img" aria-label={durabilityLabel} title={durabilityLabel}>
          <Icon name="tools" />
          <span aria-hidden="true" className="board-mark-n">
            {formatNumber(durability)}
          </span>
        </span>
      )}
      {attacks === null ? null : (
        <span className="board-mark" data-mark="attacks" data-n={attacks.left} data-of={attacks.of} role="img" aria-label={attacksLabel} title={attacksLabel}>
          <Icon name="swords" />
          <span aria-hidden="true" className="board-mark-n">
            {formatNumber(attacks.left)}
          </span>
        </span>
      )}
    </span>
  );
}

/**
 * R9491000: the Death icon of a Unit whose view says `hasDeath`. Its wrapper covers the whole face and is a size
 * container (cards.css), so the skull is sized from the card, and MinionFace draws it outside `.cf-scale`, which clips.
 */
export function DeathMark(): ReactElement {
  return (
    <span className="board-marks board-marks--death">
      <span className="board-mark" data-mark="death" role="img" aria-label={t("Death")} title={t("Death")}>
        <DeathSkull />
      </span>
    </span>
  );
}

/**
 * R9491000: a solid skull, not the icon set's line glyph (icons/Icon.tsx), which the other screens keep: at a board
 * card's size only a filled shape reads. The viewBox is the drawn shape's own, stroke included, so the mark's box is
 * the skull's; cards.css colors it.
 */
function DeathSkull(): ReactElement {
  return (
    <svg viewBox="0 0 16 17" aria-hidden="true" focusable="false">
      <path className="death-skull-bone" d="M8 1C4.1 1 1 3.8 1 7.6c0 2.1.9 3.6 2.4 4.6V15a1 1 0 0 0 1 1h7.2a1 1 0 0 0 1-1v-2.8c1.5-1 2.4-2.5 2.4-4.6C15 3.8 11.9 1 8 1z" />
      <path className="death-skull-hollow" d="M3.4 8a1.9 1.9 0 1 0 3.8 0a1.9 1.9 0 1 0-3.8 0zM8.8 8a1.9 1.9 0 1 0 3.8 0a1.9 1.9 0 1 0-3.8 0zM8 10l1.2 2.2H6.8z" />
      <path className="death-skull-teeth" d="M6.3 16v-2.4M9.7 16v-2.4" />
    </svg>
  );
}
