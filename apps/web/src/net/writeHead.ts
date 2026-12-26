// The tab title, the one `<link rel="canonical">` and the `hreflang` alternates, written into the document: `main.tsx`'s `useDocumentHead`
// for every screen, and the Almanac for a card (R9231000), which it alone knows the name of. Apart from `head.ts`, which has
// no DOM, and from `main.tsx`, which a component spec that mounts a route must never reach (#7553).

import { alternatesFor, currentCanonicalFor, currentTitleFor } from "./head.ts";
import { chinesePathOf, hasChineseTwin, isChineseAddress } from "./navigate.ts";

/**
 * `path`'s title, canonical link and alternates: every route is served from one index.html, so a static canonical link would
 * point every route at `/`. They are removed on a missing page. `path` is the plain one the screens read; on a Chinese twin's
 * address the canonical is the twin's own (R9232000).
 */
export function writeHead(path: string): void {
  document.title = currentTitleFor(path);
  const href = currentCanonicalFor(path, isChineseAddress() && hasChineseTwin(path) ? chinesePathOf(path) : path);
  let link = document.head.querySelector<HTMLLinkElement>('link[rel="canonical"]');
  for (const alternate of document.head.querySelectorAll('link[rel="alternate"][hreflang]')) alternate.remove();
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
  for (const { hreflang, href: target } of alternatesFor(path)) {
    const alternate = document.createElement("link");
    alternate.rel = "alternate";
    alternate.hreflang = hreflang;
    alternate.href = target;
    document.head.append(alternate);
  }
}
