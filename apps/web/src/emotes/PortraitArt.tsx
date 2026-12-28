// A portrait's art with its vivid layers (R1332) over the `CardArt` oval (R641), alike on the board's
// hero, the inspect view (R1330) and the deck builder's picker. Everything laid over the art is a pure
// function of the id (`portraitLook.ts`); `portrait.css` sets the colors, the idle and its stillness.
// R5389000: only a board hero (`budgeted`) claims its breath and motes on the shared loop budget, and
// holds them still past it. R5391000: the motes drift in a few groups, one animated layer each. R10040001: a hero
// drawn for the roster shows its own bust in the card's place, and R10040002: moves by its rarity.

import type { CSSProperties, ReactElement, ReactNode } from "react";

import type { PortraitId } from "@jackioh/shared";

import { BUST_SIDE, type HeroState } from "../battlegrounds/portraits/ink.ts";
import { CardArt } from "../cards/art/CardArt.tsx";
import { MOTION_LOOP_COSTS } from "../cards/constants.ts";
import { useLoopMotion } from "../cards/cosmetics.ts";
import { REST_LOOP_RANK } from "../cards/motionSlots.ts";
import { HERO_MOVE_MS, HERO_REACT_MS, PORTRAIT_BREATH_MS, PORTRAIT_MOTE_DRIFT_MS, PORTRAIT_MOTE_PHASES } from "./config.ts";
import { hasEntrance, HERO_BUSTS } from "./heroes/index.ts";
import { PORTRAIT_LOOKS, PORTRAIT_MOTES, portraitPhaseDelayMs, type PortraitLook, type PortraitMote } from "./portraitLook.ts";
import { portraitDefs } from "./portraits.ts";
import "./portrait.css";
import "./heroes/heroes.css";

/** R5389000: an idle's loops, its breathing light and its mote groups (R5391000). */
export const PORTRAIT_LOOPS = MOTION_LOOP_COSTS.portraitBreath + PORTRAIT_MOTE_PHASES;

export function PortraitArt({
  portrait,
  className,
  budgeted = false,
  still = false,
  mood = "idle",
}: {
  portrait: PortraitId;
  className?: string;
  /** R5389000: a board hero's portrait, whose idle takes the shared loop budget. */
  budgeted?: boolean;
  /** One of many in a list: its idle stands still, so a grid of heroes never runs dozens of loops. */
  still?: boolean;
  /** R10040002: the face the board gives a Mythic hero. */
  mood?: HeroState;
}): ReactElement {
  const moves = hasEntrance(portrait);
  const loops = PORTRAIT_LOOPS + (moves ? MOTION_LOOP_COSTS.portraitMove : 0);
  const moving = useLoopMotion(budgeted, REST_LOOP_RANK, loops, "portrait");
  const Bust = HERO_BUSTS[portrait];
  const { def } = portraitDefs()[portrait];
  return (
    <PortraitFrame
      id={portrait}
      look={PORTRAIT_LOOKS[portrait]}
      motes={PORTRAIT_MOTES[portrait]}
      className={className}
      motion={still ? "held" : budgeted ? (moving ? "on" : "held") : undefined}
    >
      {Bust === undefined ? (
        <CardArt defId={def.id} radiant={false} tags={def.tags} type={def.type} shape="oval" name={def.name} />
      ) : (
        <span
          className="hero-bust"
          data-move={moves ? portrait : undefined}
          data-mood={mood === "idle" ? undefined : mood}
          style={{ "--hero-move-ms": `${String(HERO_MOVE_MS)}ms`, "--hero-react-ms": `${String(HERO_REACT_MS)}ms` } as CSSProperties}
        >
          <svg viewBox={`0 0 ${String(BUST_SIDE)} ${String(BUST_SIDE)}`}>
            <Bust state={mood} />
          </svg>
        </span>
      )}
    </PortraitFrame>
  );
}

/** Any picture in the portraits' frame, under its light, breath, motes and rim: a card's oval, or a Battlegrounds hero's bust. */
export function PortraitFrame({
  id,
  look,
  motes,
  className,
  motion,
  children,
}: {
  id: string;
  look: PortraitLook;
  motes: readonly PortraitMote[];
  className?: string | undefined;
  /** R5389000: whether the idle plays; left out, it does. */
  motion?: "on" | "held" | undefined;
  children: ReactNode;
}): ReactElement {
  const style = {
    "--portrait-ground-1": look.ground[0],
    "--portrait-ground-2": look.ground[1],
    "--portrait-light": look.light,
    "--portrait-rim": look.rim,
    "--portrait-mote": look.mote,
    "--portrait-breath": `${PORTRAIT_BREATH_MS}ms`,
    "--portrait-drift": `${PORTRAIT_MOTE_DRIFT_MS}ms`,
  } as CSSProperties;
  return (
    <span
      className={className === undefined ? "portrait-art" : `portrait-art ${className}`}
      data-portrait-art={id}
      data-loop-motion={motion}
      aria-hidden="true"
      style={style}
    >
      {children}
      <span className="portrait-art-light" />
      <span className="portrait-art-breath" />
      <span className="portrait-art-motes">
        {Array.from({ length: PORTRAIT_MOTE_PHASES }, (_unused, phase) => phase).map((phase) => {
          const group = motes.filter((mote) => mote.phase === phase);
          if (group.length === 0) return null;
          return (
            <span
              key={phase}
              className="portrait-art-mote-group"
              style={{ "--mote-delay": `-${portraitPhaseDelayMs(phase)}ms` } as CSSProperties}
            >
              {group.map((mote) => (
                <span
                  // The motes are a fixed list per portrait, so the index is a stable key.
                  key={motes.indexOf(mote)}
                  className="portrait-art-mote"
                  style={
                    {
                      "--mote-x": `${mote.x}%`,
                      "--mote-y": `${mote.y}%`,
                      "--mote-size": `${mote.size}%`,
                    } as CSSProperties
                  }
                />
              ))}
            </span>
          );
        })}
      </span>
      <span className="portrait-art-rim" />
    </span>
  );
}
