// The dashboard's tabs: one file per tab under `src/tabs/` exporting `tab`,
// found here by an eager glob and sorted by `order`, so a later part adds one
// file and nothing else. Overview (order 0) is the tile grid; the fixed tabs
// that follow keep orders 50 to 80, leaving 1 to 49 to the self-refreshing
// parts to come (#6023, #6025, #6026, #6028).

import type { ComponentType } from "react";

import { Overview } from "./Overview.tsx";
import type { AdminApi } from "./api.ts";
import type { Run } from "./section.ts";
import type { AdminMe } from "./types.ts";

/** What a tab's panel receives: every section's props plus who signed in. */
export type TabPanelProps = {
  api: AdminApi;
  me: AdminMe;
  onSignOut: () => void;
  revision: number;
  working: boolean;
  run: Run;
};

export type Tab = {
  /** The URL hash (`#/<id>`) and the `admin-tab-<id>` test id. */
  id: string;
  title: string;
  /** Overview 0, later self-refreshing parts 1 to 49, fixed tabs 50 and up. */
  order: number;
  /** The Overview tile that links to this tab (unused on Overview itself). */
  Tile: ComponentType;
  /** Mounted only while its tab is open, so only its reads issue. */
  Panel: ComponentType<TabPanelProps>;
};

function OverviewTile(): null {
  return null;
}

/** Overview is the tile grid, not a glob file, so later parts never touch its lines. */
const overviewTab: Tab = { id: "overview", title: "Overview", order: 0, Tile: OverviewTile, Panel: Overview };

type TabModule = { tab: Tab };

const found = import.meta.glob<TabModule>("./tabs/*.tsx", { eager: true });

const globTabs = Object.values(found)
  .map((module) => module.tab)
  .sort((a, b) => a.order - b.order);

export const tabs: Tab[] = [overviewTab, ...globTabs];
