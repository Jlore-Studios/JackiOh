// R9686000: a Bound hand card's chains (bound.css), with the turns left on their padlock. The engine puts the
// Bind on the card's view; this only draws it.

import type { ReactElement } from "react";

import type { FaceModel } from "../cards/model.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { BadgeBubble } from "./badgeBubble.tsx";
import { testid } from "./contract.ts";

import "./bound.css";

/** The chain's paths in a 100 by 140 box stretched over the card: around its edge, then corner to corner. */
const CHAIN_PATHS = ["M5 5 H95 V135 H5 Z", "M5 5 L95 135", "M95 5 L5 135"] as const;

const CHAIN_STROKES = ["shadow", "link", "hole"] as const;

export type Bound = { turns: number; words: string };

/** The Bind on a face, null with none. */
export function boundOf(face: Pick<FaceModel, "badges" | "enchantments">): Bound | null {
  for (const enchantment of face.enchantments) {
    if (enchantment.kind !== "bind") continue;
    const badge = face.badges.find((candidate) => candidate.kind === "bind");
    return { turns: enchantment.turns, words: badge?.words ?? "" };
  }
  return null;
}

export function BoundChains({ bound, instanceId }: { bound: Bound; instanceId: string }): ReactElement {
  return (
    <span className="bound-chains" data-testid={testid.bound(instanceId)} data-turns={bound.turns}>
      <svg className="bound-chains-links" viewBox="0 0 100 140" preserveAspectRatio="none" aria-hidden="true">
        {CHAIN_PATHS.flatMap((path) => CHAIN_STROKES.map((stroke) => <path key={`${path}:${stroke}`} className={`bound-chains-${stroke}`} d={path} />))}
      </svg>
      <BadgeBubble note={bound.words} className="bound-chains-lock" title={bound.words}>
        <span aria-hidden="true">{formatNumber(bound.turns)}</span>
        <span className="bound-chains-sr">{bound.words}</span>
      </BadgeBubble>
    </span>
  );
}
