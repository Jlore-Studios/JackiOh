// A Stack pile opened as a wheel (#124, §3.2): its top card, then each card beneath in pile order,
// a face where the viewer may read it and a back where not (R10178000). The dialog borrows the inspect layer's modal behavior (focus trap,
// scrim and Escape dismiss, focus restore) and closes by the one ✕ at its top right (R3221000).

import { useRef, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { DialogClose } from "../../game/Dialog.tsx";
import { t } from "../../i18n/i18n.ts";
import { cardsWord } from "../../game/countWords.ts";
import type { FaceModel } from "../model.ts";
import { INSPECT_CLOSE, INSPECT_SCRIM } from "../inspect/testids.ts";
import { useModalOverlay } from "../inspect/store.ts";
import CardWheel, { type WheelItem } from "./CardWheel.tsx";

import "./wheel.css";

export const stackTestid = {
  sheet: "stack-sheet",
  title: "stack-title",
  count: "stack-count",
} as const;

/** What the sheet calls a card it may not name (R312's word for a back). */
export const STACK_UNKNOWN_NAME = "Unknown card";

export const STACK_TITLE = "Stack pile";

/** The words under each place on the wheel. */
export const STACK_NOTES = {
  top: "Top of pile",
  buried: "Buried",
  bottom: "Bottom of pile",
} as const;

/** R10178000: a card beneath the top that the viewer may read; `note` is said above its face when inspected. */
export type BeneathCard = { id: string; face: FaceModel; note?: string; noteDetail?: string };

export type StackSheetProps = {
  /** What the pile is, in words: "Stack pile". */
  title: string;
  /** The pile's top card, or null for a back on top (a face-down pile names nothing). */
  top: FaceModel | null;
  /** What a screen reader calls the top card. */
  topName: string;
  /** How many cards lie beneath it. */
  buried: number;
  /** Those cards, top first, `null` for one the viewer may not read; absent, each is a back. */
  beneath?: readonly (BeneathCard | null)[];
  onClose: () => void;
};

/** The wheel's items for a pile: its top, then each buried card, a back where nothing readable is listed. */
export function stackItems(
  top: FaceModel | null,
  topName: string,
  buried: number,
  beneath: readonly (BeneathCard | null)[] = [],
): WheelItem[] {
  const items: WheelItem[] = [{ key: "top", face: top, name: topName, note: t(STACK_NOTES.top) }];
  for (let k = 0; k < buried; k += 1) {
    const note = t(k === buried - 1 ? STACK_NOTES.bottom : STACK_NOTES.buried);
    const card = beneath[k] ?? null;
    if (card === null) {
      items.push({ key: `buried-${String(k)}`, face: null, name: t(STACK_UNKNOWN_NAME), note });
      continue;
    }
    // The inspect key is the pile's own: the board's card of the same id would open with it otherwise.
    const inspect = { key: `pile-${card.id}`, note: card.note, noteDetail: card.noteDetail };
    items.push({ key: `buried-${card.id}`, face: card.face, name: card.face.name, note, inspect });
  }
  return items;
}

export default function StackSheet({ title, top, topName, buried, beneath, onClose }: StackSheetProps): ReactElement {
  const closeButton = useRef<HTMLButtonElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  const items = stackItems(top, topName, buried, beneath);
  return createPortal(
    <div className="inspect-layer inspect-layer--list" {...modal.layerProps}>
      <div className="inspect-scrim" data-testid={INSPECT_SCRIM} aria-hidden="true" {...modal.dismissProps} />
      <div className="inspect-list-sheet stack-sheet" data-testid={stackTestid.sheet} role="dialog" aria-modal="true" aria-label={title}>
        <header className="stack-sheet-head">
          <h2 className="stack-sheet-title" data-testid={stackTestid.title}>
            {title}
          </h2>
          <span className="inspect-list-count" data-testid={stackTestid.count} data-count={items.length}>
            {cardsWord(items.length)}
          </span>
        </header>
        <CardWheel items={items} ariaLabel={title} />
        {/* R3221000: the one ✕ every dialog closes by, at the top right. */}
        <DialogClose buttonRef={closeButton} testid={INSPECT_CLOSE} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}
