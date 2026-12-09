import { Awake } from "../Awake.tsx";
import type { Tab } from "../tabs.ts";

/** Alone on its tab, its read is the only one out, and it wakes nothing (#6022). */
export const tab: Tab = { id: "server", label: "Server", order: 10, View: Awake };
