// R9260002: a Battlegrounds tier in the cost gem's place. A large face counts it in stars, a small one prints it in one
// star (cards.css picks by the face's size).

import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";

/** A star of radius 1 around 0, 0. */
export const STAR_PATH = "M0 -1L.29 -.4L.95 -.31L.48 .15L.59 .81L0 .5L-.59 .81L-.48 .15L-.95 -.31L-.29 -.4Z";

type Spot = readonly [x: number, y: number];

/** Where the stars of each tier stand on a badge of 24 by 24, and their radius. */
const STARS: readonly { radius: number; at: readonly Spot[] }[] = [
  { radius: 7, at: [[12, 12.5]] },
  { radius: 4.9, at: [[7.4, 12.5], [16.6, 12.5]] },
  { radius: 4.6, at: [[12, 7.8], [7.3, 15.8], [16.7, 15.8]] },
  { radius: 4.3, at: [[7.7, 8], [16.3, 8], [7.7, 16.6], [16.3, 16.6]] },
  { radius: 3.9, at: [[7.2, 6.9], [16.8, 6.9], [12, 12.2], [7.2, 17.6], [16.8, 17.6]] },
  { radius: 3.8, at: [[7.9, 5.4], [16.1, 5.4], [7.9, 12.2], [16.1, 12.2], [7.9, 19], [16.1, 19]] },
];

const spot = (radius: number, [x, y]: Spot): string => `translate(${String(x)} ${String(y)}) scale(${String(radius)})`;

export function TierGem({ tier }: { tier: number }): ReactElement {
  const stars = STARS[tier - 1];
  return (
    <span className="cf-tier" role="img" aria-label={t("Tier {tier}", { tier: formatNumber(tier) })}>
      <svg className="cf-tier-badge" viewBox="0 0 24 24" aria-hidden="true">
        <path className="cf-tier-plate" d="M12 .8L22.4 5V19L12 23.2L1.6 19V5Z" />
        <g className="cf-tier-many">
          {stars?.at.map((at, index) => <path key={index} className="cf-tier-star" d={STAR_PATH} transform={spot(stars.radius, at)} />)}
        </g>
        <path className="cf-tier-star cf-tier-one" d={STAR_PATH} transform={spot(12, [12, 13])} />
      </svg>
      <span className="cf-tier-number">{formatNumber(tier)}</span>
    </span>
  );
}
