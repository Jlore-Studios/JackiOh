// The tab title of a live 1v1, Duos or Battlegrounds board (#1792) and the Daily boards (#3727, #6480).
// Apart from `head.ts`, which has no React and no DOM.

import { useEffect } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { SITE_NAME, documentTitleFor, registerTitleOverride } from "./head.ts";

/** The tab reads "`words` · JackiOh" while the game is `waiting` on the player, else the title of `path`. */
export function useYourMoveTitle(waiting: boolean, path: string, words: string = t("Your turn")): void {
  const locale = useLocale();
  useEffect(() => {
    const title = (): string => `${words} · ${SITE_NAME}`;
    if (!waiting) {
      document.title = documentTitleFor(path);
      return undefined;
    }
    document.title = title();
    // #6765: the shell rewrites the title on a language switch after this effect ran; it reads this one then.
    return registerTitleOverride(title);
  }, [waiting, path, words, locale]);
}
