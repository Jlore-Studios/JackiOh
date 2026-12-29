// The two hero busts Battlegrounds has none of (R10040001), drawn with its kit: a 64-unit box, one ink, a face for each state.

import type { ReactElement } from "react";

import { EDGE, INK, LINE, type BustProps } from "../../battlegrounds/portraits/ink.ts";
import { Brows, Eyes, Head, Mouth, Shoulders } from "../../battlegrounds/portraits/parts.tsx";

/** A stack of pancakes with a face in the middle one: butter for a cap, syrup for hair, a checked apron. */
export function Pancake({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M8 66 C8 57 16 53 24 52 H40 C48 53 56 57 56 66 z" fill="#ffffff" {...EDGE} />
      <path d="M16 56 V66 M24 53 V66 M32 53 V66 M40 53 V66 M48 56 V66 M10 60 H54" {...LINE} stroke="#e2475f" strokeWidth="2.4" />
      <rect x="7" y="41" width="50" height="12" rx="6" fill="#d98a3d" {...EDGE} />
      <rect x="5" y="19" width="54" height="25" rx="12" fill="#f3b765" {...EDGE} />
      <path d="M46 20 C56 21 59 26 59 32 C59 39 55 43.5 46 44 Q53 32 46 20 z" fill="#d98a3d" />
      <rect x="9" y="11" width="46" height="11" rx="5.5" fill="#f3b765" {...EDGE} />
      <path d="M12 12 C16 7 48 7 52 12 C55 15 53 18 51 18 C49 18 50 24 47 24 C44 24 45 18 42 18 C39 18 40 21 37 21 H25 C22 21 23 27 19.5 27 C16 27 17 18 14 18 C11 18 9 15 12 12 z" fill="#8a3f12" {...EDGE} />
      <path d="M17 11.5 Q24 9 32 9.5" {...LINE} stroke="#d98a4f" />
      <path d="M25 3.5 L38 2 L42 7 L29 9.5 z" fill="#fff3a6" {...EDGE} />
      <path d="M29 9.5 L42 7 V10.5 L29.5 13 z" fill="#e8c94a" {...EDGE} strokeWidth={1.2} />
      <Brows state={state} x={[23.5, 40.5]} y={26} tilt={-2} width={2.4} ink="#6e3510" />
      <Eyes state={state} x={[23.5, 40.5]} y={31} r={3} iris="#6e3510" />
      <ellipse cx="16.5" cy="36" rx="3.4" ry="2.2" fill="#ff8f86" />
      <ellipse cx="47.5" cy="36" rx="3.4" ry="2.2" fill="#ff8f86" />
      <Mouth state={state} y={37} w={10} />
    </>
  );
}

/** A small king of a cave: a big snout and whiskers under a ring of lit candles. */
export function Wagtoggle({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#a3202e" shade="#6e0f1c">
        <path d="M8 55 Q20 47 32 53 Q44 47 56 55 L53 61 Q43 54 32 60 Q21 54 11 61 z" fill="#fffdf5" {...EDGE} />
        <path d="M19 54 v3 M32 56 v2.5 M45 54 v3" {...LINE} strokeWidth="2.4" />
      </Shoulders>
      <path d="M20 30 C10 20 3 22 3 28 C3 35 12 39 21 38 z M44 30 C54 20 61 22 61 28 C61 35 52 39 43 38 z" fill="#8f6a52" {...EDGE} />
      <path d="M17 32 C11 26 7 26 7 29 C7 32 12 35 17 35 z M47 32 C53 26 57 26 57 29 C57 32 52 35 47 35 z" fill="#f2a7a0" />
      <Head skin={{ lit: "#b08a6c", shade: "#8f6a52" }} rx={13} ry={13} y={32} ears={false} />
      <path d="M18 24 L15 12 L23 17 L32 10 L41 17 L49 12 L46 24 Q32 19 18 24 z" fill="#e9b93c" {...EDGE} />
      <path d="M13 12 V5 h4 v7 z M30 10 V3.5 h4 V10 z M47 12 V5 h4 v7 z" fill="#fffdf5" {...EDGE} strokeWidth={1.2} />
      <path d="M15 5 q-2.4 -2.6 0 -5 q2.4 2.4 0 5 z M32 3.5 q-2.2 -2 0 -4 q2.2 2 0 4 z M49 5 q-2.4 -2.6 0 -5 q2.4 2.4 0 5 z" fill="#ffd94a" stroke="#ff7a2e" strokeWidth="1.2" />
      <Brows state={state} x={[26, 38]} y={27} tilt={3} width={2.8} ink="#3a2215" />
      <Eyes state={state} x={[26, 38]} y={31} r={2.8} iris="#c22a2a" />
      <ellipse cx="32" cy="38" rx="6.5" ry="4.6" fill="#d9b496" {...EDGE} />
      <ellipse cx="32" cy="35.8" rx="3" ry="2" fill={INK} />
      <path d="M24 38 L12 36 M24 40 L13 42 M40 38 L52 36 M40 40 L51 42" {...LINE} stroke="#f7ead9" strokeWidth="1.4" />
      <Mouth state={state} y={42.5} w={8} ink={INK} />
      <path d="M29.5 43 v3 h2.2 v-3 z" fill="#fffdf5" stroke={INK} strokeWidth="0.8" />
    </>
  );
}
