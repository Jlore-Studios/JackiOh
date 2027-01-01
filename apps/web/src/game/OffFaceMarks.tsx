// The off-face marks stack of a phone held upright, drawn by the duel's field cards (`FieldBadges.tsx`)
// and by a Battlegrounds table's portraits (`battlegrounds/TableBadges.tsx`) alike: a field card's
// keyword marks and Activate control, and a table portrait's keyword marks and Durability, stand in the
// corner of the card's own zone or cell, so the face keeps its whole width for the name, art, attack and
// health. The marks that do not fit fold into the "+n" (`KeywordIcons`, cards/MinionFace.tsx): the
// face's own cap (`keywordChips`) first, then as many more as the measure finds the room cannot hold.
// This piece owns the wrapper span, `BoardMarks` and the fold; each caller owns its room measure
// (`overflows`, `boxOf`), its `most`, its chrome and its key. The two measures stay apart on purpose:
// the duel folds against a `max-height` (its `BoardMarks` stand outside the flow, board.css), the table
// against the 2-D cell box (its marks are flex items, tableBadges.css). R8394000: Durability and
// R9659001's attacks left ride beside the fold, outside it.

import { useRef, type ComponentProps, type ReactElement, type ReactNode } from "react";

import { BoardMarks, type BoardMarksProps } from "../cards/BoardMarks.tsx";
import { KeywordIcons } from "../cards/MinionFace.tsx";
import { useMarkRoom } from "./useMarkRoom.ts";

export type OffFaceMarksProps = {
  /** The wrapper's classes: board.css and tableBadges.css key off them. */
  className: string;
  /** How many marks the face itself names before its "+n" (`keywordChips`' `shown.length`): the measure starts here. */
  most: number;
  /** The keyword marks and their fold, or null where there is no mark to draw. */
  icons: Omit<ComponentProps<typeof KeywordIcons>, "most"> | null;
  /** R8394000: the Durability and attacks-left marks, drawn beside the fold, outside it. */
  marks: BoardMarksProps;
  /** Whether a mark runs past the room (each caller's own measure). */
  overflows: (stack: HTMLElement) => boolean;
  /** The box whose size sets the room: the stack measures again when it changes size. */
  boxOf: (stack: HTMLElement) => Element | null;
  /** Chrome drawn before the marks, never folded (the duel's Activate control). */
  chrome?: ReactNode;
};

export function OffFaceMarks({ className, most, icons, marks, overflows, boxOf, chrome }: OffFaceMarksProps): ReactElement {
  const stack = useRef<HTMLSpanElement>(null);
  // From the face's own cap down to 0, where the "+n" alone stands for every mark. The "+n" is never dropped while the
  // stack has a mark to draw, as the duel's control is not, so the measure stops at 0 even if it still overflows.
  const room = useMarkRoom(stack, most, overflows, boxOf);
  return (
    <span className={className} ref={stack}>
      {chrome}
      <BoardMarks {...marks} />
      {icons !== null && <KeywordIcons {...icons} most={room} />}
    </span>
  );
}
