// A rating and what a game did to it, as the leaderboard rounds them.

import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";

export function RatingMove({ before, after, testid }: { before: number; after: number; testid?: string }): ReactElement {
  const change = after - before;
  const signed = change > 0 ? `+${formatNumber(change)}` : change < 0 ? `−${formatNumber(-change)}` : formatNumber(0);
  return (
    <p className="bg-rated" data-testid={testid} data-change={change}>
      {t("Rating {rating}", { rating: formatNumber(after) })} <strong data-way={change > 0 ? "up" : change < 0 ? "down" : undefined}>{signed}</strong>
    </p>
  );
}
