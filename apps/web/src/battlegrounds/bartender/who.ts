// The four who keep the tavern (R9954000), and which of them has tonight's game.

import type { BgView } from "@jackioh/run";

import { hashId } from "../../cards/art/hash.ts";
import type { PortraitLook } from "../../emotes/portraitLook.ts";

export const BARTENDERS = ["bram", "alfie", "grout", "dot"] as const;
export type BartenderId = (typeof BARTENDERS)[number];

export const BARTENDER_NAMES: Readonly<Record<BartenderId, string>> = {
  bram: "Bram Barleymow",
  alfie: "Alfie Tankard",
  grout: "Obadiah Grout",
  dot: "Dot Thimble",
};

export const BARTENDER_LOOKS: Readonly<Record<BartenderId, PortraitLook>> = {
  bram: { ground: ["#f0a94a", "#43200a"], light: "#ffe9b8", rim: "#ffc870", mote: "#fff2d2" },
  alfie: { ground: ["#3fc7a0", "#0a2f33"], light: "#d9ffe9", rim: "#7ff0c4", mote: "#e8fff4" },
  grout: { ground: ["#b9563c", "#2b0d10"], light: "#ffd9c2", rim: "#e58a68", mote: "#ffe6d8" },
  dot: { ground: ["#f28fa8", "#4a1236"], light: "#ffe6ec", rim: "#ffb4c6", mote: "#fff0f4" },
};

/**
 * Tonight's, drawn from what every seat is told and keeps: who sits where, and the heroes they took. So a lobby needs
 * no word of it, online or off, and a reload finds the same one. Null while the heroes are being picked.
 */
export function bartenderOf({ phase, seats }: Pick<BgView, "phase" | "seats">): BartenderId | null {
  if (phase === "hero") return null;
  const lobby = [...seats].sort((a, b) => a.seat - b.seat).map(({ name, hero }) => [name, hero ?? ""]);
  return BARTENDERS[hashId(JSON.stringify(lobby)) % BARTENDERS.length] ?? null;
}
