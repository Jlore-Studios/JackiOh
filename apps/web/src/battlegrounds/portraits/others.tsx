// The busts of the heroes who show no human face (#9951): the helmeted, the felines, the spirit and the machine.

import type { ReactElement } from "react";

import { EDGE, INK, LINE, SKINS, type BustProps, type HeroState } from "./ink.ts";
import { Brows, Eyes, Mouth, Nose } from "./parts.tsx";

/** What burns behind a visor or a lamp in each state. */
const GLOW: Readonly<Record<HeroState, string>> = { idle: "#ffe27a", hurt: "#ff8a3d", out: "#4a5068", won: "#fff8c9" };

/** A huge, calm knight: a bucket of a helmet, broad plates, and a gull that has settled on top. */
export function Dfender({ state }: BustProps): ReactElement {
  const steel = "#a9bdd3";
  return (
    <>
      <path d="M0 66 C-1 50 8 43 20 44 H44 C56 43 65 50 64 66 z" fill="#7e96b3" {...EDGE} />
      <path d="M1 56 Q10 44 21 50 V66 M63 56 Q54 44 43 50 V66" fill={steel} {...EDGE} />
      <path d="M15 24 C15 13 23 10 32 10 C41 10 49 13 49 24 V44 Q41 51 32 51 Q23 51 15 44 z" fill={steel} />
      <path d="M38 10.5 C45 11.5 49 15 49 24 V44 Q43 49.5 38 50.5 z" fill="#6d86a5" />
      <path d="M15 24 C15 13 23 10 32 10 C41 10 49 13 49 24 V44 Q41 51 32 51 Q23 51 15 44 z" fill="none" {...EDGE} strokeWidth={2} />
      <path d="M17 26 H47 V34 H17 z" fill="#10131f" {...EDGE} />
      <Eyesight state={state} />
      <path d="M29.5 11 H34.5 V26 H29.5 z M29.5 34 H34.5 V50 H29.5 z" fill="#e2b64a" {...EDGE} strokeWidth={1.2} />
      <path d="M21 39 v5 M25 40 v5.5 M39 40 v5.5 M43 39 v5" {...LINE} strokeWidth="1.8" />
      {(state === "hurt" || state === "out") && <path d="M44 13 l-5 5 3 3 -4 4" {...LINE} strokeWidth="1.8" />}
      <g transform="translate(4 2)">
        <path d="M21 9 C22 4 30 2 35 5 L45 4 L39 9.5 C36 13 24 13 21 9 z" fill="#ffffff" {...EDGE} />
        <path d="M31 7 Q38 5 45 4 L39 9.5 Q34 10 31 7 z" fill="#8fa0b5" {...EDGE} strokeWidth={1} />
        <circle cx="21.5" cy="6" r="3.8" fill="#ffffff" {...EDGE} />
        <path d="M18 5.5 L12.5 7.5 L18.5 8.5 z" fill="#ff9a2e" {...EDGE} strokeWidth={1.1} />
        <circle cx="20.8" cy="5.2" r=".9" fill={INK} />
      </g>
    </>
  );
}

/** The knight's eyes, two lights in the slit. */
function Eyesight({ state }: BustProps): ReactElement {
  const light = { ...LINE, stroke: GLOW[state], strokeWidth: 2.6 };
  if (state === "out") return <path d="M21 28 l4 4 m0 -4 l-4 4 M39 28 l4 4 m0 -4 l-4 4" {...light} stroke="#a9bdd3" strokeWidth="1.8" />;
  if (state === "won") return <path d="M20 31.5 q3 -4 6 0 M38 31.5 q3 -4 6 0" {...light} />;
  if (state === "hurt") return <path d="M20.5 28 l5 2 -5 2 M38.5 30 h5" {...light} />;
  return <path d="M21 30 h4.5 M38.5 30 h4.5" {...light} strokeWidth={3.6} />;
}

/** Two of the same cat, in the same scarf. */
export function Felinors({ state }: BustProps): ReactElement {
  return (
    <>
      <g transform="translate(19 -5)">
        <Cat state={state} />
      </g>
      <g transform="translate(-6 5)">
        <Cat state={state} />
      </g>
    </>
  );
}

function Cat({ state }: BustProps): ReactElement {
  const fur = "#ff9f3d";
  return (
    <>
      <path d="M10 70 C10 52 17 47 26 47 C35 47 42 52 42 70 z" fill={fur} {...EDGE} />
      <path d="M13 28 L11.5 11 L23 19 H29 L40.5 11 L39 28 z" fill={fur} {...EDGE} />
      <path d="M15 22 L14.5 16 L19 19.5 z M37 22 L37.5 16 L33 19.5 z" fill="#ff7bb8" />
      <path d="M11 31 C11 21 18 18 26 18 C34 18 41 21 41 31 C41 40 34 44 26 44 C18 44 11 40 11 31 z" fill={fur} {...EDGE} />
      <path d="M26 18.5 v5 M21.5 19 v3.5 M30.5 19 v3.5 M12 32 h3.5 M40 32 h-3.5" {...LINE} stroke="#b9540f" strokeWidth="2.2" />
      <ellipse cx="26" cy="37" rx="7" ry="5" fill="#fff3df" />
      <Eyes state={state} x={[20, 32]} y={29} r={3} iris="#15803d" />
      <path d="M24.3 33.5 h3.4 L26 35.5 z" fill="#d6336c" {...EDGE} strokeWidth={1} />
      <Mouth state={state} x={26} y={38} w={7} idle={<path d="M22.5 37 q1.7 2.8 3.5 0 q1.7 2.8 3.5 0" {...LINE} strokeWidth="1.6" />} />
      <path d="M12 43 Q26 52 40 43 L42 50 Q26 59 10 50 z" fill="#f4f7ff" {...EDGE} />
      <path d="M15.5 45 l-1.5 7 M21.5 47.3 l-.7 7 M30.5 47.3 l.7 7 M36.5 45 l1.5 7" stroke="#c22aa0" strokeWidth="3.2" />
    </>
  );
}

/** A wind spirit: a face in blue silk, a storm for a crown and a cloud for a beard. */
export function Zephrys({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M2 66 C6 50 18 50 24 46 H40 C46 50 58 50 62 66 z" fill="#2f6fd6" {...EDGE} />
      <path d="M8 60 Q20 52 30 60 T56 58" {...LINE} stroke="#ffd24a" strokeWidth="2.4" />
      <path d="M18 24 C18 14 46 14 46 24 V36 C46 46 38 50 32 50 C26 50 18 46 18 36 z" fill="#58b4f5" {...EDGE} />
      <path d="M38 17 C43 18 46 20 46 24 V36 C46 44 41 48 37 49 Q44 34 38 17 z" fill="#2f7fd1" />
      <Brows state={state} x={[25.5, 38.5]} y={25.5} tilt={3} width={3.2} ink="#ffffff" />
      <Eyes state={state} x={[25.5, 38.5]} y={30.5} r={3} iris="#a86a1f" ink="#0b2550" />
      <path d="M32 31 q3.5 5 -.5 5" {...LINE} stroke="#1d4f96" strokeWidth="1.8" />
      <path d="M15 38 C12 45 18 48 20 48 C20 55 28 57 32 54 C36 57 44 55 44 48 C46 48 52 45 49 38 C46 41 42 37 38 38.5 C35 36.5 34 38 32 38 C30 38 29 36.5 26 38.5 C22 37 18 41 15 38 z" fill="#ffffff" {...EDGE} />
      <path d="M22 45 q3 3 6 0 M36 48 q3 3 6 -1" {...LINE} stroke="#a9c8ee" />
      <Mouth state={state} y={43} w={8} ink="#0b2550" />
      <path d="M12 23 C4 21 7 11 15 13 C15 5 26 3 30 8 C35 0 48 3 47 11 C56 9 60 19 52 22 C44 26 20 26 12 23 z" fill="#ffffff" {...EDGE} />
      <path d="M20 18 C17 12 26 10 27 15 C27.5 18 24 18.5 23.5 16.5 M37 18 C34 11 45 9 45.5 15 C45.5 18.5 41 18.5 41 16" {...LINE} stroke="#5f9be0" />
      <circle cx="17" cy="35" r="3.2" fill="none" stroke="#ffd24a" strokeWidth="2.2" />
    </>
  );
}

/** A lion of a man: a gray-streaked mane with cat ears in it, black iron over tweed. */
export function Yates({ state }: BustProps): ReactElement {
  return (
    <>
      <path d="M13 20 L16 2 L28 9 z M51 20 L48 2 L36 9 z" fill="#a5672f" {...EDGE} />
      <path d="M17 13 L18 6 L23 9.5 z M47 13 L46 6 L41 9.5 z" fill="#ffb09c" />
      <path d="M32 5 L40 6 L48 9 L53 16 L60 22 L57 30 L62 38 L55 43 L56 52 L46 53 H18 L8 52 L9 43 L2 38 L7 30 L4 22 L11 16 L16 9 L24 6 z" fill="#a5672f" {...EDGE} />
      <path d="M48 9 L53 16 L60 22 L57 30 L62 38 L55 43 L56 52 L46 53 Q56 30 48 9 z" fill="#6f3f18" />
      <path d="M17 13 Q10 24 12 36 M24 9 Q19 13 18 18 M44 11 Q50 20 49 34 M11 42 L15 48 M54 40 L50 47" {...LINE} stroke="#d6d3d0" strokeWidth="2.6" />
      <path d="M4 66 C5 54 16 50 24 48 H40 C48 50 59 54 60 66 z" fill="#a08a5c" {...EDGE} />
      <path d="M2 66 C1 54 10 49 20 50 L24 66 z M62 66 C63 54 54 49 44 50 L40 66 z" fill="#2b2d3a" {...EDGE} />
      <path d="M8 57 Q12 53 18 54 M46 54 Q52 53 56 57" {...LINE} stroke="#8088a0" />
      <path d="M19 26 C19 17 25 15 32 15 C39 15 45 17 45 26 C45 36 40 43 32 43 C24 43 19 36 19 26 z" fill={SKINS.tan.lit} {...EDGE} />
      <path d="M38 16 C43 17.5 45 20 45 26 C45 35 41 41 36 42.5 Q43 28 38 16 z" fill={SKINS.tan.shade} />
      <path d="M19 32 C22 34 27 34 32 33.5 C37 34 42 34 45 32 C46 44 40 54 32 55 C24 54 18 44 19 32 z" fill="#a5672f" {...EDGE} />
      <path d="M25 45 L28 52 M39 45 L36 52" {...LINE} stroke="#d6d3d0" />
      <Brows state={state} x={[26, 38]} y={22.5} tilt={2.5} width={3} ink="#3a2210" />
      <Eyes state={state} x={[26, 38]} y={27} r={2.7} iris="#b8860b" />
      <Nose y={33} ink="#7d472a" />
      <Mouth state={state} y={39} w={9} ink="#24120a" />
    </>
  );
}

/** A war machine: a riveted head with two lamps, a saw at each shoulder. */
export function Shredder({ state }: BustProps): ReactElement {
  return (
    <>
      <Saw x={10} y={44} />
      <Saw x={54} y={44} />
      <path d="M16 66 L20 48 H44 L48 66 z" fill="#7a1f24" {...EDGE} />
      <path d="M27 42 H37 V52 H27 z" fill="#4a5068" {...EDGE} />
      <path d="M32 11 V4" {...LINE} strokeWidth="3" />
      <circle cx="32" cy="4.5" r="3" fill={GLOW[state]} {...EDGE} />
      <path d="M17 12 H47 L51 21 V37 L44 44 H20 L13 37 V21 z" fill="#c3cad8" />
      <path d="M41 12 H47 L51 21 V37 L44 44 H39 z" fill="#838da5" />
      <path d="M17 12 H47 L51 21 V37 L44 44 H20 L13 37 V21 z" fill="none" {...EDGE} strokeWidth={2} />
      <path d="M13 18.5 H51 V31 H13 z" fill="#1a1622" {...EDGE} />
      <Lamps state={state} />
      <path d={state === "won" ? "M20 34 H44 L41 41 H23 z" : "M20 35 H44 V40.5 H20 z"} fill="#1a1622" {...EDGE} />
      <path
        d={state === "hurt" || state === "out" ? "M21 40.5 l3 -3 3 3 3 -3 3 3 3 -3 3 3 3 -3" : "M21 35 l3 4 3 -4 3 4 3 -4 3 4 3 -4 3 4 2 -4"}
        {...LINE}
        stroke="#e8eaf2"
        strokeWidth="1.8"
      />
      <path d="M18 15.5 h.1 M46 15.5 h.1" {...LINE} strokeWidth="2.6" />
      {(state === "hurt" || state === "out") && <path d="M37 12.5 l-4 4 5 2" {...LINE} strokeWidth="1.8" />}
    </>
  );
}

/** Its two lamps: red and level, one failing, both dead, or both wide. */
function Lamps({ state }: BustProps): ReactElement {
  const lamp = { ...LINE, stroke: "#ff4d3d", strokeWidth: 3 };
  if (state === "out") return <path d="M20 22 l5.5 5.5 m0 -5.5 l-5.5 5.5 M38.5 22 l5.5 5.5 m0 -5.5 l-5.5 5.5" {...lamp} stroke="#838da5" strokeWidth="2.2" />;
  if (state === "won") return <path d="M18.5 27 q4.5 -6.5 9 0 M36.5 27 q4.5 -6.5 9 0" {...lamp} />;
  return (
    <>
      {state === "hurt" ? <path d="M20 22 l5 2.7 -5 2.7" {...lamp} /> : <circle cx="22.5" cy="24.7" r="4.4" fill="#ff4d3d" />}
      <circle cx="41.5" cy="24.7" r="4.4" fill="#ff4d3d" />
      <circle cx="40.5" cy="23.5" r="1.4" fill="#ffe1d6" />
      {state === "idle" && <circle cx="21.5" cy="23.5" r="1.4" fill="#ffe1d6" />}
    </>
  );
}

const SAW_TEETH = 10;
const SAW_OUTER = 12;
const SAW_INNER = 8.5;

function Saw({ x, y }: { x: number; y: number }): ReactElement {
  const points = Array.from({ length: SAW_TEETH * 2 }, (_unused, index) => {
    const [angle, r] = [(index * Math.PI) / SAW_TEETH, index % 2 === 0 ? SAW_OUTER : SAW_INNER];
    return `${(x + r * Math.cos(angle)).toFixed(1)},${(y + r * Math.sin(angle)).toFixed(1)}`;
  });
  return (
    <>
      <polygon points={points.join(" ")} fill="#e8eaf2" {...EDGE} />
      <circle cx={x} cy={y} r="3.5" fill="#ff7a3d" {...EDGE} />
    </>
  );
}
