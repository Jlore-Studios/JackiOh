// The set mark on a card's frame (R503), as a printed card carries its expansion symbol: Core a ringed
// orb, Classic a columned temple (Classic+ with a plus), Meditative an ensō with a red seal (Meditative+
// with a plus, R2718000), Stinkyscape a green planet with stink lines (R1883000; Stinkyscape+ the same
// with a plus, R3572000), Training Grounds a straw target over two crossed practice swords (R2202000),
// the held Infinite Assault set a red infinity loop on a dark hexagonal chip (R4577009), the held
// Felinors vs Humans set a roundel split down a lightning seam, a Felinor's head on its orange half and
// a Human's on its blue (R5235000), the Stinkyscape++ set Stinkyscape's planet with two pluses
// (#5689, shipped by R5677000), the Vainglorious set (shipped by R8144000) a crimson heater shield under a gold crown with an item
// shop's cyan crystal on it (R5865552; Vainglorious+ the same with a plus, #9663), the Puzzle Box set a closed wooden box with a jigsaw seam (R8363000), the Battlegrounds
// set eight seats around a gold table (R9249052); any other set (the reserved Boss sets, one this client does not know yet) a plain diamond, so
// every card shows one.
//
// Presentation only: the set is public catalog data (§5.1) and no rule reads the mark (CLAUDE.md
// rule 7). Each glyph is an original SVG drawn as an `<img>` of a `data:` URI with no <text> and no
// <title>, as icons.tsx draws the face's other glyphs, so a face stays span, strong and img (B12).
//
// R2718000: the same glyph, as one faint flat silhouette cut by an SVG filter, is the set's watermark
// behind a face's rules text (`watermarkOf`), so a later set needs only its mark; a set with no glyph of
// its own (Boss, Boss-X, one newer than this build) prints none, not the diamond.

import { t } from "../i18n/i18n.ts";

export type SetMarkKind =
  | "core"
  | "classic"
  | "classic-plus"
  | "meditative"
  | "meditative-plus"
  | "stinkyscape"
  | "stinkyscape-plus"
  | "training-grounds"
  | "infinite-assault"
  | "felinors-vs-humans"
  | "stinkyscape-plus-plus"
  | "vainglorious"
  | "puzzle-box"
  | "battlegrounds"
  | "vainglorious-plus"
  | "jlore-jlards"
  | "unknown";

/** A set mark that is a set's own, not the fallback diamond: the sets that have a watermark (R2718000). */
export type WatermarkKind = Exclude<SetMarkKind, "unknown">;

export type Watermark = {
  kind: WatermarkKind;
  /** The set's silhouette in `WATERMARK_INK` at `WATERMARK_OPACITY`, as a `data:image/svg+xml` URI, for a parchment rules box. */
  src: string;
  /** The same silhouette in `WATERMARK_INK_ON_DARK` at `WATERMARK_OPACITY_ON_DARK`, for the inspect panels' dark ground. */
  srcOnDark: string;
};

export type SetMark = {
  kind: SetMarkKind;
  /** What `title` and `aria-label` say: "Classic+ set". */
  label: string;
  /** The glyph, as a `data:image/svg+xml` URI. */
  src: string;
};

/**
 * Below this face height the mark is noise (a face-up backrow card, a phone's smallest hand): the
 * `@container cardface (max-height: 99px)` rule in setmark.css hides it, and must say one less.
 */
export const SET_MARK_MIN_FACE_PX = 100;

/** R2718000: the watermark's ink on a parchment rules box, a darker shade of the box's own colour. */
export const WATERMARK_INK = "#6b4f2a";
/** R2718000: how much of `WATERMARK_INK` shows on parchment; low enough that the text keeps the box's contrast floor. */
export const WATERMARK_OPACITY = 0.12;
/** R2718000: the watermark's ink on the inspect panels' dark ground, a lighter shade of the panel's own colour. */
export const WATERMARK_INK_ON_DARK = "#e3d2ac";
/** R2718000: how much of `WATERMARK_INK_ON_DARK` shows on the dark ground. */
export const WATERMARK_OPACITY_ON_DARK = 0.06;
/** R2718000: the watermark's height as a percentage of its box's; setmark.css and inspect.css write it as `top` and `height`. */
export const WATERMARK_SIZE_PCT = 88;

const SVG_NS = "http://www.w3.org/2000/svg";
const BRONZE = "#e6b35c";
const BRONZE_INK = "#2a1906";
const WOOD = "#c58a48";
const WOOD_INK = "#3a2210";
const STRAW = "#f1dfa8";
const TARGET_RED = "#d2452f";
const CHIP = "#2b3038";
const CHIP_INK = "#0c0e12";
const CHIP_TRACE = "#5ad1ff";
const ASSAULT_RED = "#ff4a3a";
const FELINOR_ORANGE = "#f2a33a";
const HUMAN_BLUE = "#5b8fd6";
const VERSUS_INK = "#1a1420";
const VERSUS_SEAM = "#fff3d6";
const VAIN_CRIMSON = "#b3263a";
const VAIN_INK = "#2a0a10";
const VAIN_GOLD = "#f2c14e";
const VAIN_GOLD_INK = "#3a2208";
const VAIN_CRYSTAL = "#5ad1ff";
const VAIN_CRYSTAL_INK = "#0b2a3a";

/** A wooden practice sword from the hilt at (x1, y1) to the tip at (x2, y2), outlined. */
function woodenSword(x1: number, y1: number, x2: number, y2: number): string {
  return (
    `<path d='M${x1} ${y1}L${x2} ${y2}' stroke='${WOOD_INK}' stroke-width='3.6' stroke-linecap='round'/>` +
    `<path d='M${x1} ${y1}L${x2} ${y2}' stroke='${WOOD}' stroke-width='2' stroke-linecap='round'/>`
  );
}

/** A temple front: a pediment, three columns and a plinth. */
const TEMPLE =
  `<path d='M12 1.8L22 7.2H2Z M4.2 8.4H7.4V16.6H4.2Z M10.4 8.4H13.6V16.6H10.4Z M16.6 8.4H19.8V16.6H16.6Z M1.8 17.8H22.2V21.6H1.8Z' ` +
  `fill='${BRONZE}' stroke='${BRONZE_INK}' stroke-width='1.3' stroke-linejoin='round'/>`;

/** An ensō: a brushed open circle in ink, with a small red seal. */
const ENSO =
  `<circle cx='12' cy='12' r='10.6' fill='#efe6d2' stroke='#1b1f27' stroke-width='1.2'/>` +
  `<path d='M15.9 5.25A7.8 7.8 0 1 0 19.33 9.33L18.35 9.12A5.8 5.8 0 1 1 15.8 6.08Z' fill='#17130f' stroke='#17130f' stroke-width='0.7' stroke-linejoin='round'/>` +
  `<rect x='15.6' y='15.6' width='4.2' height='4.2' rx='0.5' fill='#c8322b' stroke='#5a0f0b' stroke-width='0.6'/>`;

/** Stinkyscape's mark (R1883000): a green ringed planet in deep space under stink lines; Stinkyscape+'s is this with the plus (R3572000). */
const STINKY_PLANET =
  `<circle cx='12' cy='12' r='10.6' fill='#1c1446' stroke='#08061a' stroke-width='1.2'/>` +
  `<path d='M7.6 8.6Q6.6 7.4 7.6 6.2T7.6 3.8M10.6 8Q9.6 6.8 10.6 5.6T10.6 3.2M13.6 8.6Q12.6 7.4 13.6 6.2T13.6 3.8' fill='none' stroke='#b6f06a' stroke-width='1.1' stroke-linecap='round'/>` +
  `<path d='M2.6 14.2A8 2.2 0 0 1 18.6 14.2' transform='rotate(-18 10.6 14.2)' fill='none' stroke='#f1dc6b' stroke-width='1.2'/>` +
  `<circle cx='10.6' cy='14.2' r='4.6' fill='#7fd23e' stroke='#16300a' stroke-width='1'/>` +
  `<path d='M18.6 14.2A8 2.2 0 0 1 2.6 14.2' transform='rotate(-18 10.6 14.2)' fill='none' stroke='#f1dc6b' stroke-width='1.2'/>` +
  `<path d='M18.4 4.6L19.1 6.7L21.2 7.4L19.1 8.1L18.4 10.2L17.7 8.1L15.6 7.4L17.7 6.7Z' fill='#fff6c8'/>`;

/** The plus a "+" set's mark carries, in the top right corner. */
const PLUS = `<path d='M17.6 0.8H21.2V4.4H23.6V8H21.2V11.6H17.6V8H14.4V4.4H17.6Z' fill='#9dff8a' stroke='#0f2e0a' stroke-width='1.2' stroke-linejoin='round'/>`;

/** A "+" set's mark: its parent's scaled down, and the plus. */
function plusMark(parent: string): string {
  return `<g transform='translate(0 4.6) scale(0.8)'>${parent}</g>${PLUS}`;
}

const PLUS_PLUS = `<g transform='translate(3.4 -0.08) scale(0.6)'>${PLUS}</g><g transform='translate(9.4 -0.08) scale(0.6)'>${PLUS}</g>`;

/** A "++" set's mark: its parent's smaller, and two pluses. */
function plusPlusMark(parent: string): string {
  return `<g transform='translate(0 6.2) scale(0.74)'>${parent}</g>${PLUS_PLUS}`;
}

/** R5865552: Vainglorious's mark, the item shop's champion: a crimson heater shield, a gold rim, a cut cyan crystal on it and a crown above; Vainglorious+'s is this with the plus (#9663). */
const VAIN_SHIELD =
  `<path d='M12 3.4L20.2 6.2V12.2C20.2 16.9 16.8 20.4 12 22.4C7.2 20.4 3.8 16.9 3.8 12.2V6.2Z' fill='${VAIN_CRIMSON}' stroke='${VAIN_INK}' stroke-width='1.3' stroke-linejoin='round'/>` +
  `<path d='M12 5.4L18.4 7.6V12.2C18.4 15.8 15.9 18.6 12 20.3C8.1 18.6 5.6 15.8 5.6 12.2V7.6Z' fill='none' stroke='${VAIN_GOLD}' stroke-width='0.8' stroke-linejoin='round'/>` +
  `<path d='M12 8.4L15.2 12.6L12 17.6L8.8 12.6Z' fill='${VAIN_CRYSTAL}' stroke='${VAIN_CRYSTAL_INK}' stroke-width='0.8' stroke-linejoin='round'/>` +
  `<path d='M8.8 12.6H15.2M12 8.4V17.6' fill='none' stroke='#e8fbff' stroke-width='0.4'/>` +
  `<path d='M6.8 5.6L8.4 1.4L10.6 4L12 0.8L13.4 4L15.6 1.4L17.2 5.6Z' fill='${VAIN_GOLD}' stroke='${VAIN_GOLD_INK}' stroke-width='0.9' stroke-linejoin='round'/>`;

const GLYPHS: Readonly<Record<SetMarkKind, string>> = {
  core:
    `<circle cx='12' cy='12' r='9.6' fill='#d3dae6' stroke='#1b1f27' stroke-width='1.6'/>` +
    `<circle cx='12' cy='12' r='5.8' fill='#1b1f27'/><circle cx='12' cy='12' r='3' fill='#d3dae6'/>`,
  classic: TEMPLE,
  "classic-plus": plusMark(TEMPLE),
  meditative: ENSO,
  "meditative-plus": plusMark(ENSO),
  stinkyscape: STINKY_PLANET,
  "stinkyscape-plus": plusMark(STINKY_PLANET),
  "training-grounds":
    woodenSword(3, 21, 21.2, 2.8) +
    woodenSword(21, 21, 2.8, 2.8) +
    `<path d='M3.4 17.2L6.8 20.6M20.6 17.2L17.2 20.6' stroke='${WOOD_INK}' stroke-width='1.8' stroke-linecap='round'/>` +
    `<circle cx='12' cy='12' r='7.6' fill='${STRAW}' stroke='${WOOD_INK}' stroke-width='1.2'/>` +
    `<circle cx='12' cy='12' r='5.2' fill='${TARGET_RED}' stroke='${WOOD_INK}' stroke-width='0.6'/>` +
    `<circle cx='12' cy='12' r='3' fill='${STRAW}'/><circle cx='12' cy='12' r='1.3' fill='${TARGET_RED}'/>`,
  "infinite-assault":
    `<path d='M12 1.6L21 6.8V17.2L12 22.4L3 17.2V6.8Z' fill='${CHIP}' stroke='${CHIP_INK}' stroke-width='1.4' stroke-linejoin='round'/>` +
    `<path d='M12 4.6L18.4 8.3V15.7L12 19.4L5.6 15.7V8.3Z' fill='none' stroke='${CHIP_TRACE}' stroke-width='0.8' stroke-linejoin='round'/>` +
    `<path d='M12 12C10.4 9.6 6.4 9.6 6.4 12C6.4 14.4 10.4 14.4 12 12C13.6 9.6 17.6 9.6 17.6 12C17.6 14.4 13.6 14.4 12 12Z' fill='none' stroke='${ASSAULT_RED}' stroke-width='1.8' stroke-linecap='round'/>`,
  "felinors-vs-humans":
    `<path d='M12 1.6A10.4 10.4 0 0 0 12 22.4Z' fill='${FELINOR_ORANGE}' stroke='${VERSUS_INK}' stroke-width='1.2' stroke-linejoin='round'/>` +
    `<path d='M12 1.6A10.4 10.4 0 0 1 12 22.4Z' fill='${HUMAN_BLUE}' stroke='${VERSUS_INK}' stroke-width='1.2' stroke-linejoin='round'/>` +
    `<path d='M4.6 12L4.8 7.6L7.6 10.6Z M10.2 12L10 7.6L7.2 10.6Z' fill='${VERSUS_INK}' stroke='${VERSUS_INK}' stroke-width='0.6' stroke-linejoin='round'/>` +
    `<circle cx='7.4' cy='13.4' r='3.2' fill='${VERSUS_INK}'/>` +
    `<circle cx='16.6' cy='9.6' r='2.4' fill='${VERSUS_INK}'/>` +
    `<path d='M13.4 18.2Q13.4 13.4 16.6 13.4Q19.8 13.4 19.8 18.2Z' fill='${VERSUS_INK}'/>` +
    `<path d='M12.9 2.4L11.2 9.8L13 10.6L11.1 21.6' fill='none' stroke='${VERSUS_SEAM}' stroke-width='1.2' stroke-linecap='round' stroke-linejoin='round'/>`,
  "stinkyscape-plus-plus": plusPlusMark(STINKY_PLANET),
  vainglorious: VAIN_SHIELD,
  // R8363000: a closed wooden puzzle box, its lid a jigsaw seam.
  "puzzle-box":
    `<path d='M12 1.8L21.4 6.6V17.4L12 22.2L2.6 17.4V6.6Z' fill='#8a5a2b' stroke='#2a1a0c' stroke-width='1.4' stroke-linejoin='round'/>` +
    `<path d='M12 1.8L21.4 6.6L12 11.4L2.6 6.6Z' fill='#d9a860' stroke='#2a1a0c' stroke-width='1' stroke-linejoin='round'/>` +
    `<path d='M12 11.4V14.2A1.8 1.8 0 1 1 12 17.8V22.2' fill='none' stroke='#2a1a0c' stroke-width='1.2' stroke-linecap='round'/>`,
  // R9249052: the eight seats of a lobby around its table.
  battlegrounds:
    `<circle cx='12' cy='12' r='10.4' fill='#3a2417' stroke='#1c100a' stroke-width='1.4'/>` +
    `<g fill='#e2683c' stroke='#1c100a' stroke-width='0.6'><circle cx='12' cy='4.2' r='1.9'/><circle cx='17.5' cy='6.5' r='1.9'/><circle cx='19.8' cy='12' r='1.9'/><circle cx='17.5' cy='17.5' r='1.9'/><circle cx='12' cy='19.8' r='1.9'/><circle cx='6.5' cy='17.5' r='1.9'/><circle cx='4.2' cy='12' r='1.9'/><circle cx='6.5' cy='6.5' r='1.9'/></g>` +
    `<circle cx='12' cy='12' r='4.4' fill='#f0c255' stroke='#1c100a' stroke-width='1.1'/>`,
  "vainglorious-plus": plusMark(VAIN_SHIELD),
  // §19: a gold coin with a laurel's two branches round a cut gem.
  "jlore-jlards":
    `<circle cx='12' cy='12' r='10.4' fill='#e9b949' stroke='#4a2f06' stroke-width='1.4'/>` +
    `<path d='M8.2 19.2C4.4 16.6 3.8 10.6 6.8 6.4M15.8 19.2C19.6 16.6 20.2 10.6 17.2 6.4' fill='none' stroke='#4a2f06' stroke-width='1.5' stroke-linecap='round' stroke-dasharray='2.4 1.3'/>` +
    `<path d='M8.8 8.6H15.2L17 11.4L12 17.6L7 11.4Z' fill='#4fc3a1' stroke='#0c332a' stroke-width='1.1' stroke-linejoin='round'/>` +
    `<path d='M7 11.4H17M12 17.6L10 11.4L12 8.6L14 11.4Z' fill='none' stroke='#0c332a' stroke-width='0.7' stroke-linejoin='round'/>`,
  unknown: `<path d='M12 1.6L22.4 12L12 22.4L1.6 12Z' fill='#bba8dc' stroke='#1d1530' stroke-width='1.6' stroke-linejoin='round'/><path d='M12 7.4L16.6 12L12 16.6L7.4 12Z' fill='#1d1530'/>`,
};

/** A glyph's body, drawn on a 24-unit square, as an SVG data URI; the pack's own emblems are drawn the same way. */
export function glyphUri(body: string): string {
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns='${SVG_NS}' viewBox='0 0 24 24'>${body}</svg>`)}`;
}

const SRC: Readonly<Record<SetMarkKind, string>> = {
  core: glyphUri(GLYPHS.core),
  classic: glyphUri(GLYPHS.classic),
  "classic-plus": glyphUri(GLYPHS["classic-plus"]),
  meditative: glyphUri(GLYPHS.meditative),
  "meditative-plus": glyphUri(GLYPHS["meditative-plus"]),
  stinkyscape: glyphUri(GLYPHS.stinkyscape),
  "stinkyscape-plus": glyphUri(GLYPHS["stinkyscape-plus"]),
  "training-grounds": glyphUri(GLYPHS["training-grounds"]),
  "infinite-assault": glyphUri(GLYPHS["infinite-assault"]),
  "felinors-vs-humans": glyphUri(GLYPHS["felinors-vs-humans"]),
  "stinkyscape-plus-plus": glyphUri(GLYPHS["stinkyscape-plus-plus"]),
  vainglorious: glyphUri(GLYPHS.vainglorious),
  "puzzle-box": glyphUri(GLYPHS["puzzle-box"]),
  battlegrounds: glyphUri(GLYPHS.battlegrounds),
  "vainglorious-plus": glyphUri(GLYPHS["vainglorious-plus"]),
  "jlore-jlards": glyphUri(GLYPHS["jlore-jlards"]),
  unknown: glyphUri(GLYPHS.unknown),
};

const KINDS: Readonly<Record<string, WatermarkKind>> = {
  Core: "core",
  Classic: "classic",
  "Classic+": "classic-plus",
  Meditative: "meditative",
  "Meditative+": "meditative-plus",
  Stinkyscape: "stinkyscape",
  "Stinkyscape+": "stinkyscape-plus",
  "Training Grounds": "training-grounds",
  "Infinite Assault": "infinite-assault",
  "Felinors vs Humans": "felinors-vs-humans",
  "Stinkyscape++": "stinkyscape-plus-plus",
  Vainglorious: "vainglorious",
  "Puzzle Box": "puzzle-box",
  Battlegrounds: "battlegrounds",
  "Vainglorious+": "vainglorious-plus",
  "Jlore Jlards": "jlore-jlards",
};

/** The mark a card of `set` wears, the diamond for a set with no glyph. */
export function setMarkOf(set: string): SetMark {
  const kind = Object.hasOwn(KINDS, set) ? (KINDS[set] ?? "unknown") : "unknown";
  return { kind, label: t("{set} set", { set: t(set) }), src: SRC[kind] };
}

/** R2718000: each pixel keeps its coverage less its luminance, cut to all or nothing, in one ink. */
function silhouetteFilter(ink: string): string {
  return (
    `<filter id='w' color-interpolation-filters='sRGB'>` +
    `<feColorMatrix type='matrix' values='0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 -0.2126 -0.7152 -0.0722 1 0'/>` +
    `<feComponentTransfer result='shape'><feFuncA type='discrete' tableValues='0 1'/></feComponentTransfer>` +
    `<feFlood flood-color='${ink}'/><feComposite in2='shape' operator='in'/></filter>`
  );
}

function watermarkSrc(kind: WatermarkKind, ink: string, opacity: number): string {
  return glyphUri(`${silhouetteFilter(ink)}<g filter='url(#w)' opacity='${String(opacity)}'>${GLYPHS[kind]}</g>`);
}

function watermark(kind: WatermarkKind): Watermark {
  return {
    kind,
    src: watermarkSrc(kind, WATERMARK_INK, WATERMARK_OPACITY),
    srcOnDark: watermarkSrc(kind, WATERMARK_INK_ON_DARK, WATERMARK_OPACITY_ON_DARK),
  };
}

const WATERMARKS: Readonly<Record<WatermarkKind, Watermark>> = {
  core: watermark("core"),
  classic: watermark("classic"),
  "classic-plus": watermark("classic-plus"),
  meditative: watermark("meditative"),
  "meditative-plus": watermark("meditative-plus"),
  stinkyscape: watermark("stinkyscape"),
  "stinkyscape-plus": watermark("stinkyscape-plus"),
  "training-grounds": watermark("training-grounds"),
  "infinite-assault": watermark("infinite-assault"),
  "felinors-vs-humans": watermark("felinors-vs-humans"),
  "stinkyscape-plus-plus": watermark("stinkyscape-plus-plus"),
  vainglorious: watermark("vainglorious"),
  "puzzle-box": watermark("puzzle-box"),
  battlegrounds: watermark("battlegrounds"),
  "vainglorious-plus": watermark("vainglorious-plus"),
  "jlore-jlards": watermark("jlore-jlards"),
};

/** R2718000: the watermark behind a card of `set`'s rules text; none for no set or a set with no symbol. */
export function watermarkOf(set: string | null): Watermark | null {
  if (set === null || !Object.hasOwn(KINDS, set)) return null;
  const kind = KINDS[set];
  return kind === undefined ? null : WATERMARKS[kind];
}

/**
 * R4596000: the accent a face of `set` wears over its frame (`data-set-accent`, setmark.css), the Infinite
 * Assault's "glitch" (a machine-written card's name split red and cyan, and a red and a cyan edge on its window); no other set has one.
 */
export type SetAccent = "glitch";

export function setAccentOf(set: string | null): SetAccent | undefined {
  return set === "Infinite Assault" ? "glitch" : undefined;
}
