// The words over a Unit whose keyword turns the fight as it does (#9952): its Divine Shield, Reborn or Charge. A Trap and a
// Starship have the board's own large showings, which name them.

import { useState, type CSSProperties, type ReactElement } from "react";

import type { PlayerId } from "@jackioh/shared";

import { readerKeyword } from "../../cards/chinese.ts";
import { testid } from "../../game/contract.ts";
import { useLocale } from "../../i18n/i18n.ts";
import { Icon, type IconName } from "../../icons/Icon.tsx";
import type { Moment, MomentKind } from "./moments.ts";
import { useSpots } from "./useSpots.ts";

/** What is said, and when in its step it happens: a Charge before its blow, a Shield at the blow, a return after it. */
const SAID: Partial<Record<MomentKind, { keyword: string; icon: IconName; at: number }>> = {
  charge: { keyword: "Charge", icon: "swords", at: 0 },
  shield: { keyword: "Divine Shield", icon: "shield", at: 0.3 },
  reborn: { keyword: "Reborn", icon: "undo", at: 0.45 },
};
/** How long the words stay, in the step's time. */
const STAYS = 0.6;

export function Moments({ moments, you, slot }: { moments: readonly Moment[]; you: PlayerId; slot: number }): ReactElement {
  useLocale();
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const said = moments.flatMap(({ kind, by, zone }) => {
    const words = SAID[kind];
    return words === undefined ? [] : [{ ...words, kind, zone: `[data-testid="${testid.zone(by === you ? "you" : "opponent", zone.row, zone.lane)}"]` }];
  });
  const spots = useSpots(root, Object.fromEntries(said.map(({ zone }, index) => [String(index), zone])));
  return (
    <div ref={setRoot} className="bg-finale" aria-hidden="true">
      {said.map(({ keyword, icon, kind, at }, index) => {
        const spot = spots.get(String(index));
        if (spot === undefined) return null;
        const word = readerKeyword(keyword);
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
