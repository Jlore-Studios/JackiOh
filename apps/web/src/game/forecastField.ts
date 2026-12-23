// R3477000: the forecast a frame carries. It stands apart from `attackOutcome.ts` so the frame parsers
// (`net.ts`, `duos/socket.ts`), which the first load holds, do not pull in the board's move rules (#8811).

import type { CombatForecast } from "@jackioh/shared";

import { isRecord } from "../wire/json.ts";

/** A frame's `forecast` as the field a parsed frame holds: none when it carries none, as `economyField` does. */
export function forecastField(value: unknown): { forecast?: CombatForecast } {
  return isRecord(value) && Array.isArray(value.attacks) ? { forecast: value as unknown as CombatForecast } : {};
}
