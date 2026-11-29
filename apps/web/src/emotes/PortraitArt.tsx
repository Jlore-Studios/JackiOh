// A portrait's art with its vivid layers (R1332) over the `CardArt` oval (R641). The same element
// draws on the board's hero, in the hero's inspect view (R1330) and in the deck builder's picker, so a
// portrait looks alike wherever it is. Everything laid over the art is a pure function of the
// portrait's id (`portraitLook.ts`); `portrait.css` sets the colors, the idle and Reduce Motion's stillness.
// R5389000: a board hero's portrait (`budgeted`) claims its idle's breath and motes on the shared loop budget and holds
// them still past it; every other portrait (the inspect view, the deck builder, the collection) claims none.
// R5391000: the motes drift in a few groups, each group one animated layer, and a portrait claims those.

import type { CSSProperties, ReactElement } from "react";

import type { PortraitId } from "@jackioh/shared";

import { CardArt } from "../cards/art/CardArt.tsx";
import { MOTION_LOOP_COSTS } from "../cards/constants.ts";
import { useLoopMotion } from "../cards/cosmetics.ts";
import { REST_LOOP_RANK } from "../cards/motionSlots.ts";
import { PORTRAIT_BREATH_MS, PORTRAIT_MOTE_DRIFT_MS, PORTRAIT_MOTE_PHASES } from "./config.ts";
import { PORTRAIT_LOOKS, PORTRAIT_MOTES, portraitPhaseDelayMs } from "./portraitLook.ts";
import { portraitDefs } from "./portraits.ts";
import "./portrait.css";

/** R5389000: the looping animations a portrait's idle runs: its breathing light and its mote groups (R5391000). */
export const PORTRAIT_LOOPS = MOTION_LOOP_COSTS.portraitBreath + PORTRAIT_MOTE_PHASES;

export function PortraitArt({
  portrait,
  className,
  budgeted = false,
}: {
  portrait: PortraitId;
  className?: string;
  /** R5389000: a board hero's portrait, whose idle takes the shared loop budget. */
  budgeted?: boolean;
}): ReactElement {
  const moving = useLoopMotion(budgeted, REST_LOOP_RANK, PORTRAIT_LOOPS, "portrait");
  const { defId, def } = portraitDefs()[portrait];
  const look = PORTRAIT_LOOKS[portrait];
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
      data-portrait-art={portrait}
      data-loop-motion={budgeted ? (moving ? "on" : "held") : undefined}
      aria-hidden="true"
      style={style}
    >
      <CardArt
        defId={defId}
        radiant={false}
        tags={def.tags}
        type={def.type}
        shape="oval"
        name={def.name}
      />
      <span className="portrait-art-light" />
      <span className="portrait-art-breath" />
      <span className="portrait-art-motes">
        {Array.from({ length: PORTRAIT_MOTE_PHASES }, (_unused, phase) => phase).map((phase) => {
          const group = PORTRAIT_MOTES[portrait].filter((mote) => mote.phase === phase);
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
                  key={PORTRAIT_MOTES[portrait].indexOf(mote)}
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
