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
//
// `TouchBubble` below is the one portal every board bubble renders (#8623): the title badges here, the
// modifier badge, the folded "+n", the choice-card set mark and the hero tray's overflow list. One
// component, so a fix to the portal lands everywhere at once; the badge keeps its own press path
// (this span passes the tap through, the buttons and the glyph stop it) and its own blur wiring.

import { type CSSProperties, type HTMLAttributes, type ReactElement, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";

import "./badgeBubble.css";
import { useBubble } from "./useBubble.ts";

type BadgeProps = Omit<HTMLAttributes<HTMLSpanElement>, "onClick"> & {
  /** The words the bubble shows: the ones the badge's `title` shows. */
  note: ReactNode;
};

/** The bubble's test id: one is open at a time, since a tap elsewhere closes it. */
export const BADGE_BUBBLE_TESTID = "badge-bubble";

type TouchBubbleProps = {
  /** The bubble's place while open, else null (`useBubble`'s `at`): null renders nothing. */
  at: CSSProperties | null;
  /** The bubble's id (`useBubble`'s `bubbleId`), named by a button badge's `aria-controls`. */
  bubbleId: string;
  /** The bubble's ref (`useBubble`'s `bubble`). */
  bubbleRef: RefObject<HTMLSpanElement | null>;
  /** The bubble's test id, kept per site (`badge-bubble`, `modifier-full-*`, the folded and tray lists). */
  testid: string;
  /** What the bubble shows: the caller's already-translated note, or the tray's rich entry list. No new strings. */
  note: ReactNode;
  /** The bubble's class, `modifier-full` unless the site adds its own (the tray's `hero-tray-list`). */
  className?: string;
  /**
   * Whether a press on the bubble stops there. The folded list and the choice-card set mark stop it,
   * or the press would cross the portal to the card beneath and select it or pick the option; the
   * other bubbles leave it alone, as they always did.
   */
  stopBubblePress?: boolean;
};

/**
 * The one touch bubble (#8623): a portal to the body at `useBubble`'s placed style, closed by its
 * outside-press/resize/scroll handling. The badge (its press path, its blur, its aria) stays per site.
 */
export function TouchBubble({
  at,
  bubbleId,
  bubbleRef,
  testid,
  note,
  className = "modifier-full",
  stopBubblePress = false,
}: TouchBubbleProps): ReactElement | null {
  if (at === null) return null;
  return createPortal(
    // tabIndex -1: a click on the bubble focuses it, so reading it is no blur that closes it
    // on the sites that close on blur.
    <span
      ref={bubbleRef}
      id={bubbleId}
      className={className}
      data-testid={testid}
      role="note"
      tabIndex={-1}
      style={at}
      onClick={stopBubblePress ? (event) => event.stopPropagation() : undefined}
    >
      {note}
    </span>,
    document.body,
  );
}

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
      <TouchBubble at={at} bubbleId={bubbleId} bubbleRef={bubble} testid={BADGE_BUBBLE_TESTID} note={note} />
    </>
  );
}
