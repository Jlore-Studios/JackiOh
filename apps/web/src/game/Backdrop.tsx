// R1297000: the ambient backdrop behind the viewer's half of the board, one of the registry's
// `field` cosmetics (cards/cosmetics.ts). A layer of BACKDROP_PARTICLE_MAX particles whose
// positions and delays are a fixed function of their index (nothing is random); `table.css` draws
// the field's look from `data-backdrop` and moves the particles only where motion is allowed. It
// is decoration: aria-hidden, input-transparent and behind everything (CLAUDE.md rule 7: nothing
// here is state).
//
// R1834004: the other seat's backdrop is the same layer behind the opponent's half (`half="theirs"`,
// `data-half`), from that seat's frozen loadout.
//
// R5128000: under Low graphics the field keeps its look and draws no particles, so no layer is made for them.
//
// R8601000: the layer stills with the shed's loops stage: past full it wears `data-shed` and its
// particles hold in place (`table.css`), and it drifts again when the stage recovers to full.

import type { CSSProperties, ReactElement } from "react";
import { useSyncExternalStore } from "react";

import type { CosmeticId } from "../cards/cosmetics.ts";
import { shedLevel, shedStillsBackdrop, subscribeShed } from "../fx/shed.ts";
import { useSetting } from "../settings/store.ts";
import {
  BACKDROP_PARTICLE_DELAY_STEP_MS,
  BACKDROP_PARTICLE_MAX,
  BACKDROP_PARTICLE_X_STEP_PCT,
  BACKDROP_PARTICLE_Y_STEP_PCT,
} from "./config.ts";

type ParticleStyle = CSSProperties & { "--x": string; "--y": string; "--delay": string };

function particleStyle(index: number): ParticleStyle {
  return {
    "--x": `${String((index * BACKDROP_PARTICLE_X_STEP_PCT) % 100)}%`,
    "--y": `${String((index * BACKDROP_PARTICLE_Y_STEP_PCT) % 100)}%`,
    "--delay": `${String(index * BACKDROP_PARTICLE_DELAY_STEP_MS)}ms`,
  };
}

export default function Backdrop({ field, half }: { field: CosmeticId; half?: "theirs" }): ReactElement {
  const particles = useSetting("lowGraphics") ? 0 : BACKDROP_PARTICLE_MAX;
  // R8601000: the boolean snapshot re-renders only on the full↔loops edge, never between stages 1..5.
  const stilled = useSyncExternalStore(subscribeShed, () => shedStillsBackdrop(shedLevel()), () => false);
  return (
    <div className="board-backdrop" data-backdrop={field} data-half={half} data-shed={stilled ? "" : undefined} aria-hidden="true">
      {Array.from({ length: particles }, (_, index) => (
        <span key={index} className="board-backdrop-particle" style={particleStyle(index)} />
      ))}
    </div>
  );
}
