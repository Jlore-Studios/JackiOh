// #2877: which board layout the hero tray is drawn in, followed live.
//
// The tray shows a per-layout allowance of chips (the `HERO_TRAY_*_COUNT` constants beside
// `PHONE_BAR_QUERY` in `config.ts`, CLAUDE.md rule 9), so the hook reads the same media queries
// the stylesheet does and re-renders its caller whenever one flips, in the `phoneBar.ts` pattern.
// It only says which layout is showing: every chip decides nothing (CLAUDE.md rule 7). A host
// without `matchMedia` reads desktop, which shows the most. #7300: through `mediaQuery.ts`'s lists.

import { useSyncExternalStore } from "react";

import {
  HERO_DESKTOP_QUERY,
  HERO_TABLET_QUERY,
  HERO_TRAY_DESKTOP_COUNT,
  HERO_TRAY_PHONE_COUNT,
  HERO_TRAY_TABLET_COUNT,
  PHONE_BAR_QUERY,
} from "./config.ts";
import { queryList, subscribeTo } from "./mediaQuery.ts";

export type HeroLayout = "desktop" | "tablet" | "phone";

/** Which layout the board is on now: phone first (it overlaps the tablet range), then desktop, else tablet. */
function currentLayout(): HeroLayout {
  const phone = queryList(PHONE_BAR_QUERY);
  const desktop = queryList(HERO_DESKTOP_QUERY);
  if (phone === null || desktop === null) return "desktop";
  if (phone.matches) return "phone";
  if (desktop.matches) return "desktop";
  return "tablet";
}

function subscribe(onChange: () => void): () => void {
  const unsubscribes = [PHONE_BAR_QUERY, HERO_DESKTOP_QUERY, HERO_TABLET_QUERY].map((text) => subscribeTo(text, onChange));
  return () => {
    for (const unsubscribe of unsubscribes) unsubscribe();
  };
}

/** The board's layout now, kept current by the media queries' `change` events. */
export function useHeroLayout(): HeroLayout {
  return useSyncExternalStore(subscribe, currentLayout, () => "desktop" as HeroLayout);
}

/** How many tray entries the caller's layout shows before the rest fold behind `+N`. */
export function useHeroTrayAllowance(): number {
  const layout = useHeroLayout();
  if (layout === "phone") return HERO_TRAY_PHONE_COUNT;
  if (layout === "desktop") return HERO_TRAY_DESKTOP_COUNT;
  return HERO_TRAY_TABLET_COUNT;
}
