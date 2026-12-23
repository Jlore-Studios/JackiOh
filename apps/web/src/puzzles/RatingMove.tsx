// A puzzle rating's move after a rated attempt (§17.9): shown as a number, unlike the ladder's (R8356002).

import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import type { RatingMove as Move } from "../net/puzzles.ts";
import { puzzleTestid } from "./testids.ts";

function changeWords(change: number): string {
  if (change > 0) return t("up {n}", { n: formatNumber(change) });
  if (change < 0) return t("down {n}", { n: formatNumber(-change) });
  return t("no change");
}

export function RatingMove({ move }: { move: Move }): ReactElement {
  const change = move.after - move.before;
  return (
    <p className="puzzle-move" data-testid={puzzleTestid.move} data-change={change > 0 ? "up" : change < 0 ? "down" : "none"}>
      {t("Your puzzle rating: {before} → {after} ({change})", {
        before: formatNumber(move.before),
        after: formatNumber(move.after),
        change: changeWords(change),
      })}
    </p>
  );
}
