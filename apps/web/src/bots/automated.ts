// R7859002: the `automated` mark the server puts on a match's `portraits` and `loadouts` frames and on a
// replay's pages: by seat, which seats a bot token drives. The client reads it and decides nothing (rule 7).

import { isRecord } from "../wire/json.ts";

export type AutomatedSeats = Readonly<Record<"p1" | "p2", boolean>>;

/** The mark; absent, or a shape this client does not know, marks no seat. */
export function parseAutomated(raw: unknown): AutomatedSeats | null {
  if (!isRecord(raw) || typeof raw.p1 !== "boolean" || typeof raw.p2 !== "boolean") return null;
  return { p1: raw.p1, p2: raw.p2 };
}
