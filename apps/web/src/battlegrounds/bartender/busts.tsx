// The bartender's bust (R9954000), of the same parts and the same ink as the heroes' (`portraits/`).

import type { ReactElement } from "react";

import { EDGE, LINE, SKINS, type BustProps } from "../portraits/ink.ts";
import { Brows, Eyes, Head, Mouth, Nose, Shoulders } from "../portraits/parts.tsx";
import type { BartenderId } from "./who.ts";

/** A cheerful barman: black hair swept back, a full moustache, a grin under it, and a cloth over one shoulder. */
function Bobby({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#f3ead6" shade="#cdbd9c">
        <path d="M19 66 V52 Q32 57 45 52 V66 z" fill="#2f6b4f" {...EDGE} />
        <path d="M23 45.5 L20 53 M41 45.5 L44 53" stroke="#1f4a37" strokeWidth="3" />
      </Shoulders>
      <Head skin={SKINS.brown} rx={13} ry={14} y={29} />
      <path d="M19.5 28 C15 14 22 7 32 7 C43 6 49.5 14 44.5 28 C44.5 23.5 43 20.5 40.5 18.5 C35 20.5 27.5 19.5 25 16.8 C21.5 19.5 20 23.5 19.5 28 z" fill="#2b2430" {...EDGE} />
      <path d="M25 12.5 Q31 9 38.5 11.5 M27.5 15.2 Q33 13 39 15" {...LINE} stroke="#5d5168" strokeWidth="1.7" />
      <Brows state={state} x={[26, 38]} y={24} tilt={-0.8} ink="#2b2430" width={3} />
      <Eyes state={state} x={[26.5, 37.5]} y={28.8} r={2.6} iris="#4a2413" />
      <path d="M22.8 33.4 q1.8 1.3 3.8 0 M37.4 33.4 q1.8 1.3 3.8 0" {...LINE} stroke="#d4705c" strokeWidth="1.6" />
      <Nose y={34} ink="#6b3a22" />
      <Mouth state={state} y={39.6} w={9} idle={<path d="M26.8 38.6 q5.2 1.6 10.4 0 q-0.8 5 -5.2 5 t-5.2 -5 z" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <path d="M32 36 C28.5 34.4 25 35.8 22.5 38.8 C21.6 39.8 20.6 39.8 19.6 39 C20.6 42.2 26 42.4 29.2 40.2 C30.4 39.4 31.4 39 32 39 C32.6 39 33.6 39.4 34.8 40.2 C38 42.4 43.4 42.2 44.4 39 C43.4 39.8 42.4 39.8 41.5 38.8 C39 35.8 35.5 34.4 32 36 z" fill="#2b2430" {...EDGE} strokeWidth={1.2} />
      <path d="M44 45 C50 45.5 55 49 56.5 54 L51 66 H42 C44 58 45 52 44 45 z" fill="#fdfdfb" {...EDGE} />
      <path d="M47.5 50 L45.5 64 M52 53 L49 63" {...LINE} stroke="#c8453a" strokeWidth="1.8" />
    </>
  );
}

export const BARTENDER_BUSTS: Readonly<Record<BartenderId, (props: BustProps) => ReactElement>> = { bobby: Bobby };
