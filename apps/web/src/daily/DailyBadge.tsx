// The count of daily games waiting on the player (#3727), drawn only when one waits.

import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";

import "./daily.css";

export function DailyBadge({ count, testid }: { count: number; testid: string }): ReactElement | null {
  if (count <= 0) return null;
  return (
    <span className="daily-badge" data-testid={testid} aria-label={t("{count} waiting on you", { count: formatNumber(count) })}>
      {formatNumber(count)}
    </span>
  );
}
