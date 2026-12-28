// The parts the hero busts share (#9951). A state changes a face's eyes, brows and mouth, never the outline or the colors.

import type { ReactElement, ReactNode } from "react";

import { EDGE, INK, LINE, type HeroState, type Skin } from "./ink.ts";

type At = { state: HeroState; y: number; ink?: string };

/** Two eyes, `x` their centers: open, one screwed shut, crossed out, or shut in a grin. */
export function Eyes({ state, x: [left, right], y, ink = INK, iris = INK, r = 3 }: At & { x: readonly [number, number]; iris?: string; r?: number }): ReactElement {
  const stroke = { ...LINE, stroke: ink, strokeWidth: 2.2 };
  const cross = (x: number): string => `M${x - r} ${y - r} l${2 * r} ${2 * r} m0 ${-2 * r} l${-2 * r} ${2 * r}`;
  if (state === "out") return <path d={cross(left) + cross(right)} {...stroke} />;
  if (state === "won") {
    const arc = (x: number): string => `M${x - r - 0.5} ${y + 1.5} q${r + 0.5} -${r * 2} ${2 * r + 1} 0`;
    return <path d={arc(left) + arc(right)} {...stroke} />;
  }
  const open = (x: number): ReactElement => (
    <g key={x}>
      <ellipse cx={x} cy={y} rx={r} ry={r + 0.6} fill="#fffdf5" stroke={ink} strokeWidth="1.1" />
      <circle cx={x + 0.4} cy={y + 0.3} r={r * 0.62} fill={iris} />
      <circle cx={x - 0.5} cy={y - 0.8} r={r * 0.26} fill="#ffffff" />
    </g>
  );
  if (state === "idle") return <>{[open(left), open(right)]}</>;
  return (
    <>
      <path d={`M${left - r} ${y - r} l${2 * r} ${r} l${-2 * r} ${r}`} {...stroke} />
      {open(right)}
    </>
  );
}

/** Two brows over the eyes: `tilt` is how far each leans in at the nose, and a hurt one leans the other way. */
export function Brows({ state, x: [left, right], y, ink = INK, tilt = 0, width = 2.2 }: At & { x: readonly [number, number]; tilt?: number; width?: number }): ReactElement {
  const lean = state === "hurt" || state === "out" ? -2 : tilt;
  const lift = state === "won" ? 1.5 : 0;
  return (
    <path
      d={`M${left - 3.5} ${y - lift - lean / 2} l7 ${lean} M${right + 3.5} ${y - lift - lean / 2} l-7 ${lean}`}
      {...LINE}
      stroke={ink}
      strokeWidth={width}
    />
  );
}

/** A mouth centered on `x`, `w` wide. `idle` is the hero's own where the common smile is not theirs. */
export function Mouth({ state, x = 32, y, w = 9, ink = INK, idle }: At & { x?: number; w?: number; idle?: ReactNode }): ReactElement {
  const from = x - w / 2;
  if (state === "won") {
    return (
      <>
        <path d={`M${from - 0.5} ${y - 1.5} h${w + 1} q-1 ${w * 0.75} -${(w + 1) / 2} ${w * 0.75} t-${(w + 1) / 2} -${w * 0.75} z`} fill="#6e1a22" stroke={ink} strokeWidth="1.4" strokeLinejoin="round" />
        <path d={`M${from + 0.8} ${y - 0.8} h${w - 1.6} v1.9 h-${w - 1.6} z`} fill="#fffdf5" />
      </>
    );
  }
  if (state === "out") return <ellipse cx={x} cy={y + 1} rx={w * 0.24} ry={w * 0.3} fill="#4a1420" stroke={ink} strokeWidth="1.3" />;
  if (state === "hurt") return <path d={`M${from} ${y + 1.5} q${w / 6} -3.6 ${w / 3} 0 t${w / 3} 0 t${w / 3} 0`} {...LINE} stroke={ink} />;
  return <>{idle ?? <path d={`M${from} ${y - 0.5} q${w / 2} ${w * 0.5} ${w} 0`} {...LINE} stroke={ink} />}</>;
}

/** A round head with its ears, shaded away from the light. */
export function Head({ skin, x = 32, y = 29, rx = 12.5, ry = 14, ears = true }: { skin: Skin; x?: number; y?: number; rx?: number; ry?: number; ears?: boolean }): ReactElement {
  const [top, foot, right] = [y - ry, y + ry, x + rx];
  return (
    <>
      <path d={`M${x - 5} ${foot - 4} h10 v9 h-10 z`} fill={skin.shade} {...EDGE} />
      {ears && (
        <>
          <ellipse cx={x - rx} cy={y + 1} rx="2.8" ry="3.8" fill={skin.lit} {...EDGE} />
          <ellipse cx={right} cy={y + 1} rx="2.8" ry="3.8" fill={skin.shade} {...EDGE} />
        </>
      )}
      <ellipse cx={x} cy={y} rx={rx} ry={ry} fill={skin.lit} />
      <path d={`M${x + 2} ${top + 0.3} A${rx} ${ry} 0 0 1 ${x + 2} ${foot - 0.3} A${rx * 1.5} ${ry * 1.1} 0 0 0 ${x + 2} ${top + 0.3} z`} fill={skin.shade} />
      <ellipse cx={x} cy={y} rx={rx} ry={ry} fill="none" {...EDGE} />
    </>
  );
}

/** What the hero wears, from the neck to the foot of the picture. */
export function Shoulders({ fill, shade, children }: { fill: string; shade: string; children?: ReactNode }): ReactElement {
  return (
    <>
      <path d="M4 66 C4 52 14 46 25 44.5 Q32 49 39 44.5 C50 46 60 52 60 66 Z" fill={fill} />
      <path d="M46 46.2 C54 49 60 54 60 66 H48 Q50 54 46 46.2 z" fill={shade} />
      {children}
      <path d="M4 66 C4 52 14 46 25 44.5 Q32 49 39 44.5 C50 46 60 52 60 66" fill="none" {...EDGE} />
    </>
  );
}

/** A nose's one line. */
export function Nose({ x = 32, y = 33, ink }: { x?: number; y?: number; ink: string }): ReactElement {
  return <path d={`M${x + 0.5} ${y - 3} q2.4 3 -1.6 3.4`} {...LINE} stroke={ink} strokeWidth="1.5" />;
}
