// The words over a Unit whose keyword turns the fight as it does (#9952): its Divine Shield, Reborn or Charge. A Trap and a
// Starship have the board's own large showings, which name them. R10317002: a card that acts as the fight starts says so,
// and a spark goes from it to each Unit it reaches.

import { useState, type CSSProperties, type ReactElement } from "react";

import type { PlayerId } from "@jackioh/shared";

import { readerKeyword } from "../../cards/chinese.ts";
import { testid } from "../../game/contract.ts";
import { t, useLocale } from "../../i18n/i18n.ts";
import { Icon, type IconName } from "../../icons/Icon.tsx";
import type { Moment, MomentKind } from "./moments.ts";
import { useSpots } from "./useSpots.ts";

/** What is said, and when in its step it happens: a Charge before its blow, a Shield at the blow, a return after it. */
const SAID: Partial<Record<MomentKind, { keyword?: string; icon: IconName; at: number }>> = {
  start: { icon: "spark", at: 0 },
  charge: { keyword: "Charge", icon: "swords", at: 0 },
  shield: { keyword: "Divine Shield", icon: "shield", at: 0.3 },
  reborn: { keyword: "Reborn", icon: "undo", at: 0.45 },
};
/** How long the words stay, in the step's time. */
const STAYS = 0.6;
/** How long a spark flies, in the step's time: what it brings is drawn within it. */
const FLIES = 0.22;

const zoneAt = (you: PlayerId, by: PlayerId, { row, lane }: Moment["zone"]): string => `[data-testid="${testid.zone(by === you ? "you" : "opponent", row, lane)}"]`;

export function Moments({ moments, you, slot }: { moments: readonly Moment[]; you: PlayerId; slot: number }): ReactElement {
  useLocale();
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const said = moments.flatMap(({ kind, by, zone, hits = [] }) => {
    const words = SAID[kind];
    return words === undefined ? [] : [{ ...words, kind, zone: zoneAt(you, by, zone), hits: hits.map((hit) => zoneAt(you, hit.by, hit.zone)) }];
  });
  const spots = useSpots(root, Object.fromEntries(said.flatMap(({ zone, hits }) => [zone, ...hits]).map((zone) => [zone, zone])));
  return (
    <div ref={setRoot} className="bg-finale" aria-hidden="true">
      {said.flatMap(({ zone, hits }, index) => {
        const from = spots.get(zone);
        return hits.map((hit) => {
          const to = spots.get(hit);
          if (from === undefined || to === undefined) return null;
          const style = { left: from.x, top: from.y, "--dx": `${String(Math.round(to.x - from.x))}px`, "--dy": `${String(Math.round(to.y - from.y))}px`, "--spark-ms": `${String(Math.round(slot * FLIES))}ms` } as CSSProperties;
          return <span key={`${String(index)}-${hit}`} className="bg-spark" data-from={zone} style={style} />;
        });
      })}
      {said.map(({ keyword, icon, kind, at, zone }, index) => {
        const spot = spots.get(zone);
        if (spot === undefined) return null;
        const word = keyword === undefined ? t("Start of combat") : readerKeyword(keyword);
        const style = { "--half": `${String([...word].length * 0.3 + 1.5)}em`, "--x": `${String(Math.round(spot.x))}px`, top: spot.y, "--moment-ms": `${String(Math.round(slot * STAYS))}ms`, "--moment-at": at / STAYS } as CSSProperties;
        return (
          <span key={index} className="bg-moment" data-kind={kind} style={style}>
            <Icon name={icon} size="sm" />
            {word}
          </span>
        );
      })}
    </div>
  );
}
