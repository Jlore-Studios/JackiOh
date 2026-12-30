// The pictures of the Battlegrounds augments and hero powers (#9963), and the frames they stand in. Each is a few filled
// shapes in the palette's colors with one ink outline, as the heroes' portraits are drawn, on a grid of 32.

import type { ReactElement } from "react";

import type { BgAugmentTier } from "@jackioh/run";

/** A palette.css color, by its name after `--pal-`. */
type Pal =
  | "amethyst-300" | "amethyst-700" | "blue-600" | "blue-800" | "brass-200" | "brass-300" | "brass-500"
  | "brass-600" | "copper-400" | "ember-500" | "gold-300" | "ink-200" | "ink-300" | "ink-400" | "ink-900" | "jade-200"
  | "jade-400" | "jade-500" | "jade-700" | "jade-900" | "lacquer-300" | "lacquer-400" | "lacquer-900" | "parchment"
  | "red-600" | "slate-100" | "slate-400" | "slate-700" | "slate-800" | "verdigris-400" | "white"
  | "wood-600" | "wood-700" | "wood-950";

/** One shape: outlined in ink, `flat` without the outline (a light or a shade on the shape under it), or a line of that
 * width, in an ink casing unless it is ink itself. */
type Shape = readonly [color: Pal, path: string, as?: "flat" | number];

const INK: Pal = "wood-950";
/** The outline on the 32-grid: one pixel of an icon of 24. */
const OUTLINE = 2;

const color = (name: Pal): string => `var(--pal-${name})`;
const oval = (x: number, y: number, rx: number, ry: number): string =>
  `M${String(x - rx)} ${String(y)}a${String(rx)} ${String(ry)} 0 1 0 ${String(2 * rx)} 0a${String(rx)} ${String(ry)} 0 1 0 ${String(-2 * rx)} 0z`;
const disc = (x: number, y: number, r: number): string => oval(x, y, r, r);
const box = (x: number, y: number, w: number, h: number): string => `M${String(x)} ${String(y)}h${String(w)}v${String(h)}h${String(-w)}z`;
/** A star of `points` points around (x, y), between the two radii, one point up. */
const spikes = (x: number, y: number, points: number, outer: number, inner: number): string =>
  `M${Array.from({ length: points * 2 }, (_, i) => {
    const [angle, r] = [(Math.PI * i) / points, i % 2 === 0 ? outer : inner];
    return `${(x + r * Math.sin(angle)).toFixed(1)} ${(y - r * Math.cos(angle)).toFixed(1)}`;
  }).join("L")}z`;

const coin = (y: number): Shape[] => [
  ["brass-500", `M4 ${String(y)}v5a12 5 0 0 0 24 0v-5z`],
  ["gold-300", oval(16, y, 12, 5)],
];

const ART: Readonly<Record<string, readonly Shape[]>> = {
  // Silver.
  coins: [...coin(22), ...coin(15), ...coin(8), ["brass-200", oval(16, 8, 6, 2), "flat"]],
  "trap-shield": [
    ["copper-400", "M3 2H14V13Q28 13 30 27H3z"],
    ["slate-100", "M17 13.4Q31 14 31 27H16Q13.5 20 17 13.4z"],
    ["ink-300", "M29.5 26Q28 21 22 21H15.7Q15.5 24 16.5 26z", "flat"],
    ["parchment", box(1.5, 1.5, 14, 5.5)],
    ["wood-600", box(1.5, 26, 30, 4.5)],
  ],
  refresh: [
    ["ink-900", box(4, 10, 24, 20)],
    ["jade-400", "M21.5 20.5A5.5 5.5 0 1 1 18.5 16", 3],
    ["jade-400", "M17 11.5L24 15L18 20z"],
    ["parchment", "M5 2H27L31 10A3.8 3.8 0 0 1 23.5 10A3.8 3.8 0 0 1 16 10A3.8 3.8 0 0 1 8.5 10A3.8 3.8 0 0 1 1 10z"],
    ["red-600", "M10.5 3H16V10A3.8 3.8 0 0 1 9.5 11zM21.5 3H26.3L30 10A3 3 0 0 1 24 10.5z", "flat"],
  ],
  shelf: [
    ["red-600", box(4, 3, 9, 10)],
    ["jade-400", "M18 13V8L20.5 6V2H25V6L27.5 8V13z"],
    ["copper-400", box(1, 13, 30, 4)],
    ["gold-300", disc(10, 23, 4.5)],
    ["ink-400", box(18, 19, 10, 9)],
    ["copper-400", box(1, 27, 30, 4)],
  ],
  dumbbell: [
    ["slate-100", "M3 16H29", 3.5],
    ["lacquer-400", box(2.5, 9.5, 5, 13)],
    ["lacquer-400", box(24.5, 9.5, 5, 13)],
    ["red-600", box(7, 4, 5.5, 24)],
    ["red-600", box(19.5, 4, 5.5, 24)],
  ],
  scale: [
    ["wood-600", "M16 7Q16 3 19 1", 2],
    ["jade-400", "M18 5Q21 0 27 2Q24 7 18 5z"],
    ["parchment", "M9 10Q14 16 9 23H23Q18 16 23 10z"],
    ["red-600", "M5 8Q7 3 16 6.5Q25 3 27 8Q27 12 22 13Q16 10 10 13Q5 12 5 8z"],
    ["red-600", "M6 24Q6 20 10 20Q16 23 22 20Q26 20 26 24Q24 31 20 31Q16 29 12 31Q8 31 6 24z"],
    [INK, "M15 15v3M18 15v3", 1.8],
  ],
  parcel: [
    ["brass-500", "M3 9V24L16 31V15.5z"],
    ["brass-600", "M29 9V24L16 31V15.5z"],
    ["brass-300", "M3 9L16 2L29 9L16 15.5z"],
    ["parchment", "M7.5 6.6L11.8 4.3L25 11V18L20.5 20.2V13.3z"],
  ],
  tear: [
    ["gold-300", disc(16, 15, 13.5)],
    [INK, "M7 10L13 12.5M25 10L19 12.5M11 25Q16 18 21 25", 2.4],
    ["ink-300", "M8 14Q2 22 3 26A5 5 0 0 0 13 26Q14 22 8 14z"],
    ["ink-300", "M24 14Q18 22 19 26A5 5 0 0 0 29 26Q30 22 24 14z"],
  ],
  swords: [
    ["slate-100", "M27 5L10 22", 4.5],
    ["copper-400", "M8 24L4 28", 3],
    ["gold-300", "M5.5 17.5L14.5 26.5", 3],
    ["slate-100", "M5 5L22 22", 4.5],
    ["copper-400", "M24 24L28 28", 3],
    ["gold-300", "M26.5 17.5L17.5 26.5", 3],
  ],
  wall: [
    ["lacquer-400", box(2, 3, 16, 9)],
    ["red-600", box(18, 3, 12, 9)],
    ["red-600", box(2, 12, 9, 9)],
    ["lacquer-400", box(11, 12, 19, 9)],
    ["lacquer-400", box(2, 21, 16, 9)],
    ["copper-400", box(18, 21, 12, 9)],
  ],
  candle: [
    ["slate-400", "M2 30V19A8 8 0 0 1 18 19V30z"],
    ["slate-700", "M10 16v8M7 19h6", 2],
    ["parchment", "M11 2H28Q31 2 31 5V13Q31 16 28 16H19L13 21V16H11Q8 16 8 13V5Q8 2 11 2z"],
    [INK, "M14 9h.01M19.5 9h.01M25 9h.01", 3],
  ],
  // Gold.
  jar: [
    ["ink-300", "M8 8Q3 11 3 15V25Q3 30 8 30H24Q29 30 29 25V15Q29 11 24 8z"],
    ["gold-300", disc(16, 17.5, 4.5)],
    ["gold-300", disc(10.5, 24.5, 4.5)],
    ["gold-300", disc(21.5, 24.5, 4.5)],
    ["white", "M7 14v5", 1.5],
    ["copper-400", box(7, 2, 18, 6)],
  ],
  mask: [
    ["parchment", "M22 15h3Q29 15 29 18.5V22Q29 25.5 25 25.5H22", 3],
    ["gold-300", box(5, 10, 17, 21)],
    ["brass-600", "M10.5 17v9M16.5 17v9", 2.5],
    ["white", "M4 14Q-1 9 4 5Q6 0 12 3Q17 -1 20 4Q27 4 25 11Q23 15 19 12Q17 18 13 13Q9 18 4 14z"],
  ],
  tag: [
    ["jade-700", "M6.5 4L15.6 8.1L23.2 27.9L10 32L2.4 13.2z"],
    ["jade-700", "M4 6.5L13.2 2.4L32 10L27.9 23.2L8.1 15.6z"],
    ["jade-400", "M4 4H15L30.5 19.5L19.5 30.5L4 15z"],
    [INK, disc(9.5, 9.5, 2.4), "flat"],
    ["parchment", "M15 19L21 13M18.5 22.5L24.5 16.5", 1.8],
  ],
  dice: [
    ["red-600", disc(16, 16, 14.5)],
    ["parchment", "M25.5 16L28.5 16M20.8 24.2L22.3 26.9M11.3 24.2L9.7 26.9M6.5 16L3.5 16M11.2 7.8L9.7 5.1M20.8 7.8L22.3 5.1", 4],
    ["parchment", disc(16, 16, 9)],
    ["red-600", "M16 21.5Q8 15 11.5 11.5Q14.5 9.5 16 13Q17.5 9.5 20.5 11.5Q24 15 16 21.5z", "flat"],
  ],
  skull: [
    ["parchment", "M16 2C7 2 3 8 3 14C3 19 5 21 8 23V30H24V23C27 21 29 19 29 14C29 8 25 2 16 2z"],
    [INK, `${disc(10.5, 15, 3.4)}${disc(21.5, 15, 3.4)}M16 18L18 22H14z`, "flat"],
    [INK, "M13 26v3M19 26v3", 2],
  ],
  recycle: [
    ["jade-400", "M17.8 4.1A13 13 0 0 1 27.9 11.7L30.6 10.5L25.8 19.8L19.8 15.3L22.6 14.1A7.2 7.2 0 0 0 17 9.9z"],
    ["jade-400", "M26.2 25A13 13 0 0 1 14.6 29.9L14.3 32.5L8.7 24.1L15.6 21.2L15.2 24.2A7.2 7.2 0 0 0 21.7 21.4z"],
    ["jade-400", "M3.9 21.9A13 13 0 0 1 5.5 9.4L3.1 7.6L13.5 7.1L12.6 14.5L10.2 12.8A7.2 7.2 0 0 0 9.3 19.7z"],
  ],
  flame: [
    ["ember-500", "M17 0C19 7 28 11 28 20A12 11.5 0 0 1 4 20C4 15 7 12 8 8Q12 10 12 14Q17 9 17 0z"],
    ["gold-300", "M17 14Q24 19 22 25A6.5 5.5 0 0 1 9.5 25Q9 21 12 18Q14 19 14.5 21Q17 18 17 14z", "flat"],
  ],
  "arrow-double": [
    ["gold-300", box(6.5, 0.5, 19, 31)],
    ["red-600", disc(16, 7, 3.6)],
    ["brass-600", disc(16, 16, 3.6)],
    ["jade-400", disc(16, 25, 4.6)],
    ["jade-200", disc(14.8, 23.8, 1.5), "flat"],
  ],
  bubble: [
    ["ink-300", disc(16, 16, 15)],
    ["white", "M4.5 15Q5.5 8 11 5", 2],
    ["gold-300", "M16 6L25 9V16Q24.5 23 16 26.5Q7.5 23 7 16V9z"],
    ["brass-600", "M16 7.5L23.8 10V16Q23.5 22 16 25z", "flat"],
  ],
  snare: [
    ["slate-700", box(0.5, 12.5, 31, 8)],
    ["slate-400", oval(16, 16.5, 13.5, 14)],
    [INK, oval(16, 16.5, 10, 10.5), "flat"],
    ["white", "M7 13L10.5 16L13 6.5zM13 6L16 15L19 6zM19 6.5L21.5 16L25 13zM7 20L10.5 17.5L13 26.5zM13 27L16 18.5L19 27zM19 26.5L21.5 17.5L25 20z", "flat"],
    ["gold-300", disc(4, 16.5, 2.5)],
    ["gold-300", disc(28, 16.5, 2.5)],
  ],
  lane: [
    ["copper-400", "M16 2V30", 3.5],
    ["slate-100", "M14 8L6 1Q-2 12 6 23L14 17z"],
    ["slate-100", "M18 8L26 1Q34 12 26 23L18 17z"],
    ["gold-300", box(12, 6.5, 8, 12)],
  ],
  apple: [
    ["wood-600", "M16 8Q16 3 19 1", 2],
    ["jade-400", "M18 5Q21 0 28 2Q25 8 18 5z"],
    ["red-600", "M16 8Q22 4 27 8Q33 14 28 24Q24 32 16 30Q8 32 4 24Q-1 14 5 8Q10 4 16 8z"],
    ["gold-300", spikes(16, 19.5, 5, 8, 3.6)],
  ],
  "punch-card": [
    ["parchment", "M1.5 5H25L30.5 10.5V27H1.5z"],
    ["red-600", box(1.5, 5, 6, 22), "flat"],
    [INK, `${disc(12, 12, 2)}${disc(18, 12, 2)}${disc(12, 20.5, 2)}`, "flat"],
    ["gold-300", disc(22, 20.5, 5.5)],
    [INK, "M19.5 20.5L21.5 22.5L24.8 18.5", 1.8],
  ],
  // Prismatic.
  "coin-hand": [
    ["parchment", "M5 13L15 25M27 13L17 25", 1.5],
    ["gold-300", "M1 14Q2 1 16 1Q30 1 31 14Q27 11 23.5 14Q16 10 8.5 14Q5 11 1 14z"],
    ["parchment", "M16 1Q9 4 8.5 14Q16 10 23.5 14Q23 4 16 1z"],
    ["gold-300", disc(16, 25.5, 5.5)],
  ],
  hook: [
    ["slate-100", "M16 10V13C16 16 24 15 24 21.5A7.5 7.5 0 0 1 9 21.5", 4],
    ["red-600", "M8 2H24L22 11H10z"],
    ["gold-300", box(7, 1, 18, 4)],
  ],
  sparkle: [
    ["blue-800", "M7 13V22Q16 28 25 22V13z"],
    ["blue-600", "M16 3L31 10.5L16 18L1 10.5z"],
    ["gold-300", "M16 10.5L27 13V20", 2],
    ["gold-300", "M27 19L30 26H24z"],
  ],
  door: [
    ["wood-600", box(5, 0.5, 22, 29)],
    ["gold-300", box(8.5, 4, 15, 25.5)],
    ["copper-400", "M8 3.5L18 7.5V31H8z"],
    [INK, "M14.5 18v2", 2.8],
  ],
  nest: [
    ["parchment", "M9 5H23M12 11H20M12 21H20M9 27H23", 2],
    ["verdigris-400", "M24 1C24 11 8 11 8 16S24 21 24 31", 4],
    ["ember-500", "M8 1C8 11 24 11 24 16S8 21 8 31", 4],
  ],
  horns: [
    ["parchment", "M6 13Q-1 7 3 0Q6 6 13 7z"],
    ["parchment", "M26 13Q33 7 29 0Q26 6 19 7z"],
    ["red-600", "M5 13Q7 5 16 5Q25 5 27 13V18Q25 26 16 31Q7 26 5 18z"],
    ["gold-300", "M8 13L14.5 16.5Q11 19.5 8 13zM24 13L17.5 16.5Q21 19.5 24 13z"],
    [INK, "M10 22Q16 26 22 22", 2],
  ],
  "closed-sign": [
    ["slate-400", box(5, 3, 4, 28)],
    ["slate-400", box(23, 3, 4, 28)],
    ["parchment", box(1, 7, 30, 8)],
    ["ember-500", "M4 14L8 8H14L10 14zM16 14L20 8H26L22 14z", "flat"],
    ["parchment", box(1, 18, 30, 8)],
    ["ember-500", "M4 25L8 19H14L10 25zM16 25L20 19H26L22 25z", "flat"],
    ["gold-300", disc(7, 4, 3)],
    ["gold-300", disc(25, 4, 3)],
  ],
  star: [
    ["gold-300", spikes(16, 17, 5, 16, 7.5)],
    ["brass-200", "M16 5L12.5 13L4 14L16 17z", "flat"],
  ],
  phoenix: [
    ["gold-300", "M16 17L8 30L13 29L16 32L19 29L24 30z"],
    ["ember-500", "M15 24Q2 24 0.5 4Q5 8 7 6Q8 11 13 13z"],
    ["ember-500", "M17 24Q30 24 31.5 4Q27 8 25 6Q24 11 19 13z"],
    ["gold-300", "M16 26Q8 19 12.5 11Q10 6 13 1Q15 4 18 3Q22 6 19.5 11Q24 19 16 26z"],
    [INK, "M16 7.5v0.01", 2.5],
  ],
  globe: [
    ["ink-400", disc(16, 16, 14.5)],
    ["jade-400", "M8 5Q15 2 17 5Q16 9 12 11Q12 15 7 15Q3 14 4 10zM12 17Q19 17 19 20Q16 28 13 28Q12 23 9 20zM22 8Q28 9 29 14Q29 21 25 23Q24 17 20 14z", "flat"],
    ["white", "M5 18Q5 12 9 8", 1.5],
  ],
  bunk: [
    ["copper-400", box(3, 0.5, 4.5, 29)],
    ["copper-400", box(24.5, 0.5, 4.5, 29)],
    ["lacquer-400", box(4, 5, 24, 7.5)],
    ["white", box(5, 6, 7, 5.5), "flat"],
    ["ink-400", box(4, 18, 24, 7.5)],
    ["white", box(5, 19, 7, 5.5), "flat"],
  ],
  bell: [
    ["brass-600", "M19.5 1.5H26.5L31.5 10L28.5 26H18.5L15.5 10z"],
    ["gold-300", "M24.5 6V18M21 10.5H28", 2.2],
    ["copper-400", "M8 5H16L21.5 14L18 31.5H6L2.5 14z"],
    ["gold-300", "M12 10V25M7.5 15H16.5", 3],
  ],
  // Hero powers.
  flip: [
    ["parchment", "M18 2.2A14 14 0 0 1 29 11.5M14 30.8A14 14 0 0 1 3 21.5", 2.2],
    ["parchment", "M32 9L30 17L23.5 12zM0 24L2 16L8.5 21z"],
    ["brass-600", disc(16, 17.7, 9)],
    ["gold-300", disc(16, 15.3, 9)],
    ["brass-600", "M16 9.8L21.5 15.3L16 20.8L10.5 15.3z", "flat"],
  ],
  bulwark: [
    ["ink-300", "M16 1L29 5V15Q28 26 16 31Q4 26 3 15V5z"],
    ["blue-600", "M16 2L28 5.7V15Q27 25 16 30z", "flat"],
    ["gold-300", "M16 4V27M6 13H26", 4],
  ],
  copy: [
    ["copper-400", "M14 1.5L19 5H25L30 2.5V12.5A8 8.5 0 0 1 14 12.5z"],
    ["parchment", oval(23.5, 15.5, 3.5, 2.5), "flat"],
    ["copper-400", "M1 11L6.5 15H13L18.5 11V22.5A8.7 8.7 0 0 1 1 22.5z"],
    ["parchment", oval(9.7, 27, 3.5, 2.5), "flat"],
    [INK, "M6.3 20.5v1.5M13 20.5v1.5M20.5 9.5v1.5M26.5 9.5v1.5", 2.6],
  ],
  calendar: [
    ["parchment", box(3, 5, 26, 26)],
    ["red-600", box(3, 5, 26, 8)],
    ["slate-100", "M10 2V8M22 2V8", 2.5],
    ["brass-600", `${box(7, 16, 4, 4)}${box(14, 16, 4, 4)}${box(7, 23, 4, 4)}${box(14, 23, 4, 4)}${box(21, 16, 4, 4)}`, "flat"],
    ["jade-400", box(20, 22, 7, 6)],
  ],
  "stairs-up": [
    ["slate-100", "M2 31V25H9V19H16V13H23V7H30V31z"],
    ["gold-300", "M4 16L11 9", 3.5],
    ["gold-300", "M7 4H16V13z"],
  ],
  paw: [
    ["copper-400", "M16 15Q23 15 25 23Q26 30 20 29Q16 27 12 29Q6 30 7 23Q9 15 16 15z"],
    ["copper-400", oval(5, 14, 3.5, 4.5)],
    ["copper-400", oval(27, 14, 3.5, 4.5)],
    ["copper-400", oval(11.5, 7, 3.7, 5)],
    ["copper-400", oval(20.5, 7, 3.7, 5)],
  ],
  mousetrap: [
    ["slate-100", "M27.5 6V28", 2.5],
    ["gold-300", "M7 28V22L23.5 13V28z"],
    ["brass-600", `${disc(18.8, 20.5, 2.2)}${disc(12.5, 24.5, 1.6)}`, "flat"],
    ["lacquer-400", "M0.5 17.5L27.5 0.5L31 5L4 22z"],
    ["copper-400", box(0.5, 27.5, 31, 4)],
  ],
  lamp: [
    ["ink-200", "M30 13Q22 12 23 7Q15 8 16.5 3Q18 0 23 1Q30 -1 31 5Q32.5 9 30 13z"],
    ["gold-300", "M7 20Q1 16 2 22Q3 26 9 25", 2.5],
    ["gold-300", "M5 19Q14 14 21 18Q25 15 31.5 14Q29 25 18 26.5L20.5 31H8.5L11 26.5Q5 25 5 19z"],
    ["brass-600", "M9 22.5Q15 24.5 21 21.5", 2],
    ["gold-300", "M9 17Q13 9 17 17z"],
  ],
  letters: [
    ["lacquer-300", "M27 28Q33 27 30 21", 2],
    ["slate-400", disc(7, 8, 6)],
    ["slate-400", disc(25, 8, 6)],
    ["parchment", box(4, 9, 24, 21)],
    [INK, "M10 25V15L16 21L22 15V25", 3.5],
  ],
  eraser: [
    ["brass-500", "M7 15L16 31L25 15z"],
    [INK, "M12 17L18 26M20 17L14 26", 1.5],
    ["parchment", "M6 17Q3 14 5 11Q6 2 16 2Q26 2 27 11Q29 14 26 17Q23 18 21 16Q19 20 16 17Q13 20 11 16Q9 18 6 17z"],
    ["white", "M10 9Q11 6 14 5.5", 2.5],
  ],
  bolt: [
    ["gold-300", "M20 0L4 18H13L10 32L28 12H18z"],
    ["brass-200", "M18 4L8 16H14z", "flat"],
  ],
  burst: [
    ["ember-500", spikes(16, 16, 9, 15.5, 8.5)],
    ["gold-300", spikes(16, 16, 9, 10, 5.5), "flat"],
    ["white", disc(16, 16, 3), "flat"],
  ],
  swap: [
    ["jade-400", "M2 5.5H18V1L30 8.5L18 16V11.5H2z"],
    ["copper-400", "M30 20.5H14V16L2 23.5L14 31V26.5H30z"],
  ],
  potion: [
    ["ink-200", "M12 4V11A10.5 10.5 0 1 0 20 11V4z"],
    ["jade-400", "M7 19Q12 16 16 19Q20 22 25 19A9.3 9.3 0 1 1 7 19z", "flat"],
    ["white", "M12 24h.01M18 26h.01", 2.5],
    ["copper-400", box(11, 1, 10, 5)],
  ],
  ship: [
    ["gold-300", "M11 23L16 32L21 23z"],
    ["red-600", "M10 13L3 21V27L11 23zM22 13L29 21V27L21 23z"],
    ["slate-100", "M16 0Q25 9 21 24H11Q7 9 16 0z"],
    ["verdigris-400", disc(16, 12, 3.5)],
  ],
  egg: [
    ["ember-500", "M16 0.5C23.5 0.5 29 11 29 18.5A13 13 0 0 1 3 18.5C3 11 8.5 0.5 16 0.5z"],
    ["jade-400", "M16 1.5C9 1.5 4 12 4 18.5A12 12 0 0 0 16 30.5L13 25L19 20L13 13.5L19 8z", "flat"],
    [INK, "M16 1L19 8L13 13.5L19 20L13 25L16 31", 2.2],
  ],
};

/** An icon's picture on the 32-grid; the caller frames and scales it. */
export function Pictogram({ icon }: { icon: string }): ReactElement {
  return (
    <g strokeLinecap="round" strokeLinejoin="round">
      {(ART[icon] ?? [["parchment", disc(16, 16, 12)] as const]).map(([name, path, as], index) =>
        typeof as === "number" ? (
          <g key={index} fill="none">
            {name !== INK && <path d={path} stroke={color(INK)} strokeWidth={as + 2 * OUTLINE - 0.5} />}
            <path d={path} stroke={color(name)} strokeWidth={as} />
          </g>
        ) : (
          <path key={index} d={path} fill={color(name)} stroke={as === "flat" ? "none" : color(INK)} strokeWidth={OUTLINE} />
        ),
      )}
    </g>
  );
}

type Frame = { shape: string; ground: Pal; rim: Pal; light: string; place: string };

/** Each tier's frame on a grid of 48: a rounded square, a hexagon and a cut gem, each in its own color too. */
const FRAMES: Readonly<Record<BgAugmentTier, Frame>> = {
  silver: { shape: "M11 2.5H37Q45.5 2.5 45.5 11V37Q45.5 45.5 37 45.5H11Q2.5 45.5 2.5 37V11Q2.5 2.5 11 2.5z", ground: "slate-700", rim: "ink-200", light: "M5 32V11Q5 5 11 5H32z", place: "translate(7.5 7.5) scale(1.03)" },
  gold: { shape: "M24 1.8L43.5 12.9V35.1L24 46.2L4.5 35.1V12.9z", ground: "wood-700", rim: "gold-300", light: "M7 14.5L24 4.7V24L7 33.5z", place: "translate(9 9) scale(.94)" },
  prismatic: { shape: "M10 2.5H38L46.5 15Q39.5 32 24 46.5Q8.5 32 1.5 15z", ground: "amethyst-700", rim: "amethyst-300", light: "M11.5 5L17 15H4.5zM36.5 5L31 15H43.5zM24 43Q10.5 30 5.5 18H17z", place: "translate(10 5) scale(.875)" },
};

/** An augment's picture in its tier's frame. */
export function AugmentFrame({ icon, tier }: { icon: string; tier: BgAugmentTier }): ReactElement {
  const { shape, ground, rim, light, place } = FRAMES[tier];
  return (
    <svg viewBox="0 0 48 48" strokeLinejoin="round" aria-hidden="true" focusable="false" className="bg-augicon__svg">
      <path d={shape} fill={color(ground)} stroke={color(INK)} strokeWidth="4.5" />
      <path d={light} fill={color(rim)} opacity=".14" />
      <path d={shape} fill="none" stroke={color(rim)} strokeWidth="2.2" />
      <g transform={place}>
        <Pictogram icon={icon} />
      </g>
    </svg>
  );
}

const GROUNDS: Readonly<Record<string, Pal>> = {
  flip: "jade-700", bulwark: "slate-700", copy: "amethyst-700", calendar: "blue-800", "stairs-up": "jade-500", paw: "jade-900",
  mousetrap: "slate-700", lamp: "amethyst-700", letters: "wood-700", eraser: "wood-600", bolt: "lacquer-900", burst: "slate-800",
  swap: "slate-700", potion: "blue-800", ship: "blue-800", egg: "wood-700",
};

/** A hero power's picture on its round ground; the stylesheet draws the ring and the states. */
export function PowerArt({ icon }: { icon: string }): ReactElement {
  return (
    <svg viewBox="0 0 48 48" focusable="false" className="bg-power__svg">
      <circle cx="24" cy="24" r="21.5" fill={color(GROUNDS[icon] ?? "wood-700")} stroke={color(INK)} strokeWidth="4.5" />
      <circle cx="24" cy="24" r="21.5" className="bg-power__ring" />
      <g transform="translate(9 9) scale(.94)">
        <Pictogram icon={icon} />
      </g>
    </svg>
  );
}
