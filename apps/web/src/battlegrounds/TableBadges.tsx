// #10444: on a phone held upright a table portrait's keyword chips and marks stand in the corner
// beside the face, as a field card's do in its zone (`game/FieldBadges.tsx`), so the face keeps its
// whole width for the name, art and stats. Unlike that stack this badge holds marks only: a
// `BgCardView` names no activations, so there is no control to move. It draws the face's own marks
// (`keywordChips`' split, `BoardMarks`) and folds the rest into the face's "+n" unconditionally: a
// table portrait is always tiny, so there is no room to measure for. Its caller (`BgCard`,
// `WatchedShop`'s card, the drag ghost) renders it only on the phone portrait layout, as a sibling of
// the `aria-hidden` face span inside the card's own box; everywhere else the chips stay on the face.
// The drag ghost passes `foldOpens={false}` so its "+n" is a plain mark like the face's: the ghost
// draws inside an `aria-hidden` subtree that must hold no button (axe `aria-hidden-focus`).

import type { ReactElement } from "react";

import { keywordKey, type Keyword } from "@jackioh/shared";

import { KEYWORD_MARK } from "../cards/index.ts";
import { BoardMarks, boardMarksOf, hasBoardMarks } from "../cards/BoardMarks.tsx";
import { keywordChips } from "../cards/MinionFace.tsx";
import { formatNumber } from "../i18n/i18n.ts";
import FoldedKeywords from "../game/FoldedKeywords.tsx";
import type { FaceModel } from "../cards/index.ts";

import "./tableBadges.css";

export default function TableBadges({ face, foldOpens = true }: { face: FaceModel; foldOpens?: boolean }): ReactElement | null {
  // The Unit the table face draws this from (`TableFace.tsx`) wears no Armor, so the split is the
  // face's own: what it would draw as chips, and what it would fold.
  const { shown, folded } = keywordChips(face.keywords, 0);
  // A table portrait names no attacks: only Durability ever draws here.
  const marks = boardMarksOf(face.keywords, face.keywordWords);
  if (shown.length === 0 && folded.length === 0 && !hasBoardMarks(marks)) return null;
  // R1301, R4747000: a keyword is named in the face's words, which follow the face's order.
  const wordsOf = (keyword: Keyword): string => face.keywordWords[face.keywords.indexOf(keyword)] ?? keywordKey(keyword);
  return (
    <span className="table-badges">
      <BoardMarks {...marks} />
      {(shown.length > 0 || folded.length > 0) && (
        <span className="keywords">
          {shown.map((keyword, index) => (
            <span
              key={`${keywordKey(keyword)}-${index}`}
              className="keyword keyword-icon"
              role="img"
              aria-label={wordsOf(keyword)}
              data-keyword={keyword.kind}
              data-n={"n" in keyword ? keyword.n : undefined}
              title={wordsOf(keyword)}
            >
              {KEYWORD_MARK[keyword.kind]}
              {"n" in keyword && keyword.n !== undefined ? ` ${formatNumber(keyword.n)}` : ""}
            </span>
          ))}
          {folded.length > 0 &&
            (foldOpens ? (
              <FoldedKeywords words={folded.map(wordsOf)} join={face.keywordJoin} />
            ) : (
              <span className="cf-kw-more" role="img" aria-label={folded.map(wordsOf).join(face.keywordJoin)} title={folded.map(wordsOf).join(face.keywordJoin)}>
                +{formatNumber(folded.length)}
              </span>
            ))}
        </span>
      )}
    </span>
  );
}
