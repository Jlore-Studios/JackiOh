// One deck's mana curve: a bar per cost bucket (0–5, 6+, X), as Hearthstone's deck list draws it.
// The counts come from `manaCurve` in filters.ts; this file only draws them.

import type { ReactElement } from "react";

import type { CatalogSnapshot } from "@jackioh/validator";

import { formatNumber, joined, t } from "../../i18n/i18n.ts";
import { COST_BUCKETS, manaCurve } from "./filters.ts";
import { DECK_CURVE } from "./testids.ts";

type ManaCurveProps = {
  cardIds: readonly string[];
  catalog: CatalogSnapshot;
};

/** The tallest bar fills the chart; an empty deck draws every bar empty rather than dividing by 0. */
const FULL_PERCENT = 100;

export default function ManaCurve({ cardIds, catalog }: ManaCurveProps): ReactElement {
  const counts = manaCurve(cardIds, catalog);
  const tallest = Math.max(1, ...COST_BUCKETS.map((bucket) => counts[bucket]));
  // R432's noun: "(2) Cost: 3".
  const summary = joined(COST_BUCKETS.map((bucket) => t("({cost}) Cost: {count}", { cost: bucket, count: formatNumber(counts[bucket]) })), t(", "));

  return (
    <div
      className="db-curve"
      data-testid={DECK_CURVE}
      role="img"
      aria-label={t("Mana curve. {summary}", { summary })}
    >
      {COST_BUCKETS.map((bucket) => {
        const count = counts[bucket];
        return (
          <span
            key={bucket}
            className="db-bar"
            data-bucket={bucket}
            data-count={String(count)}
          >
            <span className="db-bar-count">{count > 0 ? formatNumber(count) : ""}</span>
            <span className="db-bar-track">
              <span
                className="db-bar-fill"
                style={{ height: `${String((count / tallest) * FULL_PERCENT)}%` }}
              />
            </span>
            <span className="db-bar-label">{bucket}</span>
          </span>
        );
      })}
    </div>
  );
}
