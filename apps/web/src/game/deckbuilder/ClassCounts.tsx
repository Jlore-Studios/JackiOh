// R10929000: how many of the deck's cards each class has. It only tells: a deck may mix every class, so nothing here warns.
// The counts come from `classCounts` in filters.ts.

import type { ReactElement } from "react";

import { ClassMark } from "../../cards/ClassMark.tsx";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { classCounts } from "./filters.ts";
import { DECK_CLASSES } from "./testids.ts";

export default function ClassCounts({ cardIds }: { cardIds: readonly string[] }): ReactElement | null {
  const counts = classCounts(cardIds);
  if (counts.length === 0) return null;
  return (
    <ul className="db-classes" data-testid={DECK_CLASSES} aria-label={t("Cards by class")}>
      {counts.map(([cardClass, count]) => (
        <li key={cardClass} data-class={cardClass} data-count={String(count)}>
          <ClassMark cardClass={cardClass} /> <strong>{formatNumber(count)}</strong>
        </li>
      ))}
    </ul>
  );
}
