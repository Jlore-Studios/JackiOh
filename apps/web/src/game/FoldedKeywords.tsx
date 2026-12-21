// The "+n" of a unit's folded keywords (R4747000: in the face's order), readable on touch (#6896). Like a
// modifier badge (ModifierBadge.tsx, #2321), the chip is a button whose press opens the whole list in a
// bubble: its `title` is a hover a finger never gets. The press stops at the chip and at the bubble: the
// card beneath takes a click to select or target (Card.tsx; its Enter and Space ignore a key pressed on a control inside it),
// and a React click crosses the portal to the card, so it stops here. Both places a fold draws use it: the face's own marks
// (cards/MinionFace.tsx) and the phone's stack beside the card (FieldBadges.tsx).

import type { ReactElement } from "react";
import { createPortal } from "react-dom";

import { formatNumber } from "../i18n/i18n.ts";
import { useBubble } from "./useBubble.ts";

export function foldedBubbleTestid(): string {
  return "folded-keywords-full";
}

export default function FoldedKeywords({ words, join, count }: { words: readonly string[]; join: string; count?: number }): ReactElement {
  const { at, open, bubbleId, badge, bubble, toggle, onBlur } = useBubble<HTMLButtonElement>();
  const list = words.join(join);
  // #8557: the phone's stack folds a unit's cost ahead of its keywords, naming it in the bubble while the
  // count stays the keywords' own (R4747000); a face's own fold names and counts the same words.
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
        onBlur={onBlur}
      >
        +{formatNumber(count ?? words.length)}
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
            >
              {list}
            </span>,
            document.body,
          )}
    </>
  );
}
