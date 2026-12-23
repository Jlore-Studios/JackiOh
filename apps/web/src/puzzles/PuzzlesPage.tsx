// The Puzzles screens (#8360, R8360002): `/puzzles` the hub, `/puzzles/infinite` one puzzle after another, and
// `/puzzles/daily` the Daily puzzle. One lazy chunk, behind `puzzlesServed()` until part 16 of #8351.

import type { ReactElement } from "react";

import { paths, usePathname } from "../net/navigate.ts";
import type { PracticePacing } from "../practice/config.ts";
import type { PracticeHost } from "../practice/host.ts";
import { DailyScreen } from "./DailyScreen.tsx";
import { HubScreen } from "./HubScreen.tsx";
import { InfiniteScreen } from "./InfiniteScreen.tsx";

export type PuzzlesPageProps = { hostFactory?: () => PracticeHost; pacing?: PracticePacing };

export default function PuzzlesPage({ hostFactory, pacing }: PuzzlesPageProps): ReactElement {
  const path = usePathname();
  if (path === paths.puzzlesInfinite) return <InfiniteScreen hostFactory={hostFactory} pacing={pacing} />;
  if (path === paths.puzzlesDaily) return <DailyScreen hostFactory={hostFactory} pacing={pacing} />;
  return <HubScreen />;
}
