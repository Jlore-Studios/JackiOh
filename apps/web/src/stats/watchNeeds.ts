// The faces of /stats that print a card as an older version had it, asking for that version's catalog (R4680000).

import { canWatchArt, whenNear } from "../cards/art/near.ts";

/**
 * R4680000: each element of `root` that names a catalog it needs asks for it once it nears the screen, at once
 * where nothing can watch the screen. Returns what stops the watching.
 */
export function watchNeeds(root: HTMLElement, onNeed: (version: string) => void): () => void {
  const stops = [...root.querySelectorAll<HTMLElement>("[data-needs]")].map((element) => {
    const version = element.dataset.needs ?? "";
    if (canWatchArt()) return whenNear(element, () => onNeed(version));
    onNeed(version);
    return () => undefined;
  });
  return () => {
    for (const stop of stops) stop();
  };
}
