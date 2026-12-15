// #7432: the complexity words; a tap reads their title's caveat in a bubble (ProficiencyStamp.tsx).

import type { ReactElement } from "react";
import { createPortal } from "react-dom";

import { t } from "../../i18n/i18n.ts";
import { BADGE_BUBBLE_TESTID } from "../../game/badgeBubble.tsx";
import { useBubble } from "../../game/useBubble.ts";
import type { Complexity } from "../../wire/generated/Complexity.ts";
import { complexityWords } from "./complexityWords.ts";
import { INSPECT_COMPLEXITY } from "./testids.ts";

export function ComplexityRating({ complexity }: { complexity: Complexity }): ReactElement {
  const { at, open, bubbleId, badge, bubble, toggle } = useBubble<HTMLSpanElement>();
  return (
    <>
      <span
        ref={badge}
        data-testid={INSPECT_COMPLEXITY}
        title={t("From the card's current script")}
        data-open={open ? "true" : undefined}
        onClick={(event) => {
          event.stopPropagation();
          toggle();
        }}
      >
        {complexityWords(complexity)}
      </span>
      {at === null
        ? null
        : createPortal(
            <span
              ref={bubble}
              id={bubbleId}
              className="modifier-full"
              data-testid={BADGE_BUBBLE_TESTID}
              role="note"
              tabIndex={-1}
              style={at}
              onClick={(event) => event.stopPropagation()}
            >
              {t("From the card's current script")}
            </span>,
            document.body,
          )}
    </>
  );
}
