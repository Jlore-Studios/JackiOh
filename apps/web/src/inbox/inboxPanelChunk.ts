// #9059: the inbox sheet's chunk, owned by the bell. The sheet (`InboxPanel.tsx`, its Recent section) arrives the
// first time the inbox opens, prefetched when pointer, focus or touch shows interest on the bell. Only code is
// fetched, never game state (CLAUDE.md rule 7). This module never value-imports the panel file, so the entry keeps
// only the bell, its badge and its polling.

import { routeChunk } from "../routes/routeChunk.tsx";
import { readSession } from "../net/session.ts";
import { savingData } from "../net/saveData.ts";
import type { InboxPanelProps } from "./InboxPanel.tsx";

/** The sheet, drawn at once when its code is in, else through `lazy()`. */
export const inboxPanelChunk = routeChunk<InboxPanelProps>(() =>
  import("./InboxPanel.tsx").then((module) => ({ default: module.InboxPanel })),
);

/** The sheet's chunk once per page load, as `prefetchRoute` holds each route's. */
let prefetched = false;

/** Test seam: a new page. */
export function resetInboxPanelPrefetchForTests(): void {
  prefetched = false;
}

/**
 * #9059: intent on the bell starts the sheet's chunk, once per page load. Skipped while the browser asks to save
 * data (#4299), and with no session there is no inbox to open. A failure is the sheet's to report.
 */
export function prefetchInboxPanel(): void {
  if (prefetched) return;
  if (savingData()) return;
  if (readSession() === null) return;
  prefetched = true;
  void inboxPanelChunk.load().catch(() => undefined);
}
