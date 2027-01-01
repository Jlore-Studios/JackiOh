// The one opponent-owes-a-pick line every waiting notice reads (the prompt scrims'
// mid-game wait, the mulligan waits, and the series picker's wait), so the mid-game,
// mulligan and series waits never read two ways at once (#10676). A leaf: it imports
// only `i18n`, so the game bundle pulls nothing new. Call at render: `t()` looks the
// language up per call, so a locale switch still shows. The key stays the one the
// majority of the six sites already used.

import { t } from "../i18n/i18n.ts";

/** The opponent still owes a pick: "Your opponent is choosing…". */
export function opponentChoosingWords(): string {
  return t("Your opponent is choosing…");
}
