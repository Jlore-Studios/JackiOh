// `/dungeon/stats` (DR14 part D, #2705): the route chunk's default export for part G's stats.

import type { ReactElement } from "react";

import { DungeonStats } from "./stats/DungeonStats.tsx";

export default function DungeonStatsPage(): ReactElement {
  return <DungeonStats />;
}
