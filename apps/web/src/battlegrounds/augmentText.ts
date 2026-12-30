// What an augment says. One that grows says its number now, or from its least to its most where no player holds it (R9949000).

import type { BgAugment } from "@jackioh/run";

import { formatNumber, t } from "../i18n/i18n.ts";

export function augmentText({ id, text, scale }: BgAugment, now: Readonly<Record<string, number>> = {}): string {
  if (scale === undefined) return t(text);
  const all = now[id] === undefined ? [Math.min(...scale.n), Math.max(...scale.n)] : [now[id]];
  return t(text, { n: all.map((n) => formatNumber(n)).join("–") });
}
