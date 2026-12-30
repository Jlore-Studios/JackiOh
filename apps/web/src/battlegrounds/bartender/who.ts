// Who keeps the tavern (R9954000, R10344000).

import type { BgView } from "@jackioh/run";

import type { PortraitLook } from "../../emotes/portraitLook.ts";

export const BARTENDERS = ["bobby"] as const;
export type BartenderId = (typeof BARTENDERS)[number];

export const BARTENDER_NAMES: Readonly<Record<BartenderId, string>> = {
  bobby: "Bobby Barleymow",
};

export const BARTENDER_LOOKS: Readonly<Record<BartenderId, PortraitLook>> = {
  bobby: { ground: ["#f0a94a", "#43200a"], light: "#ffe9b8", rim: "#ffc870", mote: "#fff2d2" },
};

/** The same one in every lobby, for every seat. Null while the heroes are being picked. */
export function bartenderOf({ phase }: Pick<BgView, "phase">): BartenderId | null {
  return phase === "hero" ? null : BARTENDERS[0];
}
