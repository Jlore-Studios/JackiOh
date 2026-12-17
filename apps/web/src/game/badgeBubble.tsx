// A badge whose meaning only a hover `title` explained, readable on touch (#6988). A tap on it opens
// the same words in a bubble beside it, laid on the page and closed by `useBubble`, the hook ModifierBadge's
// bubble and the +n fold use: a tap anywhere else, a resize or a scroll. The badge is
// a span, not a control: it takes no tab stop and no key, so the keyboard behaves as it did, and the
// hover `title` stays as it was. The tap is not stopped: it explains and then goes on to the card,
// hand card or zone the badge sits on, whose press path is what it was (a click on a badge reaches the
// card it is a child of, as Card.tsx and countered.css say), rather than a second control.
//
// What it leaves alone, each with its touch path already:
// - Tallies: spelled out in the inspect sheet.
// - CardMarks, the Face-down and Reveal-at tags and the Rift badge: their words are printed.
// - The modifier badge (ModifierBadge.tsx) and the +n keyword fold (#6943): their own bubbles.
// - Glossary terms: a long press (TermTip.tsx).
// - The blocked Offer-draw label: its button stays dead by test, so its wrapper is a BadgeBubble (Board.tsx).
// It reads the label its caller gives and nothing else (§10.8, CLAUDE.md rule 7).

import { type HTMLAttributes, type ReactElement } from "react";
import { createPortal } from "react-dom";

import "./badgeBubble.css";
import { useBubble } from "./useBubble.ts";

type BadgeProps = Omit<HTMLAttributes<HTMLSpanElement>, "onClick"> & {
  /** The words the bubble shows: the ones the badge's `title` shows. */
  note: string;
};

/** The bubble's test id: one is open at a time, since a tap elsewhere closes it. */
export const BADGE_BUBBLE_TESTID = "badge-bubble";

export function BadgeBubble({ note, children, ...rest }: BadgeProps): ReactElement {
  const { at, open, bubbleId, badge, bubble, toggle } = useBubble<HTMLSpanElement>();

  return (
    <>
      <span
        {...rest}
        ref={badge}
        data-open={open ? "true" : undefined}
        data-tap-note="true"
        onClick={toggle}
      >
        {children}
      </span>
      {at === null
        ? null
        : createPortal(
            <span ref={bubble} id={bubbleId} className="modifier-full" data-testid={BADGE_BUBBLE_TESTID} role="note" style={at}>
              {note}
            </span>,
            document.body,
          )}
    </>
  );
}
