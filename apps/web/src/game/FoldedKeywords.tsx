// The "+n" of a unit's folded keywords (R4747000: in the face's order), readable on touch (#6896). Like a
// modifier badge (ModifierBadge.tsx, #2321), the chip is a button whose press opens the whole list in a
// bubble: its `title` is a hover a finger never gets. The press stops at the chip and at the bubble: the
// card beneath takes a click or Enter and Space to select or target (Card.tsx), and a React event crosses
// the portal to the card, so neither reaches it. Both places a fold draws use it: the face's own marks
// (cards/MinionFace.tsx) and the phone's stack beside the card (FieldBadges.tsx).

import type { KeyboardEvent, ReactElement } from "react";
import { createPortal } from "react-dom";

import { useBubble } from "./useBubble.ts";

export function foldedBubbleTestid(): string {
  return "folded-keywords-full";
}

/** Enter and Space are the card's own play keys (Card.tsx), and here the button's click. */
function stopPlayKeys(event: KeyboardEvent<HTMLElement>): void {
  if (event.key === "Enter" || event.key === " ") event.stopPropagation();
}

export default function FoldedKeywords({ words, join }: { words: readonly string[]; join: string }): ReactElement {
  const { at, open, bubbleId, badge, bubble, toggle, onBlur } = useBubble<HTMLButtonElement>();
  const list = words.join(join);
  return (
    <>
      <button
        type="button"
        ref={badge}
        className="cf-kw-more"
        data-open={open ? "true" : undefined}
        aria-label={list}
        title={list}
        aria-expanded={open}
        aria-controls={open ? bubbleId : undefined}
        onClick={(event) => {
          event.stopPropagation();
          toggle();
        }}
        onKeyDown={stopPlayKeys}
        onBlur={onBlur}
      >
        +{words.length}
      </button>
      {at === null
        ? null
        : createPortal(
            // tabIndex -1: a click on the bubble focuses it, so reading it is no blur that closes it.
            <span
              ref={bubble}
              id={bubbleId}
              className="modifier-full"
              data-testid={foldedBubbleTestid()}
              role="note"
              tabIndex={-1}
              style={at}
              onClick={(event) => event.stopPropagation()}
              onKeyDown={stopPlayKeys}
            >
              {list}
            </span>,
            document.body,
          )}
    </>
  );
}
