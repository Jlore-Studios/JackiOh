// The human heroes' busts (#9951), each from their card's brief in docs/art-direction.

import type { ReactElement } from "react";

import { EDGE, INK, LINE, SKINS, type BustProps } from "./ink.ts";
import { Brows, Eyes, Head, Mouth, Nose, Shoulders } from "./parts.tsx";

/** A gambler: slick hair to a point, a pencil moustache, a loud checked waistcoat and a silver coin. */
export function Gary({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#d8322f" shade="#9c1c26">
        <path d="M10 49 V66 M19 46 V66 M45 46 V66 M54 49 V66 M4 54 H60 M4 61 H60" stroke="#ffd24a" strokeWidth="2.2" />
        <path d="M24 44.5 L32 60 L40 44.5 Q32 49 24 44.5 z" fill="#fffdf5" {...EDGE} />
      </Shoulders>
      <Head skin={SKINS.tan} />
      <path d="M18.5 29 C15 12 25 7.5 34 8 C46 8 49 17 45.5 29 C44 22 42 19 39 17.5 L32 22 L25 17.5 C21 20 20 23 18.5 29 z" fill="#241a2b" {...EDGE} />
      <path d="M23 13 Q30 9.5 38 11.5" {...LINE} stroke="#6b5a80" strokeWidth="1.8" />
      <Brows state={state} x={[26, 38]} y={24} tilt={1.5} />
      <Eyes state={state} x={[26.5, 37.5]} y={28.5} r={2.6} iris="#15803d" />
      <path d="M32 34.5 q-3 -1.5 -7 1 M32 34.5 q3 -1.5 7 1" {...LINE} strokeWidth="2" />
      <Mouth state={state} y={38} w={10} idle={<path d="M26 36.8 h12 q-1 4.5 -6 4.5 t-6 -4.5 z" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <path d="M26 46 L32 49 L38 46 V53 L32 50.5 L26 53 z" fill="#241a2b" {...EDGE} strokeWidth={1} />
      <g transform="translate(-3 1)">
        <circle cx="50" cy="49" r="7.5" fill="#d5dcea" {...EDGE} />
        <circle cx="50" cy="49" r="4.5" fill="none" stroke="#74829c" strokeWidth="1.5" />
        <path d="M46 45.5 l3 -2" {...LINE} stroke="#ffffff" />
      </g>
    </>
  );
}

/** A calm, faintly disappointed tutor: round spectacles, brown cardigan, chalk. */
export function Ky({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#8a5a34" shade="#5f3a1f">
        <path d="M24 44.5 L32 64 L40 44.5 Q32 49 24 44.5 z" fill="#e8eaf2" {...EDGE} />
        <path d="M32 50 l-2.5 4 2.5 10 2.5 -10 z" fill="#6d28d9" {...EDGE} strokeWidth={1} />
      </Shoulders>
      <Head skin={SKINS.pale} rx={11.5} ry={15} y={29} />
      <path d="M20 28 C16 14 24 8 34 9 C44 9 47 17 44 28 C43 21 40 18 36 17.5 C31 20 24 19 22.5 20.5 C21 22 20.5 25 20 28 z" fill="#6b4a32" {...EDGE} />
      <Brows state={state} x={[26, 38]} y={22.5} tilt={-1} ink="#3c2718" />
      <circle cx="25.8" cy="29" r="5.6" fill="#fffdf5" stroke={INK} strokeWidth="2" />
      <circle cx="38.2" cy="29" r="5.6" fill="#fffdf5" stroke={INK} strokeWidth="2" />
      <path d="M31 28.5 q1 -1 2 0" {...LINE} />
      <Eyes state={state} x={[25.8, 38.2]} y={29.3} r={2.3} iris="#4a3020" />
      <Mouth state={state} y={39.5} w={7} idle={<path d="M28.5 40 h7" {...LINE} />} />
      <path d="M13 56 l3.5 -13 4.5 1.2 -3.5 13 z" fill="#ffffff" {...EDGE} />
      <path d="M8 66 C8 56 11 53 16 53 C21 53 23 57 23 66 z" fill={SKINS.pale.lit} {...EDGE} />
      <path d="M12.5 57 h7 M12.5 61 h7" {...LINE} strokeWidth="1.3" />
    </>
  );
}

/** Slight and quick: a black undercut swept back by the run, silver glasses, a white coat piped in cyan. */
export function Yile({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M44 14 H64 M47 23 H64 M46 33 H64 M50 42 H64" stroke="#eaffff" strokeWidth="2.2" strokeLinecap="round" />
      <Shoulders fill="#f6fbff" shade="#b9cbe0">
        <path d="M22 46 L30 66 M42 46 L34 66" {...LINE} stroke="#0fb8d6" strokeWidth="2.6" />
      </Shoulders>
      <g transform="rotate(-9 32 44)">
        <Head skin={SKINS.fair} rx={11} ry={13.5} y={30} />
        <path d="M21.5 27 C20 22 21 20 23 18 L42 18 C43.5 21 43.5 24 42.5 28 L40 23 L24 23 z" fill="#5a5f73" {...EDGE} />
        <path d="M18 19 C17 9 28 4 38 6 C46 7 53 8 59 4 C58 12 54 17 46 19 C38 21.5 30 19 24 22 C21 22 18.5 21 18 19 z" fill="#15131f" {...EDGE} />
        <path d="M24 12 Q33 7.5 46 11" {...LINE} stroke="#5b6b9a" strokeWidth="1.8" />
        <circle cx="26" cy="30" r="5" fill="#e6fbff" stroke="#74829c" strokeWidth="2" />
        <circle cx="37.5" cy="30" r="5" fill="#e6fbff" stroke="#74829c" strokeWidth="2" />
        <path d="M31 29.5 h1.5" {...LINE} stroke="#74829c" />
        <Eyes state={state} x={[26, 37.5]} y={30.2} r={2.2} iris="#0e7490" />
        <Mouth state={state} x={31} y={39} w={7} />
      </g>
      <path d="M15 49 L21 40 L32 52 L43 40 L50 49 L36 60 H28 z" fill="#ffffff" {...EDGE} />
      <path d="M17.5 48.5 L22 43 L32 55 L42 43 L47 48.5" {...LINE} stroke="#0fb8d6" strokeWidth="2.2" />
    </>
  );
}

/** An explorer under a sun-faded brim, a braid over one shoulder and too many straps. */
export function Jlease({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#3f8f3f" shade="#256029">
        <path d="M12 47 L40 66 M50 47 L24 66" stroke="#6b3d1c" strokeWidth="5" />
        <path d="M12 47 L40 66 M50 47 L24 66" stroke="#b9793d" strokeWidth="2.6" />
      </Shoulders>
      <Head skin={SKINS.brown} y={31} rx={11.5} ry={13} />
      <path d="M20 26 C16 36 17 42 15 46 C13 51 17 56 14 61 C20 61 23 56 21.5 50 C24 45 21 38 22 30 z" fill="#4a2413" {...EDGE} />
      <path d="M15.5 45 l6 2 M15 52 l7 0" {...LINE} stroke="#a3532a" strokeWidth="1.8" />
      <Brows state={state} x={[27, 38]} y={25.5} tilt={1} ink="#2c130a" />
      <Eyes state={state} x={[27, 38]} y={30} r={2.7} iris="#15803d" />
      <Nose x={33} y={35} ink="#5a2f1a" />
      <Mouth state={state} x={33} y={38.5} w={9} />
      <path d="M18 20 C17 7 24 5 32 7.5 C40 5 47 7 46 20 z" fill="#e6cd93" {...EDGE} />
      <path d="M17.8 17 Q32 21 46.2 17 V21 H17.8 z" fill="#b3402e" {...EDGE} strokeWidth={1.2} />
      <path d="M2 22 C10 15 18 21 32 21 C46 21 54 15 62 22 C56 28 44 26.5 32 26.5 C20 26.5 8 28 2 22 z" fill="#f2dfae" {...EDGE} />
      <path d="M40 25.8 C50 26.5 57 26 61 22 C54 19.5 50 21 44 21.5 z" fill="#c7a566" />
    </>
  );
}

/** A grinning teen, a bucket hat pulled low and a hood far too big. */
export function Zoomerbin({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M6 62 C4 40 14 30 32 30 C50 30 60 40 58 62 z" fill="#c96a12" {...EDGE} />
      <Head skin={SKINS.fair} y={31} rx={12} ry={12.5} ears={false} />
      <path d="M19 28 q-4 5 0 9 q3 -3 2 -8 z M45 28 q4 5 0 9 q-3 -3 -2 -8 z" fill="#7a3f1c" {...EDGE} />
      <Eyes state={state} x={[27, 37.5]} y={31.5} r={2.7} iris="#6d28d9" />
      <Mouth state={state} y={38.5} w={10} idle={<path d="M26.5 36.5 q6 2 11 -1 q0 6 -5.5 6 t-5.5 -5 z" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <path d="M3 66 C4 50 14 45 22 41 Q32 52 42 41 C50 45 60 50 61 66 z" fill="#ff9a2e" {...EDGE} />
      <path d="M50 47 C57 51 60.5 56 61 66 H50 Q53 56 50 47 z" fill="#c96a12" />
      <path d="M26 49 V60 M38 49 V58" {...LINE} stroke="#fffdf5" strokeWidth="2.4" />
      <path d="M20 21 C20 10 23 7 32 7 C41 7 44 10 44 21 z" fill="#22c3dd" {...EDGE} />
      <path d="M36 7.5 C42 8 44 12 44 21 H38 Q39 13 36 7.5 z" fill="#0f7f9c" />
      <path d="M20 18.5 H44 L51 28 Q32 21.5 13 28 z" fill="#22c3dd" {...EDGE} />
      <path d="M20 18.5 Q32 20.5 44 18.5" {...LINE} stroke="#fffdf5" strokeWidth="2.2" />
    </>
  );
}

/** Plain and sturdy: cropped hair, a cream sweater, a vanilla cone. */
export function Vanilla({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#fff0cf" shade="#dcc194">
        <path d="M14 52 V66 M22 50 V66 M30 52 V66 M38 51 V66" {...LINE} stroke="#dcc194" strokeWidth="1.8" />
      </Shoulders>
      <Head skin={SKINS.fair} rx={14.5} ry={14.5} y={28} />
      <path d="M22 43 Q32 48 42 43 V48.5 Q32 54 22 48.5 z" fill="#fff0cf" {...EDGE} />
      <path d="M17.5 26 C16 12 24 9.5 32 9.5 C40 9.5 48 12 46.5 26 C45 20 43 18.5 32 18.5 C21 18.5 19 20 17.5 26 z" fill="#b98548" {...EDGE} />
      <Brows state={state} x={[26, 38]} y={24} ink="#7a5226" />
      <Eyes state={state} x={[26, 38]} y={29} r={2.7} iris="#5a3a1c" />
      <Nose y={34.5} ink="#a8683c" />
      <Mouth state={state} y={37.5} w={8} />
      <g transform="translate(-3 -1)">
        <path d="M43 50 L49 65 L55.5 50 z" fill="#c98a45" {...EDGE} />
        <path d="M46 52 l5 7 M52.5 52 l-5 7" stroke="#8a5722" strokeWidth="1.2" />
        <circle cx="49.2" cy="45" r="7" fill="#fffbe8" {...EDGE} />
        <path d="M45.5 43.5 q1.5 -3 4 -3" {...LINE} stroke="#ffe3a3" />
      </g>
    </>
  );
}

/** A scrappy boy: hair every way, freckles, a tooth gone, a stopwatch. */
export function Timmy({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#2f7fd1" shade="#1c5596">
        <path d="M25 44.5 L32 54 L39 44.5 Q32 49 25 44.5 z" fill={SKINS.pale.shade} {...EDGE} />
      </Shoulders>
      <Head skin={SKINS.pale} rx={13} ry={12.5} y={31} />
      <path d="M18 31 L12 27 L17 23 L10 17 L19 16 L17 7 L26 11 L31 3 L36 10 L45 5 L45 14 L54 15 L48 22 L53 27 L46 31 C45 25 42 22 38 23 L34 19.5 L30 24 L26 20 C22 22 19 26 18 31 z" fill="#d9481c" {...EDGE} />
      <path d="M22 15 L27 17 M31 9 L33 15 M41 11 L39 17" {...LINE} stroke="#ff9a5e" strokeWidth="1.8" />
      <Brows state={state} x={[26, 38]} y={26.5} tilt={2} ink="#8a2a0c" />
      <Eyes state={state} x={[26, 38]} y={31} r={3} iris="#1d6fa5" />
      <path d="M22 36 h.1 M25 37.5 h.1 M39 37.5 h.1 M42 36 h.1" {...LINE} stroke="#c8784f" strokeWidth="1.7" />
      <Mouth state={state} y={38} w={9} idle={<path d="M27.5 37 h9 q-1 4.5 -4.5 4.5 t-4.5 -4.5 z M31 37 v2.2 h2.2 v-2.2" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <g transform="translate(3.5 0)">
        <rect x="11" y="41" width="4.5" height="4" fill="#ffd24a" {...EDGE} strokeWidth={1.2} />
        <circle cx="13.3" cy="52" r="7.8" fill="#ffd24a" {...EDGE} />
        <circle cx="13.3" cy="52" r="5" fill="#fffdf5" stroke="#8a5722" strokeWidth="1" />
        <path d="M13.3 48.5 V52 L16 53.5" {...LINE} strokeWidth="1.5" />
      </g>
    </>
  );
}

/** A lanky dancer: a long face, one tall curl, a striped suit. */
export function Silas({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#6d28d9" shade="#46158f">
        <path d="M9 50 V66 M17 47 V66 M47 47 V66 M55 50 V66" stroke="#3fe0c5" strokeWidth="3.2" />
        <path d="M24 44.5 L32 62 L40 44.5 Q32 49 24 44.5 z" fill="#fffdf5" {...EDGE} />
      </Shoulders>
      <Head skin={SKINS.fair} rx={9} ry={17} y={29} />
      <path d="M22.5 25 C19 15 24 13 27 13 C24 6 30 1 37 2.5 C42 4 42 10 37.5 10 C36 10 35 8.5 36 7 C32 8 33 12 38 13 C43 15 44 20 41.5 25 C40 19 36 18 32 18 C27 18 24 20 22.5 25 z" fill="#f3d23b" {...EDGE} />
      <Brows state={state} x={[27.5, 36.5]} y={22.5} tilt={-2.5} width={1.9} ink="#8a6a10" />
      <Eyes state={state} x={[28, 36.3]} y={27.5} r={2.5} iris="#0f8f7c" />
      <path d="M32 29 q4 5.5 -.5 5.5" {...LINE} stroke="#a8683c" strokeWidth="1.7" />
      <Mouth state={state} y={39} w={9} idle={<path d="M27 37 q3 5.5 10 0" {...LINE} />} />
      <path d="M32 50 L20 44 V57 z M32 50 L44 44 V57 z" fill="#ff5a9d" {...EDGE} />
      <circle cx="32" cy="50.5" r="2.8" fill="#c22a6c" {...EDGE} strokeWidth={1.2} />
    </>
  );
}

/** A brewer: hair like an explosion, goggles on the brow, a stained apron and something green. */
export function Jazakus({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M32 3 L38 8 L46 3 L47 11 L57 10 L54 18 L63 23 L55 28 L61 37 L51 37 L51 46 L42 41 H22 L13 46 L13 37 L3 37 L9 28 L1 23 L10 18 L7 10 L17 11 L18 3 L26 8 z" fill="#dfe6ea" {...EDGE} />
      <path d="M46 6 L47 11 L57 10 L54 18 L63 23 L55 28 L61 37 L51 37 L51 46 L42 41 Q52 24 46 6 z" fill="#9fadbd" />
      <Shoulders fill="#5a4a6e" shade="#3a2d4c">
        <path d="M20 46 L22 66 H42 L44 46 Q32 54 20 46 z" fill="#c9a77a" {...EDGE} />
        <path d="M27 57 q3 -2 5 0 t2 4 q-5 2 -7 -4 z" fill="#4ade80" />
      </Shoulders>
      <Head skin={SKINS.tan} rx={11.5} ry={13} y={31} />
      <Brows state={state} x={[26.5, 37.5]} y={27.5} tilt={2} width={3} ink="#f4f7f9" />
      <Eyes state={state} x={[26.5, 37.5]} y={32} r={2.7} iris="#22c55e" />
      <Mouth state={state} y={39} w={9} />
      <path d="M18.5 19 H45.5 V24 H18.5 z" fill="#5a341b" {...EDGE} />
      <circle cx="25.5" cy="20.5" r="6" fill="#4ade80" stroke={INK} strokeWidth="2.2" />
      <circle cx="38.5" cy="20.5" r="6" fill="#4ade80" stroke={INK} strokeWidth="2.2" />
      <path d="M22.5 19.5 q1 -2.5 3 -2.5 M35.5 19.5 q1 -2.5 3 -2.5" {...LINE} stroke="#eaffea" />
      <g transform="translate(-5 -4)">
        <path d="M46 46 h7 M47.5 46 v5 L43 60 q0 5 6.5 5 t6.5 -5 L51.5 51 v-5" fill="#e9fff0" {...EDGE} />
        <path d="M45 58 h9 q2 6 -4.5 6 t-4.5 -6 z" fill="#22c55e" />
      </g>
    </>
  );
}

/** A young ace: a mirrored visor for eyes, a white and teal flight jacket. */
export function FreshJack({ state }: BustProps): ReactElement {
  const glint = { ...LINE, stroke: "#ffffff" };
  return (
    <>
      <Shoulders fill="#f4f8fb" shade="#b4c4d4">
        <path d="M4 66 C4 55 9 50 16 47.5 L23 66 z M60 66 C60 55 55 50 48 47.5 L41 66 z" fill="#0d9aa8" {...EDGE} />
        <path d="M32 50 V66" {...LINE} />
      </Shoulders>
      <Head skin={SKINS.deep} rx={12} ry={13.5} y={30} />
      <path d="M17 24 L15 13 L22 15 L25 5 L32 11 L42 4 L42 12 L51 12 L46.5 24 C42 19 24 19 17 24 z" fill="#f04fb4" {...EDGE} />
      <path d="M21 17 L25 12 M31 16 L36 11" {...LINE} stroke="#ffb3e2" strokeWidth="1.8" />
      <path d="M15.5 24 Q32 19.5 48.5 24 L47 34 Q39.5 38 34 32.5 H30 Q24.5 38 17 34 z" fill="#38d6f5" {...EDGE} strokeWidth={2} />
      <path d="M34 32.5 Q39.5 38 47 34 L48 27.5 Q32 31 16.2 28.5 L17 34 Q24.5 38 30 32.5 z" fill="#7b3ff2" />
      {(state === "idle" || state === "won") && <path d="M21 28 l3 -4 M26 28.5 l3 -4.5" {...glint} />}
      {state === "won" && <path d="M40 24 v6 M37 27 h6" {...glint} />}
      {(state === "hurt" || state === "out") && <path d="M38 22.5 l-3 5 4 2 -3 5.5 M39 29 l6 2" {...LINE} strokeWidth="1.6" />}
      {state === "out" && <path d="M20 25.5 l6 6 m0 -6 l-6 6" {...glint} />}
      <Mouth state={state} y={39.5} w={8} ink="#1a0d08" idle={<path d="M28 39.5 q5 2.5 8.5 -1.5" {...LINE} stroke="#1a0d08" />} />
      <path d="M17 49 L23 41 L32 51 L41 41 L47 49 L36 57 H28 z" fill="#ffffff" {...EDGE} />
    </>
  );
}

/** A singed breeder: smoking hair, soot, a leather apron and two eggs that do not match. */
export function DrakeBreeder({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#8f4a22" shade="#612d12">
        <path d="M18 47 V66 M46 47 V66" {...LINE} stroke="#d99a55" strokeWidth="2.4" />
      </Shoulders>
      <Head skin={SKINS.brown} rx={13.5} ry={13.5} y={27} />
      <path d="M18 28 C14 20 17 12 23 13 C22 7 28 5 31 9 C34 4 41 6 41 12 C47 11 50 20 46 28 C44 22 41 19 37 20 C33 17 29 18 27 20 C23 19 20 22 18 28 z" fill="#2a2026" {...EDGE} />
      <path d="M22 13.5 q1 -4 -1.5 -7 M31.5 9 q2 -3 0 -7 M41 12.5 q3 -3 1.5 -7" {...LINE} stroke="#ff7a2e" strokeWidth="2.6" />
      <Brows state={state} x={[26, 38]} y={22.5} tilt={-1.5} ink="#24120c" width={2.6} />
      <Eyes state={state} x={[26, 38]} y={27.5} r={2.9} iris="#d97a12" />
      <path d="M40 32.5 l4 -1.5 M39.5 35 l3.5 -1" {...LINE} stroke="#2a2026" strokeWidth="1.8" />
      <Nose y={33} ink="#4e2614" />
      <Mouth state={state} y={36.5} w={9} />
      <path d="M22 45 C29 45 32.5 53 32 58 C31.5 64 27 66 21.5 66 C15 66 11 62 11.5 56 C12 50 16 45 22 45 z" fill="#58c04d" {...EDGE} />
      <path d="M42 43 C49 43 53 51 53 57 C53 63 48 66 42.5 66 C36 66 32 63 32 57 C32 50 36 43 42 43 z" fill="#e8402e" {...EDGE} />
      <path d="M17 52 l3 3 M22 58 l3 2 M15 59 l2 1" {...LINE} stroke="#d2f7a8" strokeWidth="2.4" />
      <path d="M38 51 l3 -3 M45 55 l3 -2 M38 59 l3 -1" {...LINE} stroke="#ffd07a" strokeWidth="2.4" />
    </>
  );
}
