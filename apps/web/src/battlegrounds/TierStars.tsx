// The tavern's tier as a row of stars, lit up to it.

import type { ReactElement } from "react";

import { STAR_PATH } from "../cards/TierGem.tsx";
import { bgConstants } from "./content.ts";

/** `shining`: the tier was just reached, so its star comes in. */
export function TierStars({ tier, shining = false }: { tier: number; shining?: boolean }): ReactElement {
  const top = bgConstants().tierMax;
  return (
    <svg className="bg-stars" viewBox={`0 0 ${String(top * 2)} 2`} aria-hidden="true" data-shining={shining ? "true" : undefined}>
      {Array.from({ length: top }, (_, index) => (
        <g key={index} transform={`translate(${String(index * 2 + 1)} 1)`}>
          <path className="bg-star" data-lit={index < tier ? "true" : undefined} data-newest={index + 1 === tier ? "true" : undefined} d={STAR_PATH} />
        </g>
      ))}
    </svg>
  );
}
