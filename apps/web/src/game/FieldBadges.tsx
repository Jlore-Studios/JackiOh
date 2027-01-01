// #2932, #3257: on a phone held upright a field card's Activate control and keyword marks stand in the
// top-left inner corner of the card's own zone instead of sitting on its face, so the face keeps its
// whole width for the name, art, attack and health (board.css, "Phone portrait"; the card is not made
// wider). The stack never leaves its zone: nothing of it reaches into the lane beside it. It may cover
// the card's art and its cost, whose gem board.css hides while a mark is there, and it shows no cost of its
// own (R8749000).
//
// The stack is a sibling of the card root, as the switch (`SwitchButton`, Card.tsx) is, so DEF's
// rotation never turns or moves it: it starts at the same corner in ATK and DEF. It stops above the
// card's name plate (board.css, `max-height`), or, for a DEF card, above the turned card, so it never
// covers the name, the attack or the health, and the marks that do not fit there fold into the face's
// "+n": the face's own cap (`keywordChips`) first, then as many more as the measure below finds the
// room cannot hold. The Activate control and, while the unit has a mark to draw, the "+n" always stay:
// where the room is shorter than they are (a DEF card on any phone), they hang over the turned card's
// top-left by the difference, which extends #3268's call on the control to the "+n", so a unit's marks
// never vanish with no sign. A named mark is drawn only where it fits. It draws view data only
// (CLAUDE.md rule 7): the control is `ActivateControls`, which decides nothing, and the marks are the
// face's own (`KeywordIcons`' markup, which cards.css styles by class). Card.tsx renders it only for a
// field card on the phone layout (`usePhonePortrait`); every other card keeps both on its face. R8394000: the Durability mark
// (`BoardMarks`) and R9659001's attacks left ride beside them, outside the measure and the fold. R9491000: the Death icon is not here: every layout
// draws it on the face, on the card's bottom edge (MinionFace.tsx).

import type { ReactElement } from "react";

import { keywordKey, type CardView, type Keyword, type UnitView } from "@jackioh/shared";

import { boardMarksOf, hasBoardMarks } from "../cards/BoardMarks.tsx";
import { keywordChips } from "../cards/MinionFace.tsx";
import ActivateControls from "./ActivateControl.tsx";
import { OffFaceMarks } from "./OffFaceMarks.tsx";
import type { AnimatingMap, ClickTarget, Highlight } from "./contract.ts";

/** What the stack holds: the Activate control and the keyword marks, each a flex item of it (board.css). */
const MARKS = ".activate-control, .keyword, .cf-kw-more";

/** Half a pixel of rounding in the layout does not count as running out. */
const SLACK_PX = 0.5;

/**
 * Whether a mark ends below the stack's `max-height` (board.css: the room above the name plate).
 * The marks' own boxes are read, not the stack's `scrollHeight`: the control's 44px press band
 * (activate.css) would inflate that. A layout with no `max-height` (jsdom has none) never overflows.
 */
function overflows(stack: HTMLElement): boolean {
  const room = parseFloat(getComputedStyle(stack).maxHeight);
  if (Number.isNaN(room)) return false;
  let bottom = 0;
  for (const mark of stack.querySelectorAll<HTMLElement>(MARKS)) bottom = Math.max(bottom, mark.offsetTop + mark.offsetHeight);
  return bottom > room + SLACK_PX;
}

/** A zone that changes size measures again. */
const zoneOf = (stack: HTMLElement): Element | null => stack.parentElement;

export type FieldBadgesProps = {
  /** The card as the view lists it: the `UnitView` of a unit, else the face-up `BackrowView`; its `activations` are the control's. */
  card: CardView;
  unit: UnitView | null | undefined;
  /** The face's keywords in the fixed line order (R4747000); `unit` stays for armor and position. */
  keywords: readonly Keyword[];
  /** The unit's keywords in the face's words, in order (`FaceModel.keywordWords`; R1301: a Chinese unit's are the table's). */
  words: readonly string[];
  /** What joins a list of them (`FaceModel.keywordJoin`). */
  join: string;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
};

export default function FieldBadges({ card, unit, keywords: faceKeywords, words, join, highlight, animating, onClick }: FieldBadgesProps): ReactElement | null {
  // A unit whose keywords the face draws as states (Taunt's frame, a Divine Shield's bubble) or that do nothing on the field has no mark to draw.
  // R4747000: the marks run in the face's order, not the view's arrival order.
  const { shown, folded } = keywordChips(faceKeywords, unit?.armor ?? 0);
  const activations = (card.activations ?? []).length;
  // R8394000: no chips.
  const marks = boardMarksOf(faceKeywords, words, unit?.attacks);
  if (activations === 0 && shown.length === 0 && folded.length === 0 && !hasBoardMarks(marks)) return null;
  const chips = [...shown, ...folded];
  // R1301, R4747000: a unit's keywords are named in the face's words (`words` follows the face's order).
  const wordsOf = (keyword: Keyword): string => words[faceKeywords.indexOf(keyword)] ?? keywordKey(keyword);
  // Keyed by what it draws, by the card's position (a DEF card's room is shorter, board.css) and by R9491000's raised name plate (a
  // Death unit with Armor, whose room is shorter too), so a change of any starts a fresh measure.
  const raised = unit?.hasDeath === true && unit.armor > 0;
  return (
    <OffFaceMarks
      key={`${unit?.position}:${raised}:${activations > 0}:${chips.map(keywordKey).join("|")}`}
      className="field-badges"
      // A backrow card draws no keyword chips (its marks, if any, are icons): the measure and the fold still start at the face's cap.
      chips={unit != null ? chips : []}
      most={shown.length}
      wordsOf={wordsOf}
      join={join}
      marks={marks}
      overflows={overflows}
      boxOf={zoneOf}
      foldOpens
      chrome={<ActivateControls card={card} highlight={highlight} animating={animating} onClick={onClick} />}
    />
  );
}
