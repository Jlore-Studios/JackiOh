/**
 * Particle physics per preset (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, S5). CLAUDE.md rule 9: this table is
 * where every particle number lives. Blood and frost are R502's (#27 Blood Ridden's price, #21
 * Hinder's cracked crystals) and serve any card's mark drawn in crimson or cyan (R437). Every
 * `life[1]` stays at or under FX_MAX_PARTICLE_LIFE_MS, so no burst outlives the runner's tail (R200).
 * #2792: leaf (Nature), circuit (Tech), crumb (Snack), star and exhaust (Tech's starfield and rocket).
 */
import type { FxPreset } from "./types.ts";

export type ParticlePresetSpec = {
  /** ms */
  life: readonly [number, number];
  /** CSS px per second */
  speed: readonly [number, number];
  /** CSS px diameter */
  size: readonly [number, number];
  /** px/s², negative rises */
  gravity: number;
  /** fraction of velocity lost per second, 0..1 */
  drag: number;
  /** max radians per second */
  spin: number;
  blend: "lighter" | "source-over";
  colors: readonly string[];
  /** size eases to 0 over life */
  shrink: boolean;
  /** Streak length per 1000 px/s of speed (0 or absent: a round dot). See particles.ts STREAK. */
  stretch?: number;
  /** Drawn turned by its own rotation (a paper scrap twirling), rather than squashed by it. */
  twirl?: boolean;
  /** A bloom painted at the origin of every burst of this preset (canvasFx.flash). */
  flash?: FlashSpec;
};

/** `scale` sizes the bloom against the anchor box's shorter side; `core` is its hot center, `color` the halo it cools to. */
export type FlashSpec = { core: string; color: string; scale: number; ms: number };

export const PARTICLE_PRESETS: { readonly [P in FxPreset]: ParticlePresetSpec } = {
  fire: {
    life: [320, 700],
    speed: [40, 150],
    size: [12, 30],
    gravity: -240,
    drag: 0.6,
    spin: 0,
    blend: "lighter",
    colors: ["#fff3b0", "#ffc04d", "#ff7a1a", "#e8401c"],
    shrink: true,
    flash: { core: "#fff6d6", color: "#ff7a1a", scale: 0.9, ms: 220 },
  },
  ember: {
    life: [500, 900],
    speed: [30, 150],
    size: [3, 7],
    gravity: -130,
    drag: 0.35,
    spin: 3,
    blend: "source-over",
    colors: ["#ffe08a", "#ff9a2e", "#ff5a1f"],
    shrink: true,
    stretch: 1.6,
  },
  holy: {
    life: [450, 850],
    speed: [20, 90],
    size: [10, 22],
    gravity: -150,
    drag: 0.5,
    spin: 0,
    blend: "lighter",
    colors: ["#fffbe6", "#ffec9e", "#ffd24a"],
    shrink: true,
    flash: { core: "#fffdf2", color: "#ffe28a", scale: 1.1, ms: 300 },
  },
  sparkle: {
    life: [350, 750],
    speed: [40, 170],
    size: [3, 8],
    gravity: -60,
    drag: 0.8,
    spin: 6,
    blend: "lighter",
    colors: ["#ffffff", "#fff6c8", "#c4f6ff"],
    shrink: true,
  },
  arcane: {
    life: [400, 800],
    speed: [50, 180],
    size: [5, 14],
    gravity: -40,
    drag: 0.85,
    spin: 4,
    blend: "lighter",
    colors: ["#ecd6ff", "#b784ff", "#7c52ff", "#63d2ff"],
    shrink: true,
    flash: { core: "#f6ecff", color: "#9d6bff", scale: 0.85, ms: 240 },
  },
  poison: {
    life: [500, 900],
    speed: [15, 70],
    size: [14, 32],
    gravity: -30,
    drag: 0.7,
    spin: 1,
    blend: "source-over",
    colors: ["#86dd6e", "#4fae4a", "#8a5cc2"],
    shrink: false,
  },
  smoke: {
    life: [550, 900],
    speed: [15, 70],
    size: [24, 52],
    gravity: -50,
    drag: 0.8,
    spin: 1.5,
    blend: "source-over",
    colors: ["#8c8c94", "#6d6d75", "#acacb3"],
    shrink: false,
  },
  dust: {
    life: [380, 780],
    speed: [70, 240],
    size: [14, 34],
    gravity: 60,
    drag: 0.92,
    spin: 1,
    blend: "source-over",
    colors: ["#d8c6a2", "#b39c77", "#efe2c6"],
    shrink: false,
  },
  shard: {
    life: [400, 800],
    speed: [120, 320],
    size: [4, 10],
    gravity: 420,
    drag: 0.4,
    spin: 12,
    blend: "source-over",
    colors: ["#fff7d1", "#ffd966", "#e8b923"],
    shrink: true,
    stretch: 2.2,
  },
  spark: {
    life: [180, 420],
    speed: [240, 560],
    size: [4, 9],
    gravity: 320,
    drag: 0.85,
    spin: 0,
    blend: "lighter",
    colors: ["#ffffff", "#fff0c0", "#ffb070", "#ff7a3d"],
    shrink: true,
    stretch: 6,
    flash: { core: "#ffffff", color: "#ffa347", scale: 1, ms: 200 },
  },
  gold: {
    life: [450, 850],
    speed: [60, 200],
    size: [4, 10],
    gravity: -40,
    drag: 0.6,
    spin: 5,
    blend: "lighter",
    colors: ["#fff4c2", "#ffd54a", "#e0a800"],
    shrink: true,
    flash: { core: "#fffbe8", color: "#ffc83d", scale: 1.2, ms: 280 },
  },
  prismatic: {
    life: [450, 850],
    speed: [60, 220],
    size: [4, 11],
    gravity: -30,
    drag: 0.6,
    spin: 6,
    blend: "lighter",
    colors: ["#ff7aa8", "#ffd36b", "#7dffb2", "#6bc7ff", "#c28bff"],
    shrink: true,
    flash: { core: "#ffffff", color: "#c9a4ff", scale: 1.2, ms: 280 },
  },
  void: {
    life: [450, 850],
    speed: [20, 90],
    size: [10, 24],
    gravity: 60,
    drag: 0.7,
    spin: 2,
    blend: "source-over",
    colors: ["#7a48b4", "#3d1f66", "#a26bff"],
    shrink: true,
  },
  confetti: {
    life: [600, 900],
    speed: [200, 480],
    size: [6, 11],
    gravity: 380,
    drag: 0.6,
    spin: 10,
    blend: "source-over",
    colors: ["#ff5c7a", "#ffd24a", "#5fe0a0", "#5fb6ff", "#c07bff"],
    shrink: false,
    twirl: true,
  },
  blood: {
    life: [420, 850],
    speed: [60, 230],
    size: [4, 10],
    gravity: 520,
    drag: 0.5,
    spin: 0,
    blend: "source-over",
    colors: ["#ff4a5f", "#d4142f", "#8f0a1f", "#ff8a96"],
    shrink: true,
    stretch: 1.4,
    flash: { core: "#ffe1e5", color: "#d4142f", scale: 0.8, ms: 220 },
  },
  frost: {
    life: [380, 820],
    speed: [110, 300],
    size: [3, 8],
    gravity: 260,
    drag: 0.45,
    spin: 10,
    blend: "source-over",
    colors: ["#e8fbff", "#9be8ff", "#4fc3f7", "#c9d8ff"],
    shrink: true,
    stretch: 2,
    flash: { core: "#f2fdff", color: "#6fd6ff", scale: 0.7, ms: 200 },
  },
  leaf: {
    life: [550, 900],
    speed: [30, 120],
    size: [8, 16],
    gravity: 90,
    drag: 0.8,
    spin: 5,
    blend: "source-over",
    colors: ["#c8f07a", "#7cc843", "#3f8f2a", "#e0c34a"],
    shrink: false,
    twirl: true,
  },
  circuit: {
    life: [300, 650],
    speed: [80, 260],
    size: [4, 8],
    gravity: 0,
    drag: 0.9,
    spin: 0,
    blend: "lighter",
    colors: ["#e8fdff", "#5ef0ff", "#38ff9c", "#0077ff"],
    shrink: true,
  },
  crumb: {
    life: [420, 820],
    speed: [90, 260],
    size: [4, 9],
    gravity: 480,
    drag: 0.45,
    spin: 9,
    blend: "source-over",
    colors: ["#f3d29b", "#d9a066", "#a86b32", "#7a4a22"],
    shrink: true,
    twirl: true,
  },
  star: {
    life: [450, 880],
    speed: [40, 160],
    size: [6, 13],
    gravity: -20,
    drag: 0.75,
    spin: 4,
    blend: "lighter",
    colors: ["#ffffff", "#fff3b8", "#bfd4ff"],
    shrink: true,
    twirl: true,
    flash: { core: "#ffffff", color: "#bfd4ff", scale: 0.8, ms: 220 },
  },
  exhaust: {
    life: [300, 700],
    speed: [160, 420],
    size: [8, 18],
    gravity: -120,
    drag: 0.7,
    spin: 0,
    blend: "lighter",
    colors: ["#fff4d6", "#ffb347", "#ff6a1f", "#8c8c94"],
    shrink: true,
    stretch: 2.4,
    flash: { core: "#fff8e6", color: "#ff9a3c", scale: 0.9, ms: 200 },
  },
};

/** Every preset in a fixed order: the particle pool stores a preset as its index here. */
export const PRESET_ORDER: readonly FxPreset[] = [
  "fire",
  "ember",
  "holy",
  "sparkle",
  "arcane",
  "poison",
  "smoke",
  "dust",
  "shard",
  "spark",
  "gold",
  "prismatic",
  "void",
  "confetti",
  "blood",
  "frost",
  "leaf",
  "circuit",
  "crumb",
  "star",
  "exhaust",
];
