// One file per tab under `src/tabs/` exporting `tab`, found here by an eager
// glob and sorted by `order`, so a later part adds one file and nothing else.

import type { ComponentType } from "react";

import { Overview } from "./Overview.tsx";
import type { AdminApi } from "./api.ts";
import type { Run } from "./section.ts";
import type { AdminMe } from "./types.ts";

export type TabPanelProps = {
  api: AdminApi;
  me: AdminMe;
  onSignOut: () => void;
  revision: number;
  working: boolean;
  run: Run;
};

export type Tab = {
  id: string;
  title: string;
  order: number;
  Tile: ComponentType;
  Panel: ComponentType<TabPanelProps>;
};

function OverviewTile(): null {
  return null;
}

const overviewTab: Tab = { id: "overview", title: "Overview", order: 0, Tile: OverviewTile, Panel: Overview };

type TabModule = { tab: Tab };

const found = import.meta.glob<TabModule>("./tabs/*.tsx", { eager: true });

const globTabs = Object.values(found)
  .map((module) => module.tab)
  .sort((a, b) => a.order - b.order);

export const tabs: Tab[] = [overviewTab, ...globTabs];
