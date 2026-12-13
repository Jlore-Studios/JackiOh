// A badge whose meaning only a hover `title` explained, readable on touch (#6988). A tap on it opens
// the same words in a bubble beside it, laid on the page by ModifierBadge's `bubblePlacement` and
// closed the way ModifierBadge's bubble is: a tap anywhere else, a resize or a scroll. The badge is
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
// - The blocked Offer-draw label: its short form is visible, and its button stays dead by test.
// It reads the label its caller gives and nothing else (§10.8, CLAUDE.md rule 7).

import { useEffect, useId, useRef, useState, type CSSProperties, type HTMLAttributes, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { bubblePlacement } from "./ModifierBadge.tsx";

type BadgeProps = Omit<HTMLAttributes<HTMLSpanElement>, "onClick"> & {
  /** The words the bubble shows: the ones the badge's `title` shows. */
  note: string;
};

/** The bubble's test id: one is open at a time, since a tap elsewhere closes it. */
export const BADGE_BUBBLE_TESTID = "badge-bubble";

export function BadgeBubble({ note, children, ...rest }: BadgeProps): ReactElement {
  const [at, setAt] = useState<CSSProperties | null>(null);
  const bubbleId = useId();
  const badge = useRef<HTMLSpanElement>(null);
  const bubble = useRef<HTMLSpanElement>(null);
  const open = at !== null;

  useEffect(() => {
    if (!open) return;
    function close(): void {
      setAt(null);
    }
    function onPointer(event: PointerEvent): void {
      if (!(event.target instanceof Node)) return;
      if (badge.current?.contains(event.target) === true || bubble.current?.contains(event.target) === true) return;
      close();
    }
    window.addEventListener("pointerdown", onPointer);
    // The bubble is placed once; a scroll or a resize would leave it behind, so it goes.
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
    };
  }, [open]);

  return (
    <>
      <span
        {...rest}
        ref={badge}
        data-open={open ? "true" : undefined}
        data-tap-note="true"
        onClick={() => {
          const rect = badge.current?.getBoundingClientRect();
          setAt(open || rect === undefined ? null : bubblePlacement(rect));
        }}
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
