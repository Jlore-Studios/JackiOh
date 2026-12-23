import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";

/** The run of days with a Daily puzzle solved, as it stands (R8360001). */
export function StreakWords({ streak, testId }: { streak: number; testId: string }): ReactElement {
  return (
    <p className="puzzles-streak" data-testid={testId} data-streak={streak}>
      {streak === 0
        ? t("No streak yet. Solve a Daily puzzle to start one.")
        : streak === 1
          ? t("Daily streak: {n} day", { n: formatNumber(streak) })
          : t("Daily streak: {n} days", { n: formatNumber(streak) })}
    </p>
  );
}
