// #10444: on a phone held upright a table portrait's keyword chips and marks stand in the corner
// beside the face, as a field card's do in its zone (`game/FieldBadges.tsx`), so the face keeps its
// whole width for the name, art and stats. Unlike that stack this badge holds marks only: a
// `BgCardView` names no activations, so there is no control to move. It draws the face's own marks
// (`keywordChips`' split, `BoardMarks`), and folds into the "+n" those the card's art has no room for
// (`useMarkRoom`, the duel's measure): a portrait is 35px wide on the narrowest phone, and a mark past its
// edge would lie over the card beside it. Its caller (`BgCard`,
// `WatchedShop`'s card, the drag ghost) renders it only on the phone portrait layout, as a sibling of
// the `aria-hidden` face span inside the card's own box; everywhere else the chips stay on the face.
// The drag ghost passes `foldOpens={false}` so its "+n" is a plain mark like the face's: the ghost
// draws inside an `aria-hidden` subtree that must hold no button (axe `aria-hidden-focus`). So is the "+n" of a card so
// small that it lies over the card's middle, which is the card's own tap (R2122000): a hold reads that card whole.

import { useLayoutEffect, useState, type ReactElement } from "react";

import { keywordKey, type Keyword } from "@jackioh/shared";

import { KEYWORD_MARK } from "../cards/index.ts";
import { BoardMarks, boardMarksOf, hasBoardMarks } from "../cards/BoardMarks.tsx";
import { keywordChips } from "../cards/MinionFace.tsx";
import { formatNumber } from "../i18n/i18n.ts";
import FoldedKeywords from "../game/FoldedKeywords.tsx";
import { SLACK_PX, useMarkRoom } from "../game/useMarkRoom.ts";
import type { FaceModel } from "../cards/index.ts";

import "./tableBadges.css";

/** Whether a mark ends past the badge's own box, the art between the card's gem and its name plate (tableBadges.css). */
function overflows(badge: HTMLElement): boolean {
  const room = badge.getBoundingClientRect();
  return [...badge.querySelectorAll(".keyword, .cf-kw-more, .board-marks")].some((mark) => {
    const box = mark.getBoundingClientRect();
    return box.bottom > room.bottom + SLACK_PX || box.right > room.right + SLACK_PX;
  });
}

/** Whether the "+n" lies over the middle of the card, the box the badge stands in. */
function coversMiddle(badge: HTMLElement): boolean {
  const more = badge.querySelector(".cf-kw-more")?.getBoundingClientRect();
  const card = badge.parentElement?.getBoundingClientRect();
  if (more === undefined || card === undefined) return false;
  const x = card.left + card.width / 2;
  const y = card.top + card.height / 2;
  return more.left <= x && x < more.right && more.top <= y && y < more.bottom;
}

type TableBadgesProps = { face: FaceModel; foldOpens?: boolean };

export default function TableBadges({ face, foldOpens = true }: TableBadgesProps): ReactElement | null {
  // The Unit the table face draws this from (`TableFace.tsx`) wears no Armor, so the split is the
  // face's own: what it would draw as chips, and what it would fold.
  const { shown, folded } = keywordChips(face.keywords, 0);
  // A table portrait names no attacks: only Durability ever draws here.
  const marks = boardMarksOf(face.keywords, face.keywordWords);
  if (shown.length === 0 && folded.length === 0 && !hasBoardMarks(marks)) return null;
  // Keyed by what it draws, so a change of it starts a fresh measure.
  return <Badge key={face.keywords.map(keywordKey).join("|")} face={face} foldOpens={foldOpens} chips={[...shown, ...folded]} drawn={shown.length} marks={marks} />;
}

function Badge({
  face,
  foldOpens,
  chips,
  drawn,
  marks,
}: Required<TableBadgesProps> & {
  /** Every chip the card may draw, in order: the face's `shown`, then its `folded`. */
  chips: readonly Keyword[];
  /** How many of them the face itself draws before its "+n". */
  drawn: number;
  marks: ReturnType<typeof boardMarksOf>;
}): ReactElement {
  const [badge, room, fit] = useMarkRoom(drawn, overflows);
  // The measure whose "+n" lies over the card's middle: a new one draws the button again and asks again.
  const [covering, setCovering] = useState<object | null>(null);
  useLayoutEffect(() => {
    if (badge.current !== null && coversMiddle(badge.current)) setCovering(fit);
  }, [badge, fit]);
  const opens = foldOpens && covering !== fit;
  // R1301, R4747000: a keyword is named in the face's words, which follow the face's order.
  const wordsOf = (keyword: Keyword): string => face.keywordWords[face.keywords.indexOf(keyword)] ?? keywordKey(keyword);
  const folded = chips.slice(room);
  const foldedWords = folded.map(wordsOf);
  return (
    <span className="table-badges" ref={badge}>
      {chips.length > 0 && (
        <span className="keywords">
          {chips.slice(0, room).map((keyword, index) => (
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
            (opens ? (
              <FoldedKeywords words={foldedWords} join={face.keywordJoin} />
            ) : (
              <span className="cf-kw-more" role="img" aria-label={foldedWords.join(face.keywordJoin)} title={foldedWords.join(face.keywordJoin)}>
                +{formatNumber(folded.length)}
              </span>
            ))}
        </span>
      )}
      <BoardMarks {...marks} />
    </span>
  );
}
