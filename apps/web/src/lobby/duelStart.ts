import type { FormatPick } from "@jackioh/shared";

import { readPlayFormat } from "../game/playFormat.ts";
import { complexityField, readComplexity } from "../jlards/complexity.ts";
import type { QueueMode } from "../net/api.ts";
import { cardFormatField } from "./api.ts";

/** R6371000, R10807001: a 1v1 lobby's settings as its mode is picked: All random starts on the device's Format pick,
 * Jlore Jlards on its level, and the other modes take neither. */
export function duelStart(mode: QueueMode): { mode: QueueMode; cardFormat?: FormatPick; complexity?: number } {
  if (mode === "random") return { mode, ...cardFormatField(readPlayFormat()) };
  return mode === "jlards" ? { mode, ...complexityField(readComplexity()) } : { mode };
}
