// One of R169's modifier badges beside a hero, readable in full on touch (#2321). The rail beside the
// portrait gives a badge a few words at most (board.css's `max-width`), so a long label is cut with an
// ellipsis, and its `title` is a hover a touch screen never shows. So the badge is a button: a tap, a
// click, Enter or Space opens its whole label in a bubble beside it, laid on the page (the hero row
// clips, and a label wrapped in place would push the row apart). It adds no key handler: the board's
// are frozen (R2126000), and Enter and Space are the button's own click. The press stops at the badge,
// so it never reaches the hero's own click (an emote menu, R1449); an attack or a drag still lands on
// the portrait. It reads the label the view gives and nothing else (§10.8, CLAUDE.md rule 7).

import type { ReactElement } from "react";
import { createPortal } from "react-dom";

import type { ModifierView } from "@jackioh/shared";

import { t } from "../i18n/i18n.ts";
import { useBubble } from "./useBubble.ts";

export { bubblePlacement } from "./useBubble.ts";

export function modifierFullTestid(id: string): string {
  return `modifier-full-${id}`;
}

export function ModifierBadge({ modifier }: { modifier: ModifierView }): ReactElement {
  const label = t(modifier.label);
  const { at, open, bubbleId, badge, bubble, toggle, onBlur } = useBubble<HTMLButtonElement>();

  return (
    <>
      <button
        type="button"
        ref={badge}
        className="modifier-badge"
        data-modifier-id={modifier.id}
        data-open={open ? "true" : undefined}
        title={label}
        aria-expanded={open}
        aria-controls={open ? bubbleId : undefined}
        onClick={(event) => {
          event.stopPropagation();
          toggle();
        }}
        onBlur={onBlur}
      >
        {label}
      </button>
      {at === null
        ? null
        : createPortal(
            // tabIndex -1: a click on the bubble focuses it, so reading it is no blur that closes it.
            <span ref={bubble} id={bubbleId} className="modifier-full" data-testid={modifierFullTestid(modifier.id)} role="note" tabIndex={-1} style={at}>
              {label}
            </span>,
            document.body,
          )}
    </>
  );
}
