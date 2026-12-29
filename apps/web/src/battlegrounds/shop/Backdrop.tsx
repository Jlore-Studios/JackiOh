// The tavern the table stands in: planks, and the light over the counter. Drawn once and still.

import type { ReactElement } from "react";

import { DEFAULT_CARD_COSMETICS, resolveCosmetic } from "../../cards/cosmetics.ts";
import Field from "../../game/Backdrop.tsx";
import { useSeatLoadout } from "../wear.ts";
import "../../game/table.css";

const PLANKS = 9;
const WIDTH = 160;
const HEIGHT = 90;
const PLANK = HEIGHT / PLANKS;
/** Where each plank's two joints are, so that no two rows line up. */
const JOINTS = [38, 97, 61, 124, 22, 83, 141, 52, 110];

/** R9962002: and over them, the field `seat` wears; none's in a fight, whose board draws each half's own. */
export function Backdrop({ seat }: { seat: number | null }): ReactElement {
  const field = resolveCosmetic("field", useSeatLoadout(seat).seat.field);
  return (
    <>
      <Planks />
      {field !== DEFAULT_CARD_COSMETICS.field && <Field field={field} />}
    </>
  );
}

function Planks(): ReactElement {
  return (
    <svg className="bg-backdrop" viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`} preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <defs>
        <radialGradient id="bg-lamp" cx="0.5" cy="0.18" r="0.75">
          <stop className="bg-lamp__near" offset="0" />
          <stop className="bg-lamp__far" offset="1" />
        </radialGradient>
      </defs>
      {JOINTS.map((joint, index) => {
        const top = index * PLANK;
        const other = (joint + WIDTH / 2) % WIDTH;
        return (
          <g key={joint}>
            <rect className="bg-plank" data-shade={index % 3} x="0" y={top} width={WIDTH} height={PLANK} />
            <path className="bg-plank__seam" d={`M0 ${String(top)}H${String(WIDTH)}M${String(joint)} ${String(top)}V${String(top + PLANK)}M${String(other)} ${String(top)}V${String(top + PLANK)}`} />
            <path
              className="bg-plank__grain"
              d={`M${String(joint + 4)} ${String(top + 3.4)}q14 1.6 30 0M${String(other + 6)} ${String(top + 6.6)}q18 -1.8 36 0.4M${String(joint - 34)} ${String(top + 7.2)}q12 1.2 24 0`}
            />
          </g>
        );
      })}
      <rect width={WIDTH} height={HEIGHT} fill="url(#bg-lamp)" />
    </svg>
  );
}
