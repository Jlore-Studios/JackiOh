// The four bartenders' busts (R9954000), of the same parts and the same ink as the heroes' (`portraits/`).

import type { ReactElement } from "react";

import { EDGE, INK, LINE, SKINS, type BustProps } from "../portraits/ink.ts";
import { Brows, Eyes, Head, Mouth, Nose, Shoulders } from "../portraits/parts.tsx";
import type { BartenderId } from "./who.ts";

const Freckles = ({ x, y }: { x: number; y: number }): ReactElement => (
  <path d={`M${String(x)} ${String(y)} h0.1 m2.4 1.2 h0.1 m-4.2 0.8 h0.1`} fill="none" stroke="#b05c2c" strokeWidth="1.3" strokeLinecap="round" />
);

/** A broad old landlord: bald on top, white at the sides, a great moustache, a cloth over one shoulder. */
function Bram({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#f3ead6" shade="#cdbd9c">
        <path d="M19 66 V52 Q32 57 45 52 V66 z" fill="#2f6b4f" {...EDGE} />
        <path d="M23 45.5 L20 53 M41 45.5 L44 53" stroke="#1f4a37" strokeWidth="3" />
      </Shoulders>
      <Head skin={SKINS.fair} rx={14.5} ry={14.5} y={28} />
      <path d="M18 22 C13 24 13.5 34 18 36.5 C20 33 19.5 27 20.5 23 z M46 22 C51 24 50.5 34 46 36.5 C44 33 44.5 27 43.5 23 z" fill="#f4f2ee" {...EDGE} />
      <path d="M24 17.5 Q28 14.5 33 15.5" {...LINE} stroke="#fff3df" strokeWidth="2.4" />
      <Brows state={state} x={[26, 38]} y={23} ink="#d9d4cb" width={3.2} />
      <Eyes state={state} x={[26.5, 37.5]} y={27.5} r={2.5} iris="#3b6ea5" />
      <path d="M22.5 32.5 q2 1.4 4 0 M37.5 32.5 q2 1.4 4 0" {...LINE} stroke="#e08a6a" strokeWidth="1.6" />
      <ellipse cx="32" cy="32" rx="3.6" ry="2.9" fill="#ec9a72" {...EDGE} strokeWidth={1.2} />
      <Mouth state={state} y={39.5} w={8} />
      <path d="M32 34.5 C28 32.5 23.5 34 21.5 38.5 C19.5 40.5 18 39.5 17 38 C17 43.5 24 45 28 42 C30 40.8 31 39.5 32 38.2 C33 39.5 34 40.8 36 42 C40 45 47 43.5 47 38 C46 39.5 44.5 40.5 42.5 38.5 C40.5 34 36 32.5 32 34.5 z" fill="#fbfaf6" {...EDGE} />
      <path d="M44 45 C50 45.5 55 49 56.5 54 L51 66 H42 C44 58 45 52 44 45 z" fill="#fdfdfb" {...EDGE} />
      <path d="M47.5 50 L45.5 64 M52 53 L49 63" {...LINE} stroke="#c8453a" strokeWidth="1.8" />
    </>
  );
}

/** A young barman with a flat cap askew, ginger curls, freckles and one brow always up. */
function Alfie({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#f6f1e4" shade="#cfc5b0">
        <path d="M14 48 L27 66 H8 C8 57 10 51 14 48 z M50 48 L37 66 H56 C56 57 54 51 50 48 z" fill="#7a3f8c" {...EDGE} />
        <path d="M14 54 l5 12 M50 54 l-5 12" stroke="#d6a9e2" strokeWidth="1.4" />
      </Shoulders>
      <Head skin={SKINS.pale} rx={11.5} ry={14} y={30} />
      <path d="M20 29 C16.5 27 17 21 21 19 L43.5 18 C48 21 47.5 27 44 29.5 C44.5 26 43 23.5 41 22 C37 25 33 21.5 29.5 24 C26 22.5 22.5 24 20 29 z" fill="#e0692a" {...EDGE} />
      <g transform="rotate(-8 32 16)">
        <path d="M17.5 18.5 C16 8 26 5.5 34 6.5 C43 6.5 49 11 47.5 18.5 z" fill="#5d7050" {...EDGE} />
        <path d="M17 18 C11.5 18 9.5 21 10.5 23 C16 20.5 28 20 34 20.5 L47.5 18.5 Q33 16 17 18 z" fill="#435338" {...EDGE} />
        <path d="M24 9.5 L22 16 M32 7.5 V16 M40 8.5 L42 16 M19.5 13 Q33 9.5 46.5 13" stroke="#8ba179" strokeWidth="1.1" fill="none" />
      </g>
      <Brows state={state} x={[26.5, 38]} y={26} tilt={-1.4} ink="#b04a18" />
      <Eyes state={state} x={[27, 37.5]} y={30.5} r={2.6} iris="#2f8f4e" />
      <Freckles x={24.5} y={34.5} />
      <Freckles x={39.5} y={34.5} />
      <Nose y={36} ink="#c98a63" />
      <Mouth state={state} y={39} w={10} idle={<path d="M27 38.6 q5.5 2.6 11.5 -1.6 q-0.6 5.6 -6 5.6 q-4.4 0 -5.5 -4 z" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <path d="M32 49.5 L24.5 45.5 V54 z M32 49.5 L39.5 45.5 V54 z" fill="#d8322f" {...EDGE} />
      <circle cx="32" cy="49.7" r="1.9" fill="#d8322f" {...EDGE} strokeWidth={1.2} />
    </>
  );
}

/** An innkeeper like a shut door: iron-gray beard, one brow for both eyes, a leather apron. */
function Grout({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#5b6478" shade="#3b4254">
        <path d="M16 66 V54 Q32 60 48 54 V66 z" fill="#8a4f2a" {...EDGE} />
        <path d="M17 54 L22 45.5 M47 54 L42 45.5" stroke="#5f3318" strokeWidth="3.4" />
        <circle cx="17.5" cy="56.5" r="1.4" fill="#f0c566" />
        <circle cx="46.5" cy="56.5" r="1.4" fill="#f0c566" />
      </Shoulders>
      <Head skin={SKINS.tan} rx={13.5} ry={14} y={27} />
      <path d="M18.5 27 C14.5 13 23 7 33 7.5 C44 7.5 50 14 45.5 27 C45 21.5 43 18 39 16.5 C33 19 26 17.5 23.5 17 C20.5 19 19.5 22 18.5 27 z" fill="#6d7280" {...EDGE} />
      <path d="M22 13.5 Q28 10 35 11.5" {...LINE} stroke="#a5abba" strokeWidth="1.8" />
      <Eyes state={state} x={[26.3, 37.7]} y={27.5} r={2.3} iris="#4b5563" />
      <path d="M21.5 25.3 h9.5 M33 25.3 h9.5" stroke={SKINS.tan.shade} strokeWidth="2.6" strokeLinecap="round" opacity={state === "idle" ? 1 : 0} />
      <Brows state={state} x={[26, 38]} y={22.8} tilt={2.6} ink="#4a4f5c" width={4} />
      <path d="M40.5 29.5 l3.4 4.6" {...LINE} stroke="#f2c9a6" strokeWidth="1.7" />
      <path d="M29.5 31.5 q2.5 3.6 5 0" {...LINE} stroke="#8c5228" strokeWidth="1.9" />
      <path d="M18.4 29 C17.5 43 22 55.5 32 56.5 C42 55.5 46.5 43 45.6 29 C43.5 33 41 34.6 37.5 34.4 Q32 32.6 26.5 34.4 C23 34.6 20.5 33 18.4 29 z" fill="#8b909e" {...EDGE} />
      <path d="M25 44 q1.5 4.5 4 7.5 M39 44 q-1.5 4.5 -4 7.5 M32 46 v7" {...LINE} stroke="#5f6473" strokeWidth="1.7" />
      <Mouth state={state} y={39.2} w={7} idle={<path d="M28 40 q4 -1.8 8 0" {...LINE} strokeWidth={2.2} />} />
    </>
  );
}

/** A small quick landlady: silver curls up in a spotted scarf, gold hoops, sleeves already rolled. */
function Dot({ state }: BustProps): ReactElement {
  return (
    <>
      <Shoulders fill="#2f9aa8" shade="#1d6a78">
        <path d="M20 66 V53 Q32 58 44 53 V66 z" fill="#fff8ec" {...EDGE} />
        <path d="M22 45.5 Q32 56 42 45.5 L45.5 48.5 Q32 61.5 18.5 48.5 z" fill="#fff8ec" {...EDGE} />
      </Shoulders>
      <Head skin={SKINS.brown} rx={12} ry={13} y={30} />
      <path d="M20 30 C15.5 29 15.5 21.5 20.5 20 H43.5 C48.5 21.5 48.5 29 44 30 C44.5 25.5 41.5 23.5 38.5 25 C35.5 21.5 31 22 29 25 C26 22.5 21 24.5 20 30 z" fill="#dfe3ec" {...EDGE} />
      <path d="M18.5 21.5 C18 11 24 7.5 32 7.5 C40 7.5 46 11 45.5 21.5 Q32 15.5 18.5 21.5 z" fill="#d6336c" {...EDGE} />
      <path d="M36 9 C32 2.5 40 0.5 41.5 6 C46 2 51.5 7 46 11.5 C43 13.5 38.5 12.5 36 9 z" fill="#d6336c" {...EDGE} />
      <g fill="#fff3f6">
        <circle cx="25" cy="14.5" r="1.5" />
        <circle cx="31.5" cy="11.3" r="1.5" />
        <circle cx="38" cy="14.2" r="1.5" />
        <circle cx="22.4" cy="18.4" r="1.2" />
        <circle cx="42" cy="18" r="1.2" />
        <circle cx="45.4" cy="8" r="1.2" />
      </g>
      <Brows state={state} x={[26.5, 37.5]} y={26} tilt={-0.6} ink="#cfd4df" />
      <Eyes state={state} x={[26.8, 37.2]} y={30.5} r={2.7} iris="#4a2413" />
      <path d="M23 35.6 q1.8 1.2 3.6 0 M37.4 35.6 q1.8 1.2 3.6 0" {...LINE} stroke="#d4705c" strokeWidth="1.7" />
      <Nose y={35.5} ink="#6b3a22" />
      <Mouth state={state} y={38.4} w={9} idle={<path d="M27.5 37.8 q4.5 1.4 9 0 q-0.8 4.4 -4.5 4.4 t-4.5 -4.4 z" fill="#fffdf5" {...EDGE} strokeWidth={1.3} />} />
      <g fill="none" stroke="#ffcf4a" strokeWidth="1.8">
        <circle cx="19.4" cy="37.4" r="2.4" />
        <circle cx="44.6" cy="37.4" r="2.4" />
      </g>
      <path d="M8 57 q4 -2 8 0 M48 57 q4 -2 8 0" {...LINE} stroke={INK} strokeWidth="1.5" />
    </>
  );
}

export const BARTENDER_BUSTS: Readonly<Record<BartenderId, (props: BustProps) => ReactElement>> = { bram: Bram, alfie: Alfie, grout: Grout, dot: Dot };
