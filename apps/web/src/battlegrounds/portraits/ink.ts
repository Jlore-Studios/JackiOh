// What every hero's bust is drawn with (#9951): one ink, a face for each state, and the skins.

export type HeroState = "idle" | "hurt" | "out" | "won";

export const HERO_STATES: readonly HeroState[] = ["idle", "hurt", "out", "won"];

/** Every bust is drawn in a box this many units a side. */
export const BUST_SIDE = 64;

export type BustProps = { state: HeroState };

export const INK = "#1d1420";
/** A shape's outline. */
export const EDGE = { stroke: INK, strokeWidth: 1.6, strokeLinejoin: "round" } as const;
/** A line of its own: a brow, a mouth, a seam. */
export const LINE = { fill: "none", stroke: INK, strokeWidth: 2, strokeLinecap: "round", strokeLinejoin: "round" } as const;

/** A skin and its side away from the light, which comes from the upper left. */
export type Skin = { lit: string; shade: string };

export const SKINS = {
  pale: { lit: "#f8dcc0", shade: "#dcab8c" },
  fair: { lit: "#f5c79c", shade: "#d3966a" },
  tan: { lit: "#dc9f6b", shade: "#b0713f" },
  brown: { lit: "#a96c45", shade: "#7d472a" },
  deep: { lit: "#7b4a31", shade: "#542d1c" },
} as const satisfies Record<string, Skin>;
