// A card's balance tier chip and adjusted win rate as /stats prints them (SPEC §9.11, R2777000, R3022000), shared
// by /stats' Cards tab and the card detail's Statistics panel (R3185000), so both read the same.

import type { ReactElement } from "react";
import type { CardTier } from "../wire/generated/CardTier.ts";

import "./tier.css";

/** R3022000: the tiers from the top, S (above the band, a nerf candidate) to F (below it, a buff candidate). */
const TIER_ORDER: readonly CardTier[] = ["S", "A", "B", "C", "D", "F"];

/** R3022000: a tier's place from the bottom, so a descending sort puts S first; -1 for none. */
export function tierRank(tier: CardTier | null | undefined): number {
  return tier ? TIER_ORDER.length - TIER_ORDER.indexOf(tier) : -1;
}

/** R2777000: an adjusted win rate to a tenth of a point, as it moves in tenths near 50%; "—" when there is none. */
export function adjustedText(rate: number | null | undefined): string {
  return typeof rate === "number" ? `${(rate * 100).toFixed(1)}%` : "—";
}

/** R6124000: a card's win rate as the card detail prints it, a whole percent ("54%"). */
export function winRateText(rate: number): string {
  return `${Math.round(rate * 100)}%`;
}

/** R4552001: a card's decisiveness as the plain swing it is, to a tenth of a point ("±14.2%"); "—" when there is none. */
export function decisivenessText(value: number | null | undefined): string {
  return typeof value === "number" ? `±${(value * 100).toFixed(1)}%` : "—";
}

/** R3022000: a card's tier chip, or "—" below the floor or from a server deployed before tiers. */
export function TierChip({ tier, testid }: { tier: CardTier | null | undefined; testid: string }): ReactElement {
  if (!tier) return <span data-testid={testid}>—</span>;
  return (
    <span className="stats-tier" data-tier={tier} data-testid={testid}>
      {tier}
    </span>
  );
}
