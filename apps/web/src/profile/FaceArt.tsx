// The drawings of the profile pictures and frames (#10039, R10039000), one per registry id: bold flat emblems
// after the cards they are named for, legible at 24 px, where a card's own art is not. A hero portrait worn as a
// picture draws its portrait (R641). A Legendary or Mythic drawing carries `moves`, each layer one loop of the
// shared budget (R5389000), and `profileFace.test.tsx` holds exactly those to it. Presentation only (rule 7).

import type { CSSProperties, ReactElement, ReactNode } from "react";

import { useLoopMotion } from "../cards/cosmetics.ts";
import { REST_LOOP_RANK } from "../cards/motionSlots.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { useEngineReady } from "../wasm/useEngineReady.ts";
import { FACE_BREATH_MS, FACE_TURN_MS } from "./config.ts";
import { DEFAULT_FRAME_ID, DEFAULT_PICTURE_ID } from "./face.ts";

type Move = { kind: "turn" | "breathe"; art: ReactNode };
type Drawing = { still: ReactNode; moves?: readonly Move[] };

/** Every drawing's outline. */
const INK = "#1c1420";
const line = { stroke: INK, strokeWidth: 3, strokeLinejoin: "round", strokeLinecap: "round" } as const;
const thin = { ...line, strokeWidth: 2 } as const;

/** `count` copies of `art`, evenly round the middle. */
function around(count: number, art: ReactNode, from = 0): ReactNode {
  return Array.from({ length: count }, (_unused, at) => (
    <g key={at} transform={`rotate(${String(from + (360 / count) * at)} 32 32)`}>
      {art}
    </g>
  ));
}

const ground = (color: string, light: string): ReactNode => (
  <>
    <rect width="64" height="64" fill={color} />
    <circle cx="24" cy="20" r="24" fill={light} opacity="0.45" />
  </>
);

/** A spiral arm from the middle out to the edge. */
const ARM = "M32 32C36 22 48 22 50 32C52 44 40 54 26 52C40 58 60 48 58 30C56 14 36 12 32 32Z";

export const PICTURES: Readonly<Record<string, Drawing>> = {
  "picture-standard": {
    still: (
      <>
        {ground("#33506b", "#5f86a8")}
        <rect x="17" y="10" width="30" height="44" rx="5" fill="#f3e6c8" {...line} />
        <path d="M37 19V37C37 44 27 45 26 38" fill="none" {...line} strokeWidth={6} />
      </>
    ),
  },
  "picture-glass-orb": {
    still: (
      <>
        {ground("#2f7f86", "#8fd6cf")}
        <path d="M18 54L23 44H41L46 54Z" fill="#7a5230" {...line} />
        <circle cx="32" cy="28" r="18" fill="#cdf4f2" {...line} />
        <path d="M21 27C22 20 27 16 33 16" fill="none" stroke="#ffffff" strokeWidth="4" strokeLinecap="round" />
      </>
    ),
  },
  "picture-temple": {
    still: (
      <>
        {ground("#c98a4b", "#f2c98a")}
        <path d="M8 54V44H16V34H23V24H41V34H48V44H56V54Z" fill="#a9a294" {...line} />
        <rect x="27" y="38" width="10" height="16" fill={INK} />
        <path d="M27 24V16H37V24" fill="#d8d0bd" {...line} />
      </>
    ),
  },
  "picture-lotus": {
    still: (
      <>
        {ground("#e9dfcb", "#ffffff")}
        <g fill="#3b3550" {...thin} stroke="#e9dfcb">
          <path d="M32 50C16 50 8 42 6 32C18 32 27 38 32 50Z" />
          <path d="M32 50C48 50 56 42 58 32C46 32 37 38 32 50Z" />
          <path d="M32 50C20 42 16 30 19 19C29 24 34 36 32 50Z" />
          <path d="M32 50C44 42 48 30 45 19C35 24 30 36 32 50Z" />
        </g>
        <path d="M32 50C24 38 25 22 32 12C39 22 40 38 32 50Z" fill="#c2456b" {...thin} stroke="#e9dfcb" />
      </>
    ),
  },
  "picture-ringed-planet": {
    still: (
      <>
        {ground("#1b2350", "#3a4a94")}
        <g fill="#ffffff">
          <circle cx="13" cy="19" r="2" />
          <circle cx="49" cy="12" r="2.4" />
          <circle cx="50" cy="51" r="1.8" />
        </g>
        <circle cx="32" cy="32" r="15" fill="#e8894a" {...line} />
        <path d="M20 26C28 28 38 26 44 22" fill="none" stroke="#f7c08a" strokeWidth="4" strokeLinecap="round" />
        <path d="M17 36C4 46 12 49 34 38C57 27 60 17 46 23" fill="none" stroke={INK} strokeWidth="8" strokeLinecap="round" />
        <path d="M17 36C4 46 12 49 34 38C57 27 60 17 46 23" fill="none" stroke="#a8e0ea" strokeWidth="4" strokeLinecap="round" />
      </>
    ),
  },
  "picture-shield": {
    still: (
      <>
        {ground("#5a7d3a", "#a5c46d")}
        <path d="M12 14H52V30C52 44 43 52 32 57C21 52 12 44 12 30Z" fill="#c94b3b" {...line} />
        <path d="M32 14H52V30C52 44 43 52 32 57Z" fill="#f1e2c0" />
        <path d="M12 14H52V30C52 44 43 52 32 57C21 52 12 44 12 30Z" fill="none" {...line} />
        <circle cx="32" cy="31" r="6" fill="#8c8f9a" {...line} />
      </>
    ),
  },
  "picture-pancake": {
    still: (
      <>
        {ground("#6fb6d9", "#c4e7f5")}
        <g fill="#d9944a" {...line}>
          <ellipse cx="32" cy="46" rx="23" ry="8" />
          <ellipse cx="32" cy="38" rx="23" ry="8" />
          <ellipse cx="32" cy="30" rx="23" ry="9" fill="#efb96d" />
        </g>
        <path d="M18 27C24 20 42 21 46 28C48 33 44 33 44 38C44 42 39 42 39 37C38 33 30 37 27 34C22 34 15 32 18 27Z" fill="#7a3617" />
        <rect x="26" y="17" width="13" height="10" rx="2" fill="#ffeb9c" {...line} />
      </>
    ),
  },
  "picture-paperclip": {
    still: (
      <>
        {ground("#f0c33c", "#fff0a8")}
        <g transform="rotate(32 32 32)" fill="none" strokeLinecap="round">
          <path d="M40 20V42A8 8 0 0 1 24 42V17A6 6 0 0 1 36 17V40" stroke={INK} strokeWidth="9" />
          <path d="M40 20V42A8 8 0 0 1 24 42V17A6 6 0 0 1 36 17V40" stroke="#dfe7f0" strokeWidth="4" />
        </g>
      </>
    ),
  },
  "picture-dice": {
    still: (
      <>
        {ground("#5b1f33", "#a13a57")}
        <g transform="rotate(-14 32 32)">
          <rect x="14" y="14" width="36" height="36" rx="8" fill="#f6efe2" {...line} />
          <g fill={INK}>
            <circle cx="23.5" cy="23.5" r="4" />
            <circle cx="40.5" cy="23.5" r="4" />
            <circle cx="32" cy="32" r="4" fill="#c3223e" />
            <circle cx="23.5" cy="40.5" r="4" />
            <circle cx="40.5" cy="40.5" r="4" />
          </g>
        </g>
      </>
    ),
  },
  "picture-drone": {
    still: (
      <>
        {ground("#7fa3ad", "#d2e6e6")}
        <path d="M14 18L50 46M50 18L14 46" {...line} strokeWidth={6} />
        <g fill="#eef4f4" {...line}>
          <circle cx="14" cy="18" r="8" />
          <circle cx="50" cy="18" r="8" />
          <circle cx="14" cy="46" r="8" />
          <circle cx="50" cy="46" r="8" />
        </g>
        <circle cx="32" cy="32" r="12" fill="#3c4650" {...line} />
        <circle cx="32" cy="32" r="5" fill="#ff5a3c" />
      </>
    ),
  },
  "picture-felinor": {
    still: (
      <>
        {ground("#b9548f", "#f0a3cf")}
        <path d="M12 12L24 20H40L52 12V36C52 48 42 54 32 54C22 54 12 48 12 36Z" fill="#f2a65a" {...line} />
        <path d="M28 20L32 30L36 20Z" fill="#a85a24" />
        <g fill={INK}>
          <ellipse cx="23" cy="34" rx="3.4" ry="5" />
          <ellipse cx="41" cy="34" rx="3.4" ry="5" />
        </g>
        <path d="M32 41L28 38H36ZM32 41C32 46 27 47 25 45M32 41C32 46 37 47 39 45" fill="#7a2340" {...thin} />
      </>
    ),
  },
  "picture-key": {
    still: (
      <>
        {ground("#3f3a6b", "#7f78c4")}
        <g transform="rotate(-45 32 32)" fill="#d9c9a0" {...line}>
          <path d="M28 30H58V42H51V37H46V42H40V37H28Z" />
          <circle cx="19" cy="33" r="12" />
          <circle cx="19" cy="33" r="4.5" fill="#3f3a6b" />
        </g>
      </>
    ),
  },
  "picture-tree": {
    still: (
      <>
        {ground("#a9dcef", "#ffffff")}
        <path d="M0 53C16 46 48 46 64 53V64H0Z" fill="#6c9a3f" />
        <path d="M28 54L29 34H35L36 54Z" fill="#7b4a28" {...line} />
        <path d="M32 8C42 8 45 14 44 18C53 19 54 32 45 34C41 41 23 41 19 34C10 32 11 19 20 18C19 14 22 8 32 8Z" fill="#2f8a4c" {...line} />
        <path d="M22 24C25 19 30 18 34 19" fill="none" stroke="#7fd08a" strokeWidth="4" strokeLinecap="round" />
      </>
    ),
  },
  "picture-totem": {
    still: (
      <>
        {ground("#e0b65c", "#fbe6a6")}
        <path d="M6 18L20 23V33L6 30ZM58 18L44 23V33L58 30Z" fill="#2f8c86" {...line} />
        <rect x="18" y="8" width="28" height="24" rx="4" fill="#b5482e" {...line} />
        <rect x="18" y="32" width="28" height="26" rx="4" fill="#7b4a28" {...line} />
        <g fill="#fff3d6">
          <circle cx="26" cy="18" r="4" />
          <circle cx="38" cy="18" r="4" />
          <rect x="24" y="25" width="16" height="3.5" />
          <path d="M23 39H30V44H23ZM34 39H41V44H34ZM24 49H40L37 54H27Z" />
        </g>
      </>
    ),
  },
  "picture-crown": {
    still: (
      <>
        {ground("#7d2740", "#c9607a")}
        <path d="M11 48L8 21L21 31L32 13L43 31L56 21L53 48Z" fill="#e6e9f2" {...line} />
        <path d="M11 48H53V41H11Z" fill="#8a97b4" {...line} />
        <g fill="#3aa3d8" {...thin}>
          <circle cx="32" cy="32" r="4.5" />
        </g>
      </>
    ),
  },
  "picture-crystal": {
    still: (
      <>
        {ground("#2a1c52", "#6c3fae")}
        <path d="M32 6L48 22L42 52L32 59L22 52L16 22Z" fill="#8ff0ff" {...line} />
        <path d="M32 6L48 22L36 26ZM42 52L36 26L32 59Z" fill="#35a5d6" />
        <path d="M32 6L16 22L28 26ZM28 26H36L32 59Z" fill="#d5fbff" />
        <path d="M32 6L48 22L42 52L32 59L22 52L16 22Z" fill="none" {...line} />
      </>
    ),
    moves: [
      {
        kind: "breathe",
        art: (
          <g fill="#ffffff">
            <path d="M49 6L51.5 13.5L59 16L51.5 18.5L49 26L46.5 18.5L39 16L46.5 13.5Z" />
            <path d="M14 37L16 43L22 45L16 47L14 53L12 47L6 45L12 43Z" />
          </g>
        ),
      },
    ],
  },
  "picture-eclipse": {
    still: (
      <>
        {ground("#2b1030", "#5c1f3f")}
        <circle cx="32" cy="32" r="21" fill="#ff9c3a" />
      </>
    ),
    moves: [
      { kind: "turn", art: around(10, <path d="M32 1L36.5 14H27.5Z" fill="#ffcf5c" />) },
      { kind: "breathe", art: <circle cx="32" cy="32" r="19" fill="#fff0b8" /> },
    ],
  },
  "picture-black-hole": {
    still: (
      <>
        {ground("#0e1230", "#28356f")}
        <circle cx="32" cy="32" r="13" fill="#05030a" />
      </>
    ),
    moves: [
      {
        kind: "turn",
        art: (
          <g fill="none" strokeLinecap="round">
            <path d="M32 9A23 23 0 0 1 55 32" stroke="#ff7a3c" strokeWidth="7" />
            <path d="M55 32A23 23 0 0 1 32 55" stroke="#ffc46b" strokeWidth="5" />
            <path d="M32 55A23 23 0 0 1 9 32" stroke="#ff4f6d" strokeWidth="6" />
            <circle cx="32" cy="32" r="15.5" stroke="#ffe9c2" strokeWidth="3" strokeDasharray="70 28" />
          </g>
        ),
      },
    ],
  },
  "picture-surge": {
    still: (
      <>
        {ground("#26323d", "#5d7484")}
        <path d="M32 6L54 19V45L32 58L10 45V19Z" fill="#93a5b1" {...line} />
        <path d="M37 11L19 35H30L26 54L46 28H34Z" fill="#1fb7a6" {...line} />
      </>
    ),
    moves: [{ kind: "breathe", art: <path d="M37 11L19 35H30L26 54L46 28H34Z" fill="#d6fff4" {...line} /> }],
  },
  "picture-palantir": {
    still: (
      <>
        {ground("#3a2a1c", "#7b5a34")}
        <path d="M14 57L21 46H43L50 57Z" fill="#6d6a72" {...line} />
        <circle cx="32" cy="28" r="21" fill="#170d1f" {...line} />
        <path d="M14 28C22 14 42 14 50 28C42 42 22 42 14 28Z" fill="#7d1f1f" />
        <path d="M32 18C35 23 35 33 32 38C29 33 29 23 32 18Z" fill="#170d1f" />
      </>
    ),
    moves: [
      {
        kind: "breathe",
        art: (
          <>
            <path d="M15 28C23 15 41 15 49 28C41 41 23 41 15 28Z" fill="#ff8a2b" />
            <path d="M32 16C36 22 36 34 32 40C28 34 28 22 32 16Z" fill="#170d1f" />
          </>
        ),
      },
    ],
  },
  "picture-icarus": {
    still: (
      <>
        {ground("#3f8fd0", "#a8dcf7")}
        <circle cx="32" cy="22" r="13" fill="#ffd84d" />
      </>
    ),
    moves: [
      { kind: "turn", art: <g transform="translate(0 -10)">{around(8, <path d="M32 11L35 18H29Z" fill="#fff2a6" />)}</g> },
    ],
  },
  "picture-galaxy": {
    still: (
      <>
        {ground("#170f3d", "#3c2a86")}
        <g fill="#ffffff">
          <circle cx="11" cy="22" r="1.6" />
          <circle cx="47" cy="9" r="1.8" />
          <circle cx="53" cy="50" r="1.6" />
          <circle cx="16" cy="51" r="1.8" />
        </g>
      </>
    ),
    moves: [
      {
        kind: "turn",
        art: (
          <>
            <path d={ARM} fill="#ff7ad1" />
            <path d={ARM} fill="#6fd3ff" transform="rotate(180 32 32)" />
            <circle cx="32" cy="32" r="9" fill="#ffe7f7" />
          </>
        ),
      },
      { kind: "breathe", art: <circle cx="32" cy="32" r="6" fill="#ffffff" /> },
    ],
  },
  "picture-void": {
    still: (
      <>
        {ground("#08060f", "#2d1450")}
        <circle cx="32" cy="32" r="8" fill="#000000" stroke="#d9b8ff" strokeWidth="2.5" />
      </>
    ),
    moves: [
      {
        kind: "turn",
        art: (
          <g fill="none" strokeLinecap="round">
            <circle cx="32" cy="32" r="14" stroke="#b06bff" strokeWidth="4" strokeDasharray="56 32" />
            <circle cx="32" cy="32" r="21" stroke="#6a2fd0" strokeWidth="5" strokeDasharray="84 48" strokeDashoffset="40" />
            <circle cx="32" cy="32" r="28" stroke="#3a8f8f" strokeWidth="4" strokeDasharray="60 28" strokeDashoffset="90" />
          </g>
        ),
      },
      { kind: "breathe", art: <circle cx="32" cy="32" r="3.5" fill="#ffffff" /> },
    ],
  },
  "picture-infiniscepter": {
    still: ground("#0d3b3a", "#1f7a6d"),
    moves: [
      { kind: "turn", art: around(6, <path d="M32 0L38 32H26Z" fill="#5fe0c0" opacity="0.4" />) },
      { kind: "breathe", art: <circle cx="32" cy="24" r="26" fill="#8ff0d8" opacity="0.45" /> },
    ],
  },
};

/** What stands over a picture's moving layers: the part that never moves and is never hidden by them. */
const PICTURE_TOPS: Readonly<Record<string, ReactNode>> = {
  "picture-eclipse": <circle cx="32" cy="32" r="16" fill="#120816" {...line} />,
  "picture-icarus": (
    <>
      <path d="M32 34C22 22 10 24 3 34C9 34 11 37 12 40C17 38 20 41 21 45C25 42 29 44 32 48C35 44 39 42 43 45C44 41 47 38 52 40C53 37 55 34 61 34C54 24 42 22 32 34Z" fill="#fff6e3" {...line} />
      <path d="M32 58L28 42C28 36 36 36 36 42Z" fill="#c2563a" {...line} />
      <circle cx="32" cy="33" r="5" fill="#e8b48a" {...line} />
    </>
  ),
  "picture-infiniscepter": (
    <>
      <path d="M29 30H35V60H29Z" fill="#8f5a2a" {...line} />
      <path d="M32 24C26 11 9 10 9 24C9 38 26 37 32 24C38 11 55 10 55 24C55 38 38 37 32 24Z" fill="none" stroke={INK} strokeWidth="10" />
      <path d="M32 24C26 11 9 10 9 24C9 38 26 37 32 24C38 11 55 10 55 24C55 38 38 37 32 24Z" fill="none" stroke="#ff8bd0" strokeWidth="5" />
    </>
  ),
};

/** The frame's ring, `width` across, its outer edge at the box's. */
const ring = (color: string, width = 6, dash?: string): ReactNode => (
  <circle cx="32" cy="32" r={32 - width / 2} fill="none" stroke={color} strokeWidth={width} strokeDasharray={dash} />
);
const edge = <circle cx="32" cy="32" r="25.6" fill="none" stroke={INK} strokeWidth="1.6" />;

/** The dashes of a ring in `count` equal parts, each `share` of its place, the ring's middle at `radius`. */
const parts = (radius: number, count: number, share: number): string => {
  const each = (2 * Math.PI * radius) / count;
  return `${(each * share).toFixed(2)} ${(each * (1 - share)).toFixed(2)}`;
};

const PRISM = ["#ff5a6e", "#ff9f43", "#ffe066", "#5fdc7f", "#4cc9f0", "#9b7bff"] as const;

export const FRAMES: Readonly<Record<string, Drawing>> = {
  "frame-plain": { still: ring("#8d97a3", 4) },
  "frame-carved-wood": {
    still: (
      <>
        {ring("#8a5429", 7)}
        {around(8, <path d="M32 1L37 4L32 7L27 4Z" fill="#d79a58" />)}
        {edge}
      </>
    ),
  },
  "frame-temple-stone": {
    still: (
      <>
        {ring("#4d4a48", 7)}
        <circle cx="32" cy="32" r="28.5" fill="none" stroke="#c4bcab" strokeWidth="6" strokeDasharray={parts(28.5, 10, 0.86)} />
      </>
    ),
  },
  "frame-ink": {
    still: (
      <>
        {ring("#ece2cc", 7)}
        <path d="M32 3C50 2 62 16 61 33C60 50 47 62 31 61C14 60 2 48 3 31C4 17 13 6 26 4" fill="none" stroke="#2a2550" strokeWidth="4.5" strokeLinecap="round" strokeDasharray="38 5 60 4 22 6" />
        <g fill="#2a2550">
          <circle cx="54" cy="8" r="3.4" />
          <circle cx="60" cy="14" r="1.8" />
          <circle cx="7" cy="54" r="2.6" />
        </g>
        <path d="M34 4C48 4 59 14 60 29" fill="none" stroke="#7a74b8" strokeWidth="1.6" strokeLinecap="round" />
        {edge}
      </>
    ),
  },
  "frame-rivets": {
    still: (
      <>
        {ring("#5f7482", 7)}
        {around(8, <circle cx="32" cy="3.8" r="2.7" fill="#e8f0f4" stroke={INK} strokeWidth="1" />)}
        {edge}
      </>
    ),
  },
  "frame-vine": {
    still: (
      <>
        {ring("#2f6b34", 4)}
        {around(9, <path d="M32 6C27 6 24 3 24 0C30 -1 34 2 32 6ZM33 5C36 9 40 9 43 7C40 3 36 2 33 5Z" fill="#7fd05a" stroke="#1d4522" strokeWidth="0.8" />)}
      </>
    ),
  },
  "frame-paws": {
    still: (
      <>
        {ring("#f2c9a0", 7)}
        {around(
          6,
          <g fill="#8a3f5c">
            <ellipse cx="32" cy="5.2" rx="2.9" ry="2.1" />
            <circle cx="28.6" cy="2.6" r="1.3" />
            <circle cx="32" cy="1.6" r="1.3" />
            <circle cx="35.4" cy="2.6" r="1.3" />
          </g>,
        )}
        {edge}
      </>
    ),
  },
  "frame-circuit": {
    still: (
      <>
        {ring("#0f3a35", 7)}
        {around(
          4,
          <g fill="none" stroke="#39e6b0" strokeWidth="1.7">
            <path d="M18 7.5A28 28 0 0 1 29 4.2M35 4.2A28 28 0 0 1 46 7.5" />
            <circle cx="32" cy="4" r="2.4" fill="#0f3a35" />
          </g>,
        )}
      </>
    ),
  },
  "frame-orbit": {
    still: (
      <>
        {ring("#232a5c", 7)}
        <circle cx="32" cy="32" r="28.5" fill="none" stroke="#8fa0ff" strokeWidth="1.4" strokeDasharray="3 3" />
      </>
    ),
    moves: [
      {
        kind: "turn",
        art: (
          <>
            <circle cx="32" cy="4.4" r="4.4" fill="#ffcf6b" stroke={INK} strokeWidth="1.2" />
            <circle cx="8" cy="46" r="3.2" fill="#7fe3ff" stroke={INK} strokeWidth="1.2" />
            <circle cx="55" cy="48" r="2.6" fill="#ff8fb0" stroke={INK} strokeWidth="1.2" />
          </>
        ),
      },
    ],
  },
  "frame-embers": {
    still: (
      <>
        {ring("#5a1512", 7)}
        {around(12, <path d="M32 7C28 6 28 3 31 0C31 2 36 3 32 7Z" fill="#e2461f" />)}
        {edge}
      </>
    ),
    moves: [{ kind: "breathe", art: around(12, <path d="M32 7C28 6 28 3 31 0C31 2 36 3 32 7Z" fill="#ffc24a" />, 15) }],
  },
  "frame-tide": {
    still: ring("#155a8a", 7),
    moves: [
      { kind: "turn", art: around(8, <path d="M20 5C25 7 27 0 32 1C36 1 37 5 34 6C40 7 42 5 44 5C38 9 26 10 20 5Z" fill="#a9ecff" />) },
    ],
  },
  "frame-prism": {
    still: ring("#ffffff", 7),
    moves: [
      {
        kind: "turn",
        art: (
          <g fill="none" strokeWidth="6">
            {PRISM.map((color, at) => (
              <circle
                key={color}
                cx="32"
                cy="32"
                r="28.8"
                stroke={color}
                strokeDasharray={`${((2 * Math.PI * 28.8) / PRISM.length).toFixed(2)} 400`}
                transform={`rotate(${String((360 / PRISM.length) * at)} 32 32)`}
              />
            ))}
          </g>
        ),
      },
      { kind: "breathe", art: around(6, <path d="M32 0L33.4 3L36.4 4.4L33.4 5.8L32 8.8L30.6 5.8L27.6 4.4L30.6 3Z" fill="#ffffff" />, 30) },
    ],
  },
};

function Layer({ children, move }: { children: ReactNode; move?: Move["kind"] | undefined }): ReactElement {
  return (
    <svg className="face-art__layer" viewBox="0 0 64 64" data-move={move} focusable="false">
      {children}
    </svg>
  );
}

function Layers({ drawing, top }: { drawing: Drawing; top?: ReactNode }): ReactElement {
  return (
    <>
      <Layer>{drawing.still}</Layer>
      {(drawing.moves ?? []).map((move) => (
        <Layer key={move.kind} move={move.kind}>
          {move.art}
        </Layer>
      ))}
      {top === undefined ? null : <Layer>{top}</Layer>}
    </>
  );
}

/** The loops a picture in a frame runs at once. */
export function faceLoops(picture: string, frame: string): number {
  return (PICTURES[picture]?.moves?.length ?? 0) + (FRAMES[frame]?.moves?.length ?? 0);
}

export default function FaceArt({ picture, frame, still }: { picture: string; frame: string; still: boolean }): ReactElement {
  const moving = useLoopMotion(!still, REST_LOOP_RANK, faceLoops(picture, frame), `${picture} ${frame}`);
  const portrait = portraitOfCosmetic(picture);
  const plain = PICTURES[picture] ?? PICTURES[DEFAULT_PICTURE_ID];
  const worn = FRAMES[frame] ?? FRAMES[DEFAULT_FRAME_ID];
  return (
    <span
      className="face-art"
      data-loop-motion={moving ? "on" : "held"}
      style={{ "--face-turn": `${String(FACE_TURN_MS)}ms`, "--face-breath": `${String(FACE_BREATH_MS)}ms` } as CSSProperties}
    >
      <span className="face-art__picture">
        {portrait !== null ? <PortraitPicture portrait={portrait} /> : plain === undefined ? null : <Layers drawing={plain} top={PICTURE_TOPS[picture]} />}
      </span>
      {worn === undefined ? null : (
        <span className="face-art__frame">
          <Layers drawing={worn} />
        </span>
      )}
    </span>
  );
}

/** A portrait is drawn from the module's catalog, so its place stays the box's own ground until that is in. */
function PortraitPicture({ portrait }: { portrait: Parameters<typeof PortraitArt>[0]["portrait"] }): ReactElement | null {
  // Its idle is the board's, and no portrait is a Legendary or Mythic picture, so it holds still here.
  return useEngineReady() ? (
    <span data-loop-motion="held">
      <PortraitArt portrait={portrait} />
    </span>
  ) : null;
}
