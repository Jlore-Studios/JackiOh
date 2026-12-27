// R9586000: keeps the browser's page translation off what the client portals into `document.body` (card
// detail, prompts, dialogs, toasts), which no screen's root holds: `body` carries `translate="no"` while the
// path is a live screen's or a board is up, and loses it after.

import { useLayoutEffect } from "react";

import { useBoardShown } from "../game/boardShown.ts";
import { isLivePath } from "../net/navigate.ts";

export function NoTranslate({ path }: { path: string }): null {
  const board = useBoardShown();
  const off = isLivePath(path) || board;
  // A layout effect: the mark is there in the same commit as the screen, before a translator reads it.
  useLayoutEffect(() => {
    if (!off) return;
    document.body.setAttribute("translate", "no");
    return () => {
      document.body.removeAttribute("translate");
    };
  }, [off]);
  return null;
}
