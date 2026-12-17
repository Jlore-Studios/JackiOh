// The turn words every seat-facing spot says (the turn plate in Board.tsx, End turn's
// sunk branch there, and the banner fallbacks in Game.tsx), read off the view alone so the
// three can never drift apart. Call at render: `t()` looks the language up per call, so a
// locale switch still shows. The keys stay the same ones each caller used before.

import type { PlayerView } from "@jackioh/shared";

import { t } from "../i18n/i18n.ts";

/** Whose turn the view says it is: "Game over", "Mulligan", "Your turn" or "Opponent's turn". */
export function turnWords(view: PlayerView): string {
  if (view.result !== null) return t("Game over");
  if (view.phase === "mulligan") return t("Mulligan");
  return view.active === view.viewer ? t("Your turn") : t("Opponent's turn");
}
