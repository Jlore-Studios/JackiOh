// What the wait for an opponent says for itself: a mode's few lines, one at a time. They are company, not news, so a
// screen reader is told only the status beside them.

import { useState, type ReactElement } from "react";

import { useVisibleNow } from "../game/visibleNow.ts";
import { t } from "../i18n/i18n.ts";
import type { WaitingIn } from "../net/liveGame.ts";

/** In milliseconds: how long one line stays. */
export const WAITING_LINE_MS = 6000;

/** A mode's lines, worded at render. */
export function waitingLines(mode: WaitingIn): readonly string[] {
  switch (mode) {
    case "bo1":
      return [t("Polishing the sword…"), t("Practicing a poker face…"), t("Telling your deck it looks great…")];
    case "bo3":
      return [t("Dusting off the crown…"), t("Asking your decks to get along…"), t("Reminding the last deck it matters too…")];
    case "random":
      return [t("Shaking the dice…"), t("Dealing something questionable…"), t("Pretending this was the plan…")];
    case "jlards":
      return [t("Restocking the shop…"), t("Counting the Copper…"), t("Dusting off the Glory rewards…")];
    case "battlegrounds":
      return [t("Wiping down the table…"), t("Pulling up more chairs…"), t("Counting the gold twice…")];
  }
}

export function WaitingLine({ mode }: { mode: WaitingIn }): ReactElement {
  const [start] = useState(() => Date.now());
  const now = useVisibleNow(WAITING_LINE_MS);
  const lines = waitingLines(mode);
  const line = lines[Math.max(0, Math.floor((now - start) / WAITING_LINE_MS)) % lines.length] ?? "";
  return (
    <p key={line} className="waiting-line" aria-hidden="true">
      {line}
    </p>
  );
}
