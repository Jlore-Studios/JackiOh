// A hero's portrait (BG7, #9951): a bust of their own in the card game's portrait frame, never their card's picture.

import type { ReactElement } from "react";

import { PortraitFrame } from "../emotes/PortraitArt.tsx";
import { portraitMotes } from "../emotes/portraitLook.ts";
import { HERO_LOOKS } from "./heroLooks.ts";
import { BUST_SIDE, HERO_ART } from "./portraits/index.ts";
import type { HeroState } from "./portraits/ink.ts";

export type HeroPortraitProps = {
  hero: string | undefined;
  /** Its light and motes move, for the pick; a strip of eight stands still. */
  moving?: boolean;
  /** The face they wear (R9951000). */
  state?: HeroState;
};

export function HeroPortrait({ hero, moving = false, state = "idle" }: HeroPortraitProps): ReactElement {
  return (
    <span className="bg-portrait" data-state={state} data-loop-motion={moving ? undefined : "held"} aria-hidden="true">
      {hero !== undefined && <Art hero={hero} state={state} />}
    </span>
  );
}

function Art({ hero, state }: { hero: string; state: HeroState }): ReactElement | null {
  const [Bust, look] = [HERO_ART[hero], HERO_LOOKS[hero]];
  if (Bust === undefined || look === undefined) return null;
  return (
    <PortraitFrame id={hero} look={look} motes={portraitMotes(hero)}>
      <svg className="bg-bust" viewBox={`0 0 ${BUST_SIDE} ${BUST_SIDE}`}>
        <Bust state={state} />
      </svg>
    </PortraitFrame>
  );
}
