// R10040002: what a Mythic hero puts round its plate: a ring outside the plate's own edge and one ornament at each end.
// It is drawn behind the badges, takes no pointer and no room, and stands down while the hero is a target or picked
// (heroes.css), so a highlight reads as it does on Mr. Vanilla. Its one loop takes the board's loop budget (R5389000).

import type { CSSProperties, ReactElement } from "react";

import type { PortraitId } from "@jackioh/shared";

import type { HeroState } from "../../battlegrounds/portraits/ink.ts";
import { MOTION_LOOP_COSTS } from "../../cards/constants.ts";
import { useLoopMotion } from "../../cards/cosmetics.ts";
import { REST_LOOP_RANK } from "../../cards/motionSlots.ts";
import { HERO_DRESSING_LOOP_MS } from "../config.ts";
import { PORTRAIT_LOOKS } from "../portraitLook.ts";
import { isMythicHero } from "./index.ts";
import "./heroes.css";

/** Each Mythic hero's ornaments: the one at the plate's start and the one at its end. */
const ORNAMENTS: Readonly<Partial<Record<PortraitId, readonly [ReactElement, ReactElement]>>> = {
  // Chalk, and a marked paper.
  ky: [
    <path key="chalk" d="M3 15 L13 3 L17 6 L7 18 z" fill="#fffdf5" stroke="#1d1420" strokeWidth="1.2" strokeLinejoin="round" />,
    <g key="paper">
      <path d="M4 3 L16 2 L17 17 L5 18 z" fill="#fffdf5" stroke="#1d1420" strokeWidth="1.2" strokeLinejoin="round" />
      <path d="M7 6.5 h6 M7.2 9.5 h5 M9 14.5 l2 1.5 3.5 -4.5" fill="none" stroke="#c22a3a" strokeWidth="1.4" strokeLinecap="round" />
    </g>,
  ],
  // Two chevrons, both pointing the way she is going.
  yile: [
    <path key="back" d="M3 4 L10 10 L3 16 M10 4 L17 10 L10 16" fill="none" stroke="#7ff7ea" strokeWidth="2.4" strokeLinejoin="round" strokeLinecap="round" />,
    <path key="front" d="M3 4 L10 10 L3 16 M10 4 L17 10 L10 16" fill="none" stroke="#eaffff" strokeWidth="2.4" strokeLinejoin="round" strokeLinecap="round" />,
  ],
};

export function HeroDressing({
  portrait,
  mood,
  still = false,
}: {
  portrait: PortraitId;
  mood: HeroState;
  /** Draw it with its loop held (a reveal's still, R10042003). */
  still?: boolean;
}): ReactElement | null {
  const wanted = isMythicHero(portrait);
  const moving = useLoopMotion(wanted && !still, REST_LOOP_RANK, MOTION_LOOP_COSTS.heroDressing, "hero-dressing");
  const ornaments = ORNAMENTS[portrait];
  if (!wanted || ornaments === undefined) return null;
  const look = PORTRAIT_LOOKS[portrait];
  return (
    <span
      className="hero-dressing"
      data-testid="hero-dressing"
      data-hero={portrait}
      data-mood={mood}
      data-loop-motion={moving ? "on" : "held"}
      aria-hidden="true"
      style={{ "--hero-rim": look.rim, "--hero-ground": look.ground[1], "--hero-dressing-ms": `${String(HERO_DRESSING_LOOP_MS)}ms` } as CSSProperties}
    >
      <span className="hero-dressing-live" />
      {ornaments.map((ornament, end) => (
        <svg key={ornament.key} className="hero-dressing-ornament" data-end={end === 0 ? "start" : "end"} viewBox="0 0 20 20">
          {ornament}
        </svg>
      ))}
    </span>
  );
}
