// The "+n" of a unit's folded keywords (R4747000: in the face's order), readable on touch (#6896). Like a
// modifier badge (ModifierBadge.tsx, #2321), the chip is a button whose press opens the whole list in a
// bubble: its `title` is a hover a finger never gets. The press stops at the chip and at the bubble: the
// card beneath takes a click to select or target (Card.tsx; its Enter and Space ignore a key pressed on a control inside it),
// and a React click crosses the portal to the card, so it stops here. Both places a fold draws use it: the face's own marks
// (cards/MinionFace.tsx) and the phone's stack beside the card (FieldBadges.tsx).

import type { ReactElement } from "react";

import { readerComma } from "../cards/chinese.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { TouchBubble } from "./badgeBubble.tsx";
import { useBubble } from "./useBubble.ts";

export function foldedBubbleTestid(): string {
  return "folded-keywords-full";
}

export default function FoldedKeywords({ words, join }: { words: readonly string[]; join: string }): ReactElement {
  const { at, open, bubbleId, badge, bubble, toggle, onBlur } = useBubble<HTMLButtonElement>();
  const list = words.join(join);
  const count = `+${formatNumber(words.length)}`;
  return (
    <>
      <button
        type="button"
        ref={badge}
        className="cf-kw-more"
        data-open={open ? "true" : undefined}
        // WCAG 2.5.3: the name holds the count the chip prints.
        aria-label={`${count}${readerComma()}${list}`}
        title={list}
        aria-expanded={open}
        aria-controls={open ? bubbleId : undefined}
        onClick={(event) => {
          event.stopPropagation();
          toggle();
        }}
        onBlur={onBlur}
      >
        {count}
      </button>
      <TouchBubble
        at={at}
        bubbleId={bubbleId}
        bubbleRef={bubble}
        testid={foldedBubbleTestid()}
        note={list}
        stopBubblePress
      />
    </>
  );
}
