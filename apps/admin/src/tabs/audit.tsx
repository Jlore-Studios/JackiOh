// The Audit tab: `Audit.tsx`'s section alone.

import { Audit } from "../Audit.tsx";
import type { Tab } from "../tabs.ts";

export const tab: Tab = { id: "audit", label: "Audit", order: 80, View: Audit };
