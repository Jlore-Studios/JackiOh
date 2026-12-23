// The Daily puzzle's days, `YYYY-MM-DD` in UTC as the server names them (§17.10).

import { MS_PER_DAY } from "./config.ts";

const DAY_PATTERN = /^\d{4}-\d{2}-\d{2}$/u;

export function utcDay(at: number): string {
  return new Date(at).toISOString().slice(0, "YYYY-MM-DD".length);
}

function startOf(day: string): number {
  return Date.parse(`${day}T00:00:00.000Z`);
}

export function dayBefore(day: string, days: number): string {
  return utcDay(startOf(day) - days * MS_PER_DAY);
}

/** When `day` ends, epoch ms. */
export function endOfDay(day: string): number {
  return startOf(day) + MS_PER_DAY;
}

/** The day an address names, or null for no real one: `2026-02-31` reads back as another day. */
export function realDay(raw: string | null): string | null {
  if (raw === null || !DAY_PATTERN.test(raw) || Number.isNaN(startOf(raw))) return null;
  return utcDay(startOf(raw)) === raw ? raw : null;
}
