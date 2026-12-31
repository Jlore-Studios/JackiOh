// R10434000: the text of the static page this load was served (`apps/web/static-pages.ts`), taken out of `#root` before
// `createRoot` replaces it. `EngineGate` (main.tsx) draws it again when the engine does not load, so the page still says
// what it is about, to a player and to a search engine whose renderer cannot load a module this large.

import { currentPath, plainPathOf, stripTrailingSlashes } from "./navigate.ts";

export type StaticPage = {
  /** The plain path it was served at (`currentPath`): its text is no other screen's. */
  readonly path: string;
  readonly title: string;
  /** The language it is written in, which the reader's own may not be. */
  readonly lang: string;
  /** Its heading and first words: all of a card's page, and any other's down to its list of the site's pages. */
  readonly lead: readonly Node[];
  /** What follows that list, then the list itself. Empty on a card's page. */
  readonly rest: readonly Node[];
};

let served: StaticPage | null = null;

/**
 * Keeps the page in `host`, once per boot, before the first render and before the address loses a Chinese prefix.
 * Nothing is kept of a page whose canonical link does not name this address (the `noindex` page, the signed-in one),
 * nor of `/`, whose text sits deeper in `#root` and is never drawn by the client (R9367000).
 */
export function keepStaticPage(host: Element): void {
  served = null;
  const body = host.querySelector(":scope > .static-body");
  const canonical = document.head.querySelector<HTMLLinkElement>('link[rel="canonical"]');
  if (body === null || canonical === null) return;
  if (plainPathOf(stripTrailingSlashes(new URL(canonical.href).pathname)) !== currentPath()) return;
  const parts = [...body.childNodes];
  const nav = parts.findIndex((node) => node.nodeName === "NAV");
  served = {
    path: currentPath(),
    title: document.title,
    lang: document.documentElement.lang,
    lead: nav === -1 ? parts : parts.slice(0, nav),
    rest: nav === -1 ? [] : [...parts.slice(nav + 1), ...parts.slice(nav, nav + 1)],
  };
}

/** The static page served at `path`, or null when this load was served another one, or none. */
export function staticPageAt(path: string): StaticPage | null {
  return served?.path === path ? served : null;
}

/** Lets the page go: once the engine is in, no gate can fail again. */
export function dropStaticPage(): void {
  served = null;
}
