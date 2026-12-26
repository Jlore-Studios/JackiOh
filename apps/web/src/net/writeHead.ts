// The tab title and the one `<link rel="canonical">`, written into the document: `main.tsx`'s `useDocumentHead` for
// every screen, and the Almanac for a card (R9231000), which it alone knows the name of. Apart from `head.ts`, which has
// no DOM, and from `main.tsx`, which a component spec that mounts a route must never reach (#7553).

import { currentCanonicalFor, currentTitleFor } from "./head.ts";

/**
 * `path`'s title and canonical link: every route is served from one index.html, so a static canonical link would point
 * every route at `/`. The link is removed on a missing page.
 */
export function writeHead(path: string): void {
  document.title = currentTitleFor(path);
  const href = currentCanonicalFor(path);
  let link = document.head.querySelector<HTMLLinkElement>('link[rel="canonical"]');
  if (href === null) {
    link?.remove();
    return;
  }
  if (link === null) {
    link = document.createElement("link");
    link.rel = "canonical";
    document.head.append(link);
  }
  link.href = href;
}
