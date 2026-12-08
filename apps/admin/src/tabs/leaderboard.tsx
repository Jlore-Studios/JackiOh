// The Leaderboard tab: `Leaderboard.tsx`'s section alone.

import { Leaderboard } from "../Leaderboard.tsx";
import type { Tab } from "../tabs.ts";

export const tab: Tab = { id: "leaderboard", label: "Leaderboard", order: 60, View: Leaderboard };
