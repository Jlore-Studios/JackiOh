// A bartender's bust in the heroes' own frame (R9951000).

import type { ReactElement } from "react";

import { PortraitFrame } from "../../emotes/PortraitArt.tsx";
import { portraitMotes } from "../../emotes/portraitLook.ts";
import { BUST_SIDE } from "../portraits/index.ts";
import type { HeroState } from "../portraits/ink.ts";
import { BARTENDER_BUSTS } from "./busts.tsx";
import { BARTENDER_LOOKS, type BartenderId } from "./who.ts";

export function BartenderPortrait({ who, state = "idle" }: { who: BartenderId; state?: HeroState }): ReactElement {
  const Bust = BARTENDER_BUSTS[who];
  const id = `bartender-${who}`;
  return (
    <span className="bg-portrait" data-loop-motion="held" aria-hidden="true">
      <PortraitFrame id={id} look={BARTENDER_LOOKS[who]} motes={portraitMotes(id)}>
        <svg className="bg-bust" viewBox={`0 0 ${BUST_SIDE} ${BUST_SIDE}`}>
          <Bust state={state} />
        </svg>
      </PortraitFrame>
    </span>
  );
}
