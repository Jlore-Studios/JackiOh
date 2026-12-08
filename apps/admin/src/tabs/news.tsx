// The News tab: `News.tsx`'s section alone.

import { News } from "../News.tsx";
import type { Tab } from "../tabs.ts";

export const tab: Tab = { id: "news", label: "News", order: 70, View: News };
