// A tier as one star with its number on it, wherever one stands alone: a seat's, a survivor's.

import type { ReactElement } from "react";

import { formatNumber } from "../i18n/i18n.ts";
import { STAR_PATH } from "./star.ts";
import "./tierStar.css";

/** `className` places it. */
export function TierStar({ tier, className }: { tier: number; className: string }): ReactElement {
  return (
    <span className={`bg-tier-star ${className}`}>
      <svg viewBox="-1 -1 2 2" aria-hidden="true">
        <path d={STAR_PATH} />
      </svg>
      <b>{formatNumber(tier)}</b>
    </span>
  );
}
