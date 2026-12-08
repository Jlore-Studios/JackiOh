// The dashboard's tabs after Overview (README.md, What it does). Each is one file in `src/tabs/` exporting
// `tab`, found here by Vite's glob, so a new view adds its file and edits no other: no two parts touch the
// same lines. Only the open tab is mounted, so only its reads run; a tab's `Tile` sits on Overview and reads
// only while Overview is open.

import type { ComponentType } from "react";

import type { SectionProps } from "./section.ts";
import type { AdminMe } from "./types.ts";

export type TabProps = SectionProps & { me: AdminMe; onSignOut: () => void };

export type Tab = {
  /** The URL's hash that opens it (`#leaderboard`), so a reload keeps it: lower-case words joined by `-`. */
  id: string;
  label: string;
  /** Its place in the bar, lowest first. The views to come take 1 to 49; Account is 50, Leaderboard 60, News 70, Audit 80. */
  order: number;
  View: ComponentType<TabProps>;
  /** Its tile on Overview, if it has one. */
  Tile?: ComponentType<TabProps>;
};

const FILES = import.meta.glob<Tab>("./tabs/*.tsx", { import: "tab", eager: true });

export const TABS: readonly Tab[] = Object.values(FILES).sort((a, b) => a.order - b.order);
