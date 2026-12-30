// A hero portrait (issue §1, R641): `PortraitArt`'s oval (R1332), squashing and glinting as its menu or
// inspect view opens (R1331). Only health and Armor badge here (#4251): the Jade Counter and Credits ride
// the oval's top corners (`Hero.tsx`), R987's Luck and the Burn, Toxic and Woozy counters the tray.
// Presentation only: the `hero-<side>` element keeps the testid, the ClickTarget, every glow and shake.

import { useEffect, useRef, useState, type CSSProperties, type DOMAttributes, type ReactElement, type ReactNode } from "react";

import type { PortraitId } from "@jackioh/shared";

import type { HeroState } from "../battlegrounds/portraits/ink.ts";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PORTRAIT_REACT_MS } from "./config.ts";
import { PortraitArt } from "./PortraitArt.tsx";

/**
 * R1331: true for `PORTRAIT_REACT_MS` after `open` turns true, never under Reduce Motion. Not on
 * closing, a menu turning into the view, or one already open when the hook mounted.
 */
export function usePortraitReaction(open: boolean, reduced: boolean): boolean {
  const [reacting, setReacting] = useState(false);
  const wasOpen = useRef(open);
  useEffect(() => {
    const opened = open && !wasOpen.current;
    wasOpen.current = open;
    if (opened && !reduced) setReacting(true);
  }, [open, reduced]);
  useEffect(() => {
    if (!reacting) return undefined;
    const timer = window.setTimeout(() => setReacting(false), PORTRAIT_REACT_MS);
    return () => window.clearTimeout(timer);
  }, [reacting]);
  return reacting && !reduced;
}

export function HeroPortrait({
  portrait,
  art,
  health,
  armor,
  reacting,
  mood,
  press,
  children,
}: {
  portrait: PortraitId;
  /** Drawn in place of the portrait, which is then none of the seat's. */
  art?: ReactNode;
  /** The hero's true health; the badge draws it clamped to 0. */
  health: number;
  armor: number;
  reacting?: boolean;
  /** R10040002: a Mythic hero's face for the moment (`heroes/mood.ts`). */
  mood?: HeroState;
  /** R1449: the hold's pointer handlers, on the whole oval, since its badges sit over the open button. */
  press?: DOMAttributes<HTMLElement>;
  children?: ReactNode;
}): ReactElement {
  useLocale();
  return (
    <span
      className="hero-portrait"
      data-portrait={art === undefined ? portrait : undefined}
      data-reacting={reacting === true ? "true" : undefined}
      style={{ "--portrait-react": `${PORTRAIT_REACT_MS}ms` } as CSSProperties}
      {...press}
    >
      {art === undefined ? (
        <PortraitArt portrait={portrait} className="hero-portrait-art" budgeted mood={mood} />
      ) : (
        <span className="portrait-art hero-portrait-art" aria-hidden="true">
          {art}
        </span>
      )}
      {reacting === true && <span className="hero-portrait-glint" aria-hidden="true" />}
      {/* The badges sit on the art (issue §1): health lower right, armor lower left. */}
      <span className="hero-health" data-health={health} title={t("Health")}>
        {formatNumber(Math.max(0, health))}
      </span>
      {armor > 0 && (
        <span className="hero-armor" data-armor={armor} title={t("Hero armor")}>
          {formatNumber(armor)}
        </span>
      )}
      {children}
    </span>
  );
}
