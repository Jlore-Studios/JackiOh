// #10444: on a phone held upright a table portrait's keyword marks and Durability stand in the corner of the card's own
// cell instead of on its face, as a duel's do (`game/FieldBadges.tsx`). They are plain marks: a card here is a few dozen
// pixels wide and the whole of it is one press, so nothing over it takes a tap of its own (R2122000), and a hold or a
// hover on the card reads every keyword, the folded ones too. R9491000: the Death skull stays on the card's edge.

import type { ReactElement } from "react";

import { keywordKey, type Keyword } from "@jackioh/shared";

import { boardMarksOf, hasBoardMarks } from "../cards/BoardMarks.tsx";
import { keywordChips } from "../cards/MinionFace.tsx";
import type { FaceModel } from "../cards/index.ts";
import { OffFaceMarks } from "../game/OffFaceMarks.tsx";
import "./tableBadges.css";

/** Half a pixel of rounding in the layout does not count as running out. */
const SLACK_PX = 0.5;

/** Whether a mark runs past the box tableBadges.css gives them. Offsets, since a card of the shop is moved by transforms. */
function overflows(box: HTMLElement): boolean {
  return [...box.querySelectorAll<HTMLElement>(".board-marks, .keyword, .cf-kw-more")].some(
    (mark) => mark.offsetLeft + mark.offsetWidth > box.clientWidth + SLACK_PX || mark.offsetTop + mark.offsetHeight > box.clientHeight + SLACK_PX,
  );
}

const itself = (box: HTMLElement): Element => box;

export function TableBadges({ face }: { face: FaceModel }): ReactElement | null {
  // Only a Unit's face draws chips; a backrow card's draws its Durability alone (R8394000).
  const { shown, folded } = face.type === "Unit" ? keywordChips(face.keywords, 0) : { shown: [], folded: [] };
  const chips = [...shown, ...folded];
  const marks = boardMarksOf(face.keywords, face.keywordWords);
  if (chips.length === 0 && !hasBoardMarks(marks)) return null;
  const wordsOf = (keyword: Keyword): string => face.keywordWords[face.keywords.indexOf(keyword)] ?? keywordKey(keyword);
  return (
    <OffFaceMarks
      key={chips.map(keywordKey).join("|")}
      className="field-badges table-badges"
      chips={chips}
      most={shown.length}
      wordsOf={wordsOf}
      join={face.keywordJoin}
      marks={marks}
      overflows={overflows}
      boxOf={itself}
      foldOpens={false}
    />
  );
}
