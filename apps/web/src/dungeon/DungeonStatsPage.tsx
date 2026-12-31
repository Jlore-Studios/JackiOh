// The Dungeon run's part of `/stats` (DR14 part D, #2705; R10561000): the chunk's default export for part G's stats.

import type { ReactElement, ReactNode } from "react";

import { DungeonStats } from "./stats/DungeonStats.tsx";

export default function DungeonStatsPage({ games }: { games?: ReactNode }): ReactElement {
  return <DungeonStats games={games} />;
}
