// One off-face marks stack behind a phone held upright, drawn by the duel's field cards
// (`FieldBadges.tsx`) and by a Battlegrounds table's portraits (`battlegrounds/TableBadges.tsx`) alike.
// On so narrow a screen a field card's keyword marks and Activate control, and a table portrait's
// keyword marks and Durability, stand in the corner of the card's own zone or cell instead of sitting
// on its face, so the face keeps its whole width for the name, art, attack and health. The marks that
// do not fit fold into the face's "+n": the face's own cap (`keywordChips`) first, then as many more as
// the measure below finds the room cannot hold. The shared piece owns the wrapper span, `BoardMarks`,
// the ordered slice and the "+n"; each caller owns only its room measure (`overflows`, `boxOf`), its
// `most`, its chrome and its key. The two measures stay apart on purpose: the duel folds against a
// `max-height` over `.activate-control, .keyword, .cf-kw-more` (its `BoardMarks` are absolutely
// positioned outside the flow, board.css), while the table folds against the 2-D cell box over
// `.board-marks, .keyword, .cf-kw-more` (its marks are flex items, tableBadges.css). One `overflows`
// for both would mis-measure one side. R8394000: Durability and R9659001's attacks left ride beside
// the fold, outside the measure, as the callers pass them. The fold chrome differs by caller and stays
// a caller choice: the duel's "+n" is a `FoldedKeywords` button (a touch opens the list, #6896) and the
// table's is a plain mark (a table card is one press, nothing over it takes a tap, R2122000).

import { useRef, type ReactElement, type ReactNode } from "react";

import { keywordKey, type Keyword } from "@jackioh/shared";

import { KEYWORD_MARK } from "../cards/keywordMarks.ts";
import { BoardMarks, type BoardMarksProps } from "../cards/BoardMarks.tsx";
import { formatNumber } from "../i18n/i18n.ts";
import FoldedKeywords from "./FoldedKeywords.tsx";
import { useMarkRoom } from "./useMarkRoom.ts";

/**
 * One named keyword mark: the chip `KeywordIcons` (`cards/MinionFace.tsx`) draws on a face and this
 * stack draws beside one. `wordsOf` names the chip in the face's words; `hidden` marks the chips a
 * face names past its own cap (`data-chip="hidden"`, which cards.css hides); `blur` carries the
 * woozy-blurred treatment's mark, if any.
 */
export function KeywordMark({
  keyword,
  wordsOf,
  hidden = false,
  blur,
}: {
  keyword: Keyword;
  wordsOf: (keyword: Keyword) => string;
  hidden?: boolean;
  blur?: string;
}): ReactElement {
  return (
    <span
      className="keyword keyword-icon"
      role="img"
      aria-label={wordsOf(keyword)}
      data-keyword={keyword.kind}
      data-n={"n" in keyword ? keyword.n : undefined}
      data-chip={hidden ? "hidden" : undefined}
      data-woozy-blur={blur}
      title={wordsOf(keyword)}
    >
      {KEYWORD_MARK[keyword.kind]}
      {"n" in keyword && keyword.n !== undefined ? ` ${formatNumber(keyword.n)}` : ""}
    </span>
  );
}

/**
 * The "+n" where it opens nothing: a plain mark whose hover text lists the folded keywords. A face
 * that is the board's own card opens `FoldedKeywords` instead (#6896); everywhere else — a phone's
 * table portrait, a preview, the inspect sheet — the folded words read here and in the sheet.
 */
export function PlainFoldedKeywords({
  folded,
  wordsOf,
  join,
}: {
  /** The folded keywords, in face order. */
  folded: readonly Keyword[];
  /** Each in the face's words. */
  wordsOf: (keyword: Keyword) => string;
  /** What joins them. */
  join: string;
}): ReactElement | null {
  if (folded.length === 0) return null;
  return (
    <span className="cf-kw-more" role="img" aria-label={folded.map(wordsOf).join(join)} title={folded.map(wordsOf).join(join)}>
      +{formatNumber(folded.length)}
    </span>
  );
}

export type OffFaceMarksProps = {
  /** The wrapper's classes: the duel's `field-badges`, the table's `field-badges table-badges` (board.css and tableBadges.css key off them, as does the cost-hiding selector). */
  className: string;
  /** Every mark the stack may draw, in face order: the face's `shown`, then its `folded`. */
  chips: readonly Keyword[];
  /** How many of them the face itself draws before its "+n" (`keywordChips`' `shown.length`): the measure starts here. */
  most: number;
  /** Each chip in the face's words, in `chips`' order. */
  wordsOf: (keyword: Keyword) => string;
  /** What joins a folded list. */
  join: string;
  /** R8394000: the Durability and attacks-left marks, drawn beside the fold, outside the measure. */
  marks: BoardMarksProps;
  /** Whether a mark runs past the room (each caller's own measure). */
  overflows: (stack: HTMLElement) => boolean;
  /** The box whose size sets the room: the stack measures again when it changes size. */
  boxOf: (stack: HTMLElement) => Element | null;
  /** The "+n" is a button opening the folded list (#6896); off, it is the plain mark above (R2122000). */
  foldOpens: boolean;
  /** Chrome drawn before the marks, outside the measure and the fold (the duel's Activate control). */
  chrome?: ReactNode;
};

export function OffFaceMarks({ className, chips, most, wordsOf, join, marks, overflows, boxOf, foldOpens, chrome }: OffFaceMarksProps): ReactElement {
  const stack = useRef<HTMLSpanElement>(null);
  // The named marks drawn, from the face's own cap down to 0, where the "+n" alone stands for every mark. The "+n" is
  // never dropped while the stack has a mark to draw, as the duel's control is not, so the measure stops at 0 even if it still overflows.
  const room = useMarkRoom(stack, most, overflows, boxOf);
  const rest = chips.slice(room);
  return (
    <span className={className} ref={stack}>
      {chrome}
      <BoardMarks {...marks} />
      {chips.length > 0 && (
        <span className="keywords">
          {chips.slice(0, room).map((keyword, index) => (
            <KeywordMark key={`${keywordKey(keyword)}-${index}`} keyword={keyword} wordsOf={wordsOf} />
          ))}
          {rest.length > 0 &&
            (foldOpens ? <FoldedKeywords words={rest.map(wordsOf)} join={join} /> : <PlainFoldedKeywords folded={rest} wordsOf={wordsOf} join={join} />)}
        </span>
      )}
    </span>
  );
}
