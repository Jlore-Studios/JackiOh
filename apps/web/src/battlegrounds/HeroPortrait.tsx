// A hero's portrait (BG7): the card game's own where the hero is one of its six, else the hero's card in the same frame.

import type { ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import { PORTRAIT_IDS } from "@jackioh/shared";

import { PortraitArt, PortraitFrame } from "../emotes/PortraitArt.tsx";
import { portraitMotes } from "../emotes/portraitLook.ts";
import { portraitDefs } from "../emotes/portraits.ts";
import { bgContent } from "./content.ts";
import { HERO_LOOKS } from "./heroLooks.ts";

/** `idle`: its light and motes move, for the pick; a strip of eight stands still. */
export function HeroPortrait({ hero, idle = false }: { hero: string | undefined; idle?: boolean }): ReactElement {
  return (
    <span className="bg-portrait" data-loop-motion={idle ? undefined : "held"} aria-hidden="true">
      {hero !== undefined && <Art hero={hero} />}
    </span>
  );
}

function Art({ hero }: { hero: string }): ReactElement | null {
  const defId = bgContent().heroes[hero]?.def;
  const known = PORTRAIT_IDS.find((id) => portraitDefs()[id].defId === defId);
  if (known !== undefined) return <PortraitArt portrait={known} />;
  const [def, look] = [defId === undefined ? undefined : CATALOG[defId], HERO_LOOKS[hero]];
  if (def === undefined || look === undefined) return null;
  return <PortraitFrame id={hero} def={def} look={look} motes={portraitMotes(hero)} />;
}
