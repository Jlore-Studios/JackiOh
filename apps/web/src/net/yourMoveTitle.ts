// The tab title of a live 1v1 or Duos board (#1792). Apart from `head.ts`, which has no React and no DOM.

import { useEffect } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { SITE_NAME, documentTitleFor, registerTitleOverride } from "./head.ts";

/** The tab reads "Your turn · JackiOh" while the game is `waiting` on the player, else the title of `path`. */
export function useYourMoveTitle(waiting: boolean, path: string): void {
  const locale = useLocale();
  useEffect(() => {
    const title = (): string => `${t("Your turn")} · ${SITE_NAME}`;
    if (!waiting) {
      document.title = documentTitleFor(path);
      return undefined;
    }
    document.title = title();
    // #6765: the shell rewrites the title on a language switch after this effect ran; it reads this one then.
    return registerTitleOverride(title);
  }, [waiting, path, locale]);
}
