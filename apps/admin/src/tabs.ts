// Each tab is one file in `src/tabs/` exporting `tab`, found by Vite's glob, so a new view edits no other
// file. Only the open tab is mounted, so only its reads run.

import type { ComponentType } from "react";

import type { SectionProps } from "./section.ts";
import type { AdminMe } from "./types.ts";

export type TabProps = SectionProps & { me: AdminMe; onSignOut: () => void };

export type Tab = {
  /** The URL's hash (`#leaderboard`), so a reload keeps it. */
  id: string;
  label: string;
  /** Lowest first; the views to come take 1 to 49. */
  order: number;
  View: ComponentType<TabProps>;
  Tile?: ComponentType<TabProps>;
};

const FILES = import.meta.glob<Tab>("./tabs/*.tsx", { import: "tab", eager: true });

export const TABS: readonly Tab[] = Object.values(FILES).sort((a, b) => a.order - b.order);
