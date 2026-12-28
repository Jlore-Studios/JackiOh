// Every hero's colors in the portraits' frame (`emotes/PortraitArt.tsx`). The first six are the card game's own.

import { PORTRAIT_LOOKS, type PortraitLook } from "../emotes/portraitLook.ts";

export const HERO_LOOKS: Readonly<Record<string, PortraitLook>> = {
  "bg-hero-mr-vanilla": PORTRAIT_LOOKS.vanilla,
  "bg-hero-gary": PORTRAIT_LOOKS.gary,
  "bg-hero-tempo-timmy": PORTRAIT_LOOKS.timmy,
  "bg-hero-big-d-fender": PORTRAIT_LOOKS.dfender,
  "bg-hero-the-felinors": PORTRAIT_LOOKS.felinors,
  "bg-hero-jlockeed-shredder-10": PORTRAIT_LOOKS.shredder,
  "bg-hero-ky": { ground: ["#8c7bff", "#170f45"], light: "#dcd6ff", rim: "#b3a6ff", mote: "#f0edff" },
  "bg-hero-yile": { ground: ["#4df0e0", "#06343f"], light: "#d5fffa", rim: "#7ff7ea", mote: "#e9fffc" },
  "bg-hero-silly-silas": { ground: ["#c6f24d", "#2c3a08"], light: "#f5ffd0", rim: "#dcff7a", mote: "#faffe6" },
  "bg-hero-jlease": { ground: ["#d9a066", "#3a1f0c"], light: "#ffe9cf", rim: "#f0c08c", mote: "#fff5e8" },
  "bg-hero-jazakus": { ground: ["#b34dff", "#220840"], light: "#b6ffd2", rim: "#d08bff", mote: "#ccffdf" },
  "bg-hero-zoomerbin": { ground: ["#ff7ab0", "#241552"], light: "#9ff3ff", rim: "#ff9fc6", mote: "#d3faff" },
  "bg-hero-zephrys": { ground: ["#4d8dff", "#3d2203"], light: "#ffe9a0", rim: "#ffd24d", mote: "#fff3c4" },
  "bg-hero-xxfreshjack": { ground: ["#38c6ff", "#07172e"], light: "#ffe0b8", rim: "#6fd8ff", mote: "#e0f7ff" },
  "bg-hero-drake-breeder": { ground: ["#ff6a3d", "#133a1c"], light: "#ffd9a8", rim: "#ff9a5e", mote: "#ffe8cc" },
  "bg-hero-yates": { ground: ["#c9ccd6", "#2a2433"], light: "#ffffff", rim: "#e6d9b0", mote: "#f7f2e2" },
};
