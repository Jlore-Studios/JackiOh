// R10040002: a Legendary or Mythic hero's entrance: the hero lands on its portrait out of a burst of its own. On the
// board it is drawn while the opening deal runs and goes with it (game/opening.ts), so it asks for no time of its own;
// it is silent, takes no pointer, lies under the mulligan and never moves the hero's box. Reduce motion and Low
// graphics draw none. The Collection plays the same one at a larger size.

import type { CSSProperties, ReactElement } from "react";

import type { PortraitId } from "@jackioh/shared";

import { BUST_SIDE } from "../../battlegrounds/portraits/ink.ts";
import { useOsReducedMotion } from "../../game/useOsReducedMotion.ts";
import { useSetting } from "../../settings/store.ts";
import { PORTRAIT_LOOKS } from "../portraitLook.ts";
import { hasEntrance, HERO_BUSTS } from "./index.ts";
import "./heroes.css";

const STROKE = { fill: "none", strokeLinecap: "round", strokeLinejoin: "round" } as const;

/** What bursts from behind each hero, in a box 120 a side with the portrait at its center. */
const MOTIFS: Readonly<Partial<Record<PortraitId, ReactElement>>> = {
  // A storm wound round him.
  zephrys: (
    <g {...STROKE} stroke="#ffffff" strokeWidth="5">
      <path d="M60 14 C96 14 108 46 92 72 M60 106 C24 106 12 74 28 48" />
      <path d="M22 26 C34 10 54 22 44 32 M98 94 C86 110 66 98 76 88" stroke="#b9e2ff" />
    </g>
  ),
  // A broken recording: brackets, bars and a red light.
  freshjack: (
    <g>
      <path d="M14 34 V14 H34 M86 14 H106 V34 M106 86 V106 H86 M34 106 H14 V86" {...STROKE} stroke="#ffffff" strokeWidth="5" />
      <path d="M4 48 H30 M90 56 H116 M8 72 H26 M94 78 H112" {...STROKE} stroke="#f04fb4" strokeWidth="6" />
      <circle cx="26" cy="25" r="5" fill="#ff3b4e" />
    </g>
  ),
  // Four claws.
  yates: (
    <path
      d="M22 8 Q44 52 20 112 Q30 60 22 8 z M44 2 Q66 54 42 118 Q52 60 44 2 z M76 2 Q98 54 74 118 Q84 60 76 2 z M98 8 Q118 52 96 112 Q106 60 98 8 z"
      fill="#fff4d8"
    />
  ),
  // His court of candles.
  wagtoggle: (
    <g>
      <path d="M12 60 h8 v30 h-8 z M30 24 h8 v22 h-8 z M82 24 h8 v22 h-8 z M100 60 h8 v30 h-8 z" fill="#fffdf5" />
      <path
        d="M16 58 q-9 -9 0 -22 q9 13 0 22 z M34 22 q-9 -9 0 -20 q9 11 0 20 z M86 22 q-9 -9 0 -20 q9 11 0 20 z M104 58 q-9 -9 0 -22 q9 13 0 22 z"
        fill="#ffd94a"
        stroke="#ff7a2e"
        strokeWidth="2"
      />
    </g>
  ),
  // The lesson on the board.
  ky: (
    <g {...STROKE} stroke="#fffdf5" strokeWidth="4">
      <path d="M12 22 L20 34 L28 8 H46" />
      <path d="M84 12 H104 M88 12 V32 M100 12 V32" />
      <path d="M12 92 h16 M20 84 v16 M36 104 l10 -10 m-10 0 l10 10" />
      <path d="M78 92 H94 M78 100 H94 M100 88 q10 0 6 9 q-2 4 -8 8 h12" />
    </g>
  ),
  // The road, already behind her.
  yile: (
    <g {...STROKE} strokeWidth="5">
      <path d="M2 30 H52 M0 60 H40 M2 90 H52" stroke="#4df0e0" />
      <path d="M12 44 H60 M12 76 H60" stroke="#eaffff" />
      <path d="M88 28 L112 60 L88 92" stroke="#eaffff" strokeWidth="7" />
    </g>
  ),
};

/** Whether an entrance would play now: none under Reduce motion, the system's reduced motion or Low graphics. */
export function useEntrancesPlay(): boolean {
  const panel = useSetting("reduceMotion");
  const system = useOsReducedMotion();
  const low = useSetting("lowGraphics");
  return !panel && !system && !low;
}

export function HeroEntrance({ portrait, durationMs }: { portrait: PortraitId; durationMs: number }): ReactElement | null {
  const plays = useEntrancesPlay();
  const Bust = HERO_BUSTS[portrait];
  if (!plays || !hasEntrance(portrait) || Bust === undefined) return null;
  const look = PORTRAIT_LOOKS[portrait];
  return (
    <span
      className="hero-entrance"
      data-testid="hero-entrance"
      data-hero={portrait}
      aria-hidden="true"
      style={{ "--entrance-ms": `${String(durationMs)}ms`, "--hero-light": look.light, "--hero-rim": look.rim, "--hero-lit": look.ground[0], "--hero-ground": look.ground[1] } as CSSProperties}
    >
      <span className="hero-entrance-burst" />
      <svg className="hero-entrance-motif" viewBox="0 0 120 120">
        {MOTIFS[portrait]}
      </svg>
      <span className="hero-entrance-figure">
        <svg viewBox={`0 0 ${String(BUST_SIDE)} ${String(BUST_SIDE)}`}>
          <Bust state="won" />
        </svg>
      </span>
    </span>
  );
}
