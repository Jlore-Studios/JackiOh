// R10041003: the stickers of the emotes an account collects (R10041002), drawn as `EmojiArt.tsx` draws the free ones:
// original inline SVG in a 48-unit box, no `<text>`. Their motion lives in collected.css (`ec-…`), which Reduce Motion
// holds still. A card character is drawn in its card art's own hat, coat and colors.

import type { ReactElement, ReactNode } from "react";

import type { CollectedEmoteId } from "@jackioh/shared";

import "./collected.css";

const INK = "#3a2a12";
const RIM = "#5a3d1a";
const GOLD = "#f0c04a";
const GOLD_LIGHT = "#fbe7b0";
const SKIN = "#f2c9a0";
const CREAM = "#f7ead0";
const NIGHT = "#1d1408";
/** A stroke in the stickers' ink, round-capped. */
const LINE = { fill: "none", stroke: INK, strokeWidth: 2.4, strokeLinecap: "round", strokeLinejoin: "round" } as const;
const EDGE = { stroke: INK, strokeWidth: 1.8, strokeLinejoin: "round" } as const;

function Frame({ children }: { children: ReactNode }): ReactElement {
  return (
    <svg viewBox="0 0 48 48" className="emote-emoji-svg emote-collected-svg" aria-hidden="true">
      {children}
    </svg>
  );
}

/** Two round eyes at `y`, `gap` either side of the middle. */
function Eyes({ y, gap, r = 2.4, fill = INK }: { y: number; gap: number; r?: number; fill?: string }): ReactElement {
  return (
    <>
      <circle cx={24 - gap} cy={y} r={r} fill={fill} />
      <circle cx={24 + gap} cy={y} r={r} fill={fill} />
    </>
  );
}

/** A felinor's head: two ears, whiskers and a nose, at `x`, `y`. */
function Cat({ x, y, fur, children }: { x: number; y: number; fur: string; children: ReactNode }): ReactElement {
  return (
    <g transform={`translate(${String(x)} ${String(y)})`}>
      <path d="M-9 -4 L-10 -15 L-3 -9 Z M9 -4 L10 -15 L3 -9 Z" fill={fur} {...EDGE} />
      <ellipse cx="0" cy="0" rx="11" ry="10" fill={fur} {...EDGE} />
      <path d="M-7.6 -8 L-8.4 -12 L-5.4 -9.6 Z M7.6 -8 L8.4 -12 L5.4 -9.6 Z" fill="#e8a0a0" />
      <path d="M-1.6 2 h3.2 l-1.6 2 z" fill="#c0453f" />
      <path d="M-14 1 l6 1 M-14 5 l6 -1 M14 1 l-6 1 M14 5 l-6 -1" stroke={INK} strokeWidth="1" strokeLinecap="round" />
      {children}
    </g>
  );
}

function drawing(emote: CollectedEmoteId): ReactElement {
  switch (emote) {
    case "popcorn":
      return (
        <>
          <g className="ec-toss">
            <path d="M14 12 q-3 -5 2 -6 q2 -4 5 -1 q5 -1 4 4 q3 4 -2 5 q-3 3 -5 0 q-4 1 -4 -2" fill={CREAM} {...EDGE} />
            <path d="M28 9 q-1 -5 4 -5 q4 -3 6 2 q4 2 1 5 q0 4 -4 3 q-4 2 -5 -1 q-3 -1 -2 -4" fill={GOLD_LIGHT} {...EDGE} />
          </g>
          <circle cx="15" cy="20" r="5" fill={GOLD_LIGHT} {...EDGE} />
          <circle cx="24" cy="18" r="5.5" fill={CREAM} {...EDGE} />
          <circle cx="33" cy="20" r="5" fill={GOLD_LIGHT} {...EDGE} />
          <path d="M9 21 h30 l-4 23 h-22 z" fill="#f7ead0" {...EDGE} />
          <path d="M14.5 21 h5 l1 23 h-4 z M28.5 21 h5 l-2 23 h-4 z" fill="#d4574a" />
          <path d="M9 21 h30 l-4 23 h-22 z" fill="none" {...EDGE} />
        </>
      );
    case "coffee":
      return (
        <>
          <path className="ec-rise" d="M16 15 q-4 -4 0 -7 t0 -6 M24 15 q-4 -4 0 -7 t0 -6 M32 15 q-4 -4 0 -7 t0 -6" fill="none" stroke="#c2d0e0" strokeWidth="2.4" strokeLinecap="round" />
          <path d="M36 23 q9 -1 8 6 q-1 7 -11 7" fill="none" stroke="#c0453f" strokeWidth="4" />
          <path d="M8 19 h30 v14 q0 9 -9 9 h-12 q-9 0 -9 -9 z" fill="#d4574a" {...EDGE} />
          <ellipse cx="23" cy="19" rx="15" ry="4" fill="#4a2c14" {...EDGE} />
          <path d="M14 28 q3 -3 6 0 M26 28 q3 -3 6 0" {...LINE} strokeWidth={2} />
          <path d="M18 33.5 q5 4 10 0" {...LINE} strokeWidth={2} />
        </>
      );
    case "dice":
      return (
        <>
          <g className="ec-tumble">
            <rect x="5" y="17" width="22" height="22" rx="5" fill="#f7ead0" transform="rotate(-14 16 28)" {...EDGE} />
            <g transform="rotate(-14 16 28)" fill={INK}>
              <circle cx="10.5" cy="22.5" r="2" />
              <circle cx="21.5" cy="22.5" r="2" />
              <circle cx="16" cy="28" r="2" />
              <circle cx="10.5" cy="33.5" r="2" />
              <circle cx="21.5" cy="33.5" r="2" />
            </g>
          </g>
          <g className="ec-tumble ec-late">
            <rect x="25" y="8" width="19" height="19" rx="4.5" fill="#d4574a" transform="rotate(18 34.5 17.5)" {...EDGE} />
            <g transform="rotate(18 34.5 17.5)" fill={CREAM}>
              <circle cx="30" cy="13" r="1.9" />
              <circle cx="34.5" cy="17.5" r="1.9" />
              <circle cx="39" cy="22" r="1.9" />
            </g>
          </g>
          <path d="M31 40 q6 1 10 -3" {...LINE} strokeWidth={1.6} />
        </>
      );
    case "mind-blown":
      return (
        <>
          <g className="ec-boom">
            <path d="M12 16 q-7 -2 -4 -7 q1 -5 7 -3 q4 -6 9 -3 q6 -3 9 3 q6 -2 7 3 q3 5 -4 7 z" fill="#e8823a" {...EDGE} />
            <path d="M18 15 q-3 -5 2 -6 q4 -4 8 0 q5 1 2 6 z" fill={GOLD_LIGHT} />
          </g>
          <path d="M5 22 q0 22 19 22 t19 -22 l-6 -3 -6 3 -7 -4 -7 4 -6 -3 z" fill={GOLD} {...EDGE} />
          <circle cx="17" cy="28" r="4" fill={CREAM} stroke={INK} strokeWidth="1.6" />
          <circle cx="31" cy="28" r="4" fill={CREAM} stroke={INK} strokeWidth="1.6" />
          <Eyes y={28} gap={7} r={1.6} />
          <ellipse cx="24" cy="37.5" rx="3.6" ry="4" fill={INK} />
        </>
      );
    case "clover":
      return (
        <g className="ec-sway">
          <path d="M24 25 q2 11 -5 20" fill="none" stroke="#2c6b4d" strokeWidth="3.2" strokeLinecap="round" />
          {[0, 90, 180, 270].map((turn) => (
            <g key={turn} transform={`rotate(${String(turn)} 24 23)`}>
              <path d="M24 23 C10 17 14 3 24 9 C34 3 38 17 24 23 Z" fill="#4ec98a" stroke="#1b3b2b" strokeWidth="1.8" strokeLinejoin="round" />
              <path d="M24 21 V13" stroke="#b9d4b0" strokeWidth="1.6" strokeLinecap="round" />
            </g>
          ))}
          <path className="ec-twinkle" d="M39 6 l1.4 3.6 3.6 1.4 -3.6 1.4 -1.4 3.6 -1.4 -3.6 -3.6 -1.4 3.6 -1.4 z" fill={GOLD_LIGHT} />
        </g>
      );
    case "melting":
      return (
        <>
          <ellipse cx="24" cy="42" rx="21" ry="4.5" fill="#dcb254" stroke={RIM} strokeWidth="2" />
          <g className="ec-sag">
            <path d="M5 23 q1 -19 19 -19 t19 19 q1 8 -2 13 q-2 5 -5 1 q-3 -4 -5 2 q-2 5 -6 0 q-3 -4 -5 1 q-3 5 -6 0 q-2 -4 -5 0 q-4 -6 -4 -17" fill={GOLD} stroke={RIM} strokeWidth="2.4" strokeLinejoin="round" />
            <path d="M13 19 q4 -4 8 0" {...LINE} />
            <path d="M28 21 q4 -4 8 0" {...LINE} />
            <path d="M16 27 q8 7 16 3" {...LINE} />
          </g>
        </>
      );
    case "snail":
      return (
        <g className="ec-crawl">
          <path d="M3 41 q18 2 34 0 q8 -1 7 -10 q-1 -5 -5 -4 q-4 1 -4 7 l-26 -1 q-5 3 -6 8" fill="#b9d4b0" {...EDGE} />
          <path d="M38 27 l-3 -9 M42 27 l3 -8" {...LINE} strokeWidth={1.8} />
          <circle cx="35" cy="17" r="2" fill={INK} />
          <circle cx="45" cy="18" r="2" fill={INK} />
          <circle cx="20" cy="24" r="14" fill="#c9824a" {...EDGE} />
          <path d="M20 24 q0 -5 5 -4 q5 2 3 8 q-3 7 -11 5 q-8 -4 -5 -12 q4 -8 13 -6" fill="none" stroke={INK} strokeWidth="2" strokeLinecap="round" />
          <path d="M38 34 q3 2 5 -1" {...LINE} strokeWidth={1.5} />
        </g>
      );
    case "vanilla-nod":
      return (
        <>
          <path d="M8 46 q1 -10 11 -10 h10 q10 0 11 10 z" fill="#e8eaf2" {...EDGE} />
          <path d="M19 36 q5 5 10 0" fill="none" stroke="#9aa1b8" strokeWidth="2" />
          <g className="ec-nod">
            <ellipse cx="24" cy="21" rx="13" ry="15" fill={SKIN} {...EDGE} />
            <path d="M10.5 20 q-1 -16 13.5 -16 t13.5 16 q-2 -7 -6 -8 q-9 2 -15 0 q-5 2 -6 8" fill="#8a5a2b" {...EDGE} />
            <path d="M15.5 21 h5.5 M27 21 h5.5" {...LINE} />
            <path d="M20 29.5 h8" {...LINE} />
          </g>
          <path d="M37 42 l4 -10 4 10 z" fill="#d0874f" {...EDGE} strokeWidth={1.3} />
          <circle cx="41" cy="30" r="4.4" fill="#fdf6e3" {...EDGE} strokeWidth={1.3} />
        </>
      );
    case "gary-wink":
      return (
        <>
          <path d="M8 46 q1 -9 11 -9 h10 q10 0 11 9 z" fill="#c0453f" {...EDGE} />
          <path d="M24 38 v8 M16 41 h16" stroke={GOLD} strokeWidth="1.6" />
          <ellipse cx="24" cy="25" rx="12.5" ry="13" fill={SKIN} {...EDGE} />
          <path d="M5 16 q19 7 38 0 q-2 -3 -7 -3 q-1 -10 -6 -9 q-6 3 -12 0 q-5 -1 -6 9 q-5 0 -7 3" fill="#4a3c1a" {...EDGE} />
          <path d="M12.5 13.5 q11 4 23 0" stroke="#d4574a" strokeWidth="2.6" fill="none" />
          <circle cx="18" cy="24" r="2.4" fill={INK} />
          <path className="ec-wink" d="M27 24.5 q3.5 -3 7 0" {...LINE} />
          <path d="M16 30 q9 8 16 -1 q-8 3 -16 1" fill={CREAM} {...EDGE} strokeWidth={1.5} />
          <g className="ec-flip">
            <circle cx="41" cy="31" r="5" fill="#e8eaf2" {...EDGE} strokeWidth={1.4} />
            <circle cx="41" cy="31" r="2.6" fill="none" stroke="#9aa1b8" strokeWidth="1.2" />
          </g>
        </>
      );
    case "timmy-dash":
      return (
        <>
          <path className="ec-streak" d="M2 15 h11 M0 24 h9 M3 33 h10" stroke="#c2d0e0" strokeWidth="2.6" strokeLinecap="round" />
          <g className="ec-dash">
            <path d="M22 46 l2 -9 h12 l4 9 z" fill="#d4574a" {...EDGE} />
            <ellipse cx="29" cy="23" rx="13" ry="14" fill={SKIN} {...EDGE} />
            <path d="M16 17 q2 -12 14 -12 q11 1 12 11 z" fill="#a8622c" {...EDGE} />
            <path d="M16 16 q13 -4 26 0 v4 q-13 -4 -26 0 z" fill="#c0453f" {...EDGE} strokeWidth={1.4} />
            <path d="M16 18 l-9 -3 2 5 -4 3 11 -1" fill="#c0453f" {...EDGE} strokeWidth={1.4} />
            <circle cx="28" cy="24" r="2.3" fill={INK} />
            <circle cx="37" cy="24" r="2.3" fill={INK} />
            <path d="M26 30 q7 7 12 0 z" fill={INK} />
          </g>
          <circle cx="13" cy="40" r="6" fill={CREAM} {...EDGE} />
          <path d="M13 34 v-2.4 M13 40 l2.6 -2.6" {...LINE} strokeWidth={1.7} />
        </>
      );
    case "dfender-block":
      return (
        <>
          <ellipse cx="25" cy="16" rx="12" ry="12" fill={SKIN} {...EDGE} />
          <path d="M12.5 17 q-1 -14 12.5 -14 t12.5 14 l-5 -1 q-7 -3 -15 0 z" fill="#9aa1b8" {...EDGE} />
          <path d="M25 3 v10" stroke="#e8eaf2" strokeWidth="2.4" strokeLinecap="round" />
          <Eyes y={19} gap={4.5} r={1.9} />
          <g className="ec-brace">
            <path d="M8 22 q16 -6 32 0 v9 q-2 11 -16 15 q-14 -4 -16 -15 z" fill="#5f93c2" {...EDGE} strokeWidth={2.2} />
            <path d="M12 25 q12 -4 24 0 v6 q-2 8 -12 11 q-10 -3 -12 -11 z" fill="#c2d0e0" />
            <path d="M24 23 v19 M12 30 h24" stroke="#5f93c2" strokeWidth="3" />
          </g>
          <path className="ec-twinkle" d="M42 17 l1.2 3 3 1.2 -3 1.2 -1.2 3 -1.2 -3 -3 -1.2 3 -1.2 z" fill={GOLD_LIGHT} />
        </>
      );
    case "shredder-beep":
      return (
        <>
          <path d="M24 9 v-5" {...LINE} />
          <circle className="ec-blink" cx="24" cy="4" r="3" fill="#ff5a36" />
          <rect x="9" y="9" width="30" height="24" rx="5" fill="#9aa1b8" {...EDGE} strokeWidth={2.2} />
          <rect x="13" y="14" width="22" height="7" rx="3" fill={NIGHT} />
          <path className="ec-scan" d="M16 17.5 h5" stroke="#ff5a36" strokeWidth="3" strokeLinecap="round" />
          <path d="M16 26 v4 M20 26 v4 M24 26 v4 M28 26 v4 M32 26 v4" stroke="#3f4964" strokeWidth="2" strokeLinecap="round" />
          {[10, 38].map((x) => (
            <g key={x} transform={`translate(${String(x)} 39)`}>
              <path className="ec-saw" d="M0 -8 l2 3 3.5 -1 0 3.6 3 1.9 -2.4 2.6 1 3.4 -3.6 .4 -1.7 3.1 -3 -2 -3.4 1.2 -.6 -3.6 -3.2 -1.6 2.2 -2.8 -1.2 -3.4 3.6 -.6 z" fill="#e8eaf2" {...EDGE} strokeWidth={1.4} />
              <circle r="2" fill="#3f4964" />
            </g>
          ))}
        </>
      );
    case "crown":
      return (
        <>
          <g className="ec-crowning">
            <path d="M8 38 L4 14 L15 24 L24 7 L33 24 L44 14 L40 38 Z" fill={GOLD} {...EDGE} strokeWidth={2.2} />
            <path d="M8 38 h32 v6 h-32 z" fill="#c9953f" {...EDGE} strokeWidth={2.2} />
            <circle cx="4" cy="13" r="3" fill="#d4574a" {...EDGE} strokeWidth={1.4} />
            <circle cx="24" cy="6" r="3.4" fill="#5f93c2" {...EDGE} strokeWidth={1.4} />
            <circle cx="44" cy="13" r="3" fill="#d4574a" {...EDGE} strokeWidth={1.4} />
            <path d="M24 26 l4 5 -4 5 -4 -5 z" fill="#4ec98a" {...EDGE} strokeWidth={1.4} />
            <circle cx="13.5" cy="41" r="1.6" fill={GOLD_LIGHT} />
            <circle cx="24" cy="41" r="1.6" fill={GOLD_LIGHT} />
            <circle cx="34.5" cy="41" r="1.6" fill={GOLD_LIGHT} />
          </g>
          <path className="ec-twinkle" d="M36 18 l1.3 3.2 3.2 1.3 -3.2 1.3 -1.3 3.2 -1.3 -3.2 -3.2 -1.3 3.2 -1.3 z" fill="#ffffff" />
        </>
      );
    case "treasure":
      return (
        <>
          <path className="ec-lid" d="M6 20 q0 -13 12 -13 h12 q12 0 12 13 z" fill="#713f12" {...EDGE} strokeWidth={2.2} />
          <path d="M9 24 q3 -8 9 -5 q3 -6 8 -2 q6 -4 8 2 q5 -1 5 5 z" fill={GOLD} {...EDGE} />
          <g className="ec-toss">
            <circle cx="17" cy="14" r="3.4" fill={GOLD_LIGHT} {...EDGE} strokeWidth={1.4} />
            <path d="M30 9 l4 4 -4 5 -4 -5 z" fill="#7cc4f0" {...EDGE} strokeWidth={1.4} />
          </g>
          <path d="M5 24 h38 v18 h-38 z" fill="#a86a1f" {...EDGE} strokeWidth={2.2} />
          <path d="M12 24 v18 M36 24 v18" stroke={GOLD} strokeWidth="3.4" />
          <rect x="19.5" y="23" width="9" height="10" rx="2" fill={GOLD} {...EDGE} />
          <circle cx="24" cy="27" r="1.6" fill={INK} />
          <path d="M24 27.5 v3" stroke={INK} strokeWidth="1.6" strokeLinecap="round" />
        </>
      );
    case "felinors-purr":
      return (
        <>
          <g className="ec-lean-left">
            <Cat x={14} y={27} fur="#e8a45a">
              <path d="M-7 -1 q2.5 -3 5 0 M2 -1 q2.5 -3 5 0" {...LINE} strokeWidth={1.8} />
              <path d="M-4 5 q2 3 4 0 q2 3 4 0" {...LINE} strokeWidth={1.5} />
            </Cat>
          </g>
          <g className="ec-lean-right">
            <Cat x={34} y={27} fur="#c9824a">
              <path d="M-7 -1 q2.5 -3 5 0 M2 -1 q2.5 -3 5 0" {...LINE} strokeWidth={1.8} />
              <path d="M-4 5 q2 3 4 0 q2 3 4 0" {...LINE} strokeWidth={1.5} />
            </Cat>
          </g>
          <path d="M4 37 q10 5 20 1 q10 4 20 -1 v7 q-10 4 -20 0 q-10 4 -20 0 z" fill="#3d7bd4" {...EDGE} />
          <path d="M10 39 v6 M17 39.5 v6 M31 39.5 v6 M38 39 v6" stroke={CREAM} strokeWidth="2.4" />
          <path className="ec-heart" d="M24 12 C18 6 15 1 20 1 Q23 1 24 4 Q25 1 28 1 C33 1 30 6 24 12 Z" fill="#d4574a" {...EDGE} strokeWidth={1.4} />
        </>
      );
    case "silas-juggle":
      return (
        <>
          <g className="ec-orbit">
            <rect x="21" y="1" width="6.5" height="6.5" rx="1" fill="#d4574a" {...EDGE} strokeWidth={1.3} />
            <rect x="4" y="13" width="6.5" height="6.5" rx="1" fill="#4ec98a" {...EDGE} strokeWidth={1.3} />
            <rect x="37.5" y="13" width="6.5" height="6.5" rx="1" fill="#5f93c2" {...EDGE} strokeWidth={1.3} />
          </g>
          <path d="M12 46 q1 -9 7 -10 h10 q6 1 7 10 z" fill="#e8eaf2" {...EDGE} />
          <path d="M18 37 v9 M24 37 v9 M30 37 v9" stroke="#3f4964" strokeWidth="2" />
          <path d="M13 40 q-8 -3 -7 -13 M35 40 q8 -3 7 -13" fill="none" stroke={SKIN} strokeWidth="4.4" strokeLinecap="round" />
          <path d="M14 30 q-3 -20 10 -20 t10 20 z" fill="#8a5a2b" {...EDGE} />
          <ellipse cx="24" cy="24.5" rx="8.6" ry="10" fill={SKIN} {...EDGE} />
          <path d="M16 19 q8 -8 16 0 q-8 -3 -16 0" fill="#8a5a2b" />
          <path d="M19 23 l3 2 -3 2 M29 23 l-3 2 3 2" {...LINE} strokeWidth={1.7} />
          <path d="M19.5 29 q4.5 6 9 0 z" fill="#c0453f" {...EDGE} strokeWidth={1.3} />
        </>
      );
    case "fiender-pounce":
      return (
        <>
          <path d="M7 46 q1 -12 12 -12 h10 q11 0 12 12 z" fill="#2b3349" {...EDGE} />
          <ellipse cx="24" cy="30" rx="10.5" ry="10.5" fill={SKIN} {...EDGE} />
          <path d="M8 24 q16 5 32 0 q-1 -3 -6 -3 q-1 -7 -5 -7 h-10 q-4 0 -5 7 q-5 0 -6 3" fill="#141a2e" {...EDGE} />
          <rect x="14" y="26.5" width="8.5" height="7" rx="3.4" fill="#3f4964" {...EDGE} strokeWidth={1.5} />
          <rect x="25.5" y="26.5" width="8.5" height="7" rx="3.4" fill="#3f4964" {...EDGE} strokeWidth={1.5} />
          <path d="M16.5 29 l2.5 -1 M28 29 l2.5 -1" stroke="#c2d0e0" strokeWidth="1.6" strokeLinecap="round" />
          <path d="M20 37.5 q4 2.6 8 0" {...LINE} strokeWidth={1.6} />
          <g className="ec-pounce">
            <Cat x={24} y={12} fur="#e8a45a">
              <path d="M-6 -3 l4 2 M6 -3 l-4 2" {...LINE} strokeWidth={1.7} />
              <path d="M-4 4.6 h8 l-1.6 3 -1.4 -2 -1 2 -1 -2 -1.4 2 z" fill={CREAM} stroke={INK} strokeWidth="1" />
            </Cat>
            <path d="M12 19 q-5 0 -6 5 M36 19 q5 0 6 5" fill="none" stroke="#e8a45a" strokeWidth="4.4" strokeLinecap="round" />
          </g>
        </>
      );
    case "wagtoggle-roar":
      return (
        <>
          <path d="M4 46 q2 -13 14 -13 h12 q12 0 14 13 z" fill="#c0453f" {...EDGE} />
          <path d="M12 36 q12 8 24 0 l3 4 q-15 9 -30 0 z" fill={CREAM} {...EDGE} strokeWidth={1.4} />
          <g className="ec-roar">
            <circle cx="24" cy="25" r="13.5" fill="#f0a89a" {...EDGE} />
            <path d="M11 13 l-2 -10 8 5 7 -7 6 7 9 -4 -3 10 q-12 -4 -25 -1" fill="#c2d0e0" {...EDGE} transform="rotate(-7 24 10)" />
            <path d="M14 19 l6 3 M34 19 l-6 3" {...LINE} />
            <Eyes y={23.5} gap={5} r={1.8} />
            <ellipse cx="24" cy="32" rx="6" ry="5" fill={NIGHT} />
            <path d="M20 29 h8 v1.8 h-8 z" fill={CREAM} />
            <ellipse cx="24" cy="35" rx="3.4" ry="1.8" fill="#d4574a" />
            <path d="M12 29 q-2 9 6 11 M36 29 q2 9 -6 11" fill="none" stroke="#e8eaf2" strokeWidth="4" strokeLinecap="round" />
          </g>
          <path className="ec-shout" d="M40 22 q4 5 0 11 M44 18 q6 9 0 19 M8 22 q-4 5 0 11 M4 18 q-6 9 0 19" fill="none" stroke={GOLD} strokeWidth="2" strokeLinecap="round" />
        </>
      );
    case "big-max-boom":
      return (
        <>
          <path className="ec-boom" d="M24 1 l5 10 10 -6 -3 11 11 2 -9 8 7 9 -11 1 0 11 -10 -6 -9 7 -1 -11 -12 0 7 -9 -8 -8 11 -3 -3 -11 10 5 z" fill="#e8823a" {...EDGE} />
          <circle cx="24" cy="25" r="15" fill="#ffd24a" />
          <g className="ec-slam">
            <path d="M13 23 q0 -7 6 -7 h11 q7 0 7 7 v8 q0 7 -8 7 h-9 q-7 0 -7 -7 z" fill="#5a6582" {...EDGE} strokeWidth={2.2} />
            <path d="M18.5 16.5 v11 M24.5 16 v11.5 M30.5 16.5 v11" stroke={NIGHT} strokeWidth="1.8" strokeLinecap="round" />
            <path d="M13 28 q8 2 13 0 q4 2 1 5 q-5 3 -13 1" fill="#7a86a6" {...EDGE} />
            <circle cx="16" cy="20.5" r="1.3" fill={GOLD} />
            <circle cx="21.5" cy="20" r="1.3" fill={GOLD} />
            <circle cx="27.5" cy="20" r="1.3" fill={GOLD} />
            <circle cx="33.6" cy="20.5" r="1.3" fill={GOLD} />
          </g>
        </>
      );
    case "tyrant-glare":
      return (
        <>
          <path d="M6 46 q2 -12 12 -13 h12 q10 1 12 13 z" fill="#5a3d82" {...EDGE} />
          <path d="M14 46 l3 -11 M34 46 l-3 -11" stroke={CREAM} strokeWidth="2.4" />
          <path d="M12 17 l-5 -14 9 6 3 -8 5 7 5 -7 3 8 9 -6 -5 14 z" fill="#8d6bb5" {...EDGE} />
          <path d="M12 16 h24 q1 10 -3 17 q-4 6 -9 7 q-5 -1 -9 -7 q-4 -7 -3 -17" fill="#e8eaf2" {...EDGE} />
          <path d="M14 20 l8 4 M34 20 l-8 4" {...LINE} strokeWidth={2.8} />
          <g className="ec-glare">
            <path d="M15 24 l6.5 1.6 -1.6 2.4 q-4 0 -4.9 -4 M33 24 l-6.5 1.6 1.6 2.4 q4 0 4.9 -4" fill="#c58cff" />
            <path d="M12 27 l-10 4 M36 27 l10 4" stroke="#c58cff" strokeWidth="2" strokeLinecap="round" />
          </g>
          <path d="M20 34 q4 -2.6 8 0" {...LINE} strokeWidth={1.8} />
        </>
      );
    case "starship-launch":
      return (
        <>
          <g fill={GOLD_LIGHT} className="ec-twinkle">
            <circle cx="7" cy="9" r="1.4" />
            <circle cx="41" cy="13" r="1.6" />
            <circle cx="37" cy="4" r="1.1" />
            <circle cx="10" cy="25" r="1.1" />
          </g>
          <g className="ec-launch">
            <path className="ec-flame" d="M17 33 q7 4 14 0 q0 8 -7 14 q-7 -6 -7 -14" fill="#e8823a" />
            <path className="ec-flame ec-late" d="M20 33 q4 2 8 0 q0 5 -4 9 q-4 -4 -4 -9" fill="#ffd24a" />
            <path d="M15 22 l-9 11 9 -1 z M33 22 l9 11 -9 -1 z" fill="#5f93c2" {...EDGE} />
            <path d="M24 1 q10 9 10 22 q0 6 -3 11 h-14 q-3 -5 -3 -11 q0 -13 10 -22" fill="#e8eaf2" {...EDGE} strokeWidth={2.2} />
            <path d="M24 1 q6 5 8 12 h-16 q2 -7 8 -12" fill="#d4574a" {...EDGE} />
            <circle cx="24" cy="20" r="4.6" fill="#7cc4f0" {...EDGE} />
            <path d="M22 18.6 q1.4 -1.6 3 -1" stroke="#ffffff" strokeWidth="1.4" fill="none" strokeLinecap="round" />
            <path d="M18 29 h12" stroke="#9aa1b8" strokeWidth="2" strokeLinecap="round" />
          </g>
          <g className="ec-smoke" fill="#c2d0e0">
            <circle cx="11" cy="44" r="5" />
            <circle cx="37" cy="44" r="5" />
            <circle cx="24" cy="46" r="4" />
          </g>
        </>
      );
    case "doomsayer-doom":
      return (
        <>
          <circle className="ec-omen" cx="24" cy="22" r="21" fill="#7a1f1a" />
          <path d="M6 47 q-1 -25 7 -35 q5 -8 11 -8 t11 8 q8 10 7 35 z" fill="#3f2f4a" {...EDGE} strokeWidth={2.2} />
          <path d="M14 24 q0 -12 10 -12 t10 12 q0 12 -10 13 q-10 -1 -10 -13" fill={NIGHT} />
          <g className="ec-glare">
            <path d="M17 21 l5.5 2.4 -1.4 2.2 q-3.6 0 -4.1 -4.6 M31 21 l-5.5 2.4 1.4 2.2 q3.6 0 4.1 -4.6" fill="#ff5a36" />
          </g>
          <path d="M20 31 q4 -3 8 0" fill="none" stroke="#ff5a36" strokeWidth="1.8" strokeLinecap="round" />
          <g className="ec-toll">
            <path d="M37 24 v3" {...LINE} />
            <path d="M31 40 q2 -2 2 -6 q0 -7 4.5 -7 t4.5 7 q0 4 2 6 z" fill={GOLD} {...EDGE} />
            <circle cx="37.5" cy="42" r="2.2" fill="#c9953f" {...EDGE} strokeWidth={1.3} />
          </g>
          <path d="M22 45 q6 -4 12 -16" fill="none" stroke="#3f2f4a" strokeWidth="6" strokeLinecap="round" />
          <circle cx="35" cy="27.5" r="3" fill="#c3afd6" {...EDGE} strokeWidth={1.3} />
        </>
      );
    case "void-stare":
      return (
        <>
          <g className="ec-swirl">
            <circle cx="24" cy="24" r="22" fill="#1d1430" />
            <path d="M24 2 q17 4 16 18 M46 24 q-4 17 -18 16 M24 46 q-17 -4 -16 -18 M2 24 q4 -17 18 -16" fill="none" stroke="#8d6bb5" strokeWidth="3" strokeLinecap="round" />
            <path d="M24 8 q11 2 11 11 M40 24 q-2 11 -11 11 M24 40 q-11 -2 -11 -11 M8 24 q2 -11 11 -11" fill="none" stroke="#5a3d82" strokeWidth="2.4" strokeLinecap="round" />
          </g>
          <path d="M6 24 q18 -17 36 0 q-18 17 -36 0" fill="#f3ecff" stroke="#c58cff" strokeWidth="2" strokeLinejoin="round" />
          <g className="ec-stare">
            <circle cx="24" cy="24" r="8" fill="#8d6bb5" stroke="#1d1430" strokeWidth="1.6" />
            <ellipse cx="24" cy="24" rx="2.6" ry="7" fill="#0b0714" />
            <circle cx="27" cy="21" r="1.6" fill="#ffffff" />
          </g>
        </>
      );
    case "yilegpt-think":
      return (
        <>
          <circle className="ec-omen" cx="24" cy="22" r="20" fill="#7cc4f0" />
          <path d="M7 47 q0 -14 8 -17 h18 q8 3 8 17 z" fill="#2f5d8c" {...EDGE} />
          <path d="M11 27 q-1 -20 13 -23 q14 3 13 23 q-2 8 -13 10 q-11 -2 -13 -10" fill="#3d7bd4" {...EDGE} strokeWidth={2.2} />
          <path d="M15 24 q0 -12 9 -13 q9 1 9 13 q-1 8 -9 9 q-8 -1 -9 -9" fill="#0b1426" />
          <g fill="#7cf0ff">
            <circle className="ec-blink" cx="19" cy="22" r="2" />
            <circle className="ec-blink ec-late" cx="24" cy="22" r="2" />
            <circle className="ec-blink ec-later" cx="29" cy="22" r="2" />
          </g>
          <path className="ec-ink" d="M8 43 q7 -9 14 -3 t13 -4 q5 -4 9 -12" fill="none" stroke={NIGHT} strokeWidth="3" strokeLinecap="round" />
          <path d="M38 30 l7 -17" stroke="#c9824a" strokeWidth="3" strokeLinecap="round" />
          <path d="M36 35 l1 -6 4 1.6 z" fill={NIGHT} />
        </>
      );
  }
}

/** One collected emote's sticker. */
export function CollectedArt({ emote }: { emote: CollectedEmoteId }): ReactElement {
  return <Frame>{drawing(emote)}</Frame>;
}
