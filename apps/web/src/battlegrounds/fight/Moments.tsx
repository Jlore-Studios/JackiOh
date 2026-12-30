// The words over a Unit on whom the fight turns (#9952, R10354003): its Divine Shield, Reborn or Charge, what its stats
// changed by, what it did not take of a hit, and that it is back. A Trap and a Starship have the board's own large
// showings, which name them.

import { useState, type CSSProperties, type ReactElement } from "react";

import type { PlayerId } from "@jackioh/shared";

import { readerKeyword } from "../../cards/chinese.ts";
import { testid } from "../../game/contract.ts";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { Icon, type IconName } from "../../icons/Icon.tsx";
import type { Moment, MomentKind } from "./moments.ts";
import { useSpots } from "./useSpots.ts";

type Said = { icon: IconName; at: number; aside?: true; words: (moment: Moment) => string };

const signed = (amount: number): string => formatNumber(amount, { signDisplay: "exceptZero" });

function changeWords({ change }: Moment): string {
  const { attack, health } = change ?? { attack: 0, health: 0 };
  if (health === 0) return t("{attack} Attack", { attack: signed(attack) });
  return attack === 0 ? t("{health} Health", { health: signed(health) }) : `${signed(attack)}/${signed(health)}`;
}

/** In a step a Trap opens, the blow waits for what the Trap does. */
const BLOW_AFTER_TRAP = 0.55;
/** What is said, and when in its step it happens: a Charge before its blow, a Shield at the blow, a return after it. */
const SAID: Partial<Record<MomentKind, Said>> = {
  charge: { icon: "swords", at: 0, words: () => readerKeyword("Charge") },
  changed: { icon: "swords", at: 0.2, words: changeWords },
  shield: { icon: "shield", at: 0.3, words: () => readerKeyword("Divine Shield") },
  // Its own hit has the middle of the card.
  blocked: { icon: "shield", at: 0.3, aside: true, words: ({ amount = 0 }) => t("{amount} blocked", { amount: formatNumber(amount) }) },
  reborn: { icon: "undo", at: 0.45, words: () => readerKeyword("Reborn") },
  back: { icon: "undo", at: 0.1, aside: true, words: () => t("Back again") },
  freed: { icon: "undo", at: 0.1, aside: true, words: () => t("Out at full Health") },
};
/** How long the words stay, in the step's time. */
const STAYS = 0.6;

export function Moments({ moments, you, slot }: { moments: readonly Moment[]; you: PlayerId; slot: number }): ReactElement {
  useLocale();
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const said = moments.flatMap((moment) => {
    const { kind, by, zone } = moment;
    const told = SAID[kind];
    if (told === undefined) return [];
    const sprung = kind === "blocked" && moments.some((other) => other.kind === "trap");
    return [{ ...told, at: sprung ? BLOW_AFTER_TRAP : told.at, word: told.words(moment), kind, zone: `[data-testid="${testid.zone(by === you ? "you" : "opponent", zone.row, zone.lane)}"]` }];
  });
  const spots = useSpots(root, Object.fromEntries(said.map(({ zone }, index) => [String(index), zone])));
  return (
    <div ref={setRoot} className="bg-finale" aria-hidden="true">
      {said.map(({ word, icon, kind, at, aside }, index) => {
        const spot = spots.get(String(index));
        if (spot === undefined) return null;
        const style = { "--half": `${String([...word].length * 0.3 + 1.5)}em`, "--x": `${String(Math.round(spot.x))}px`, top: aside === true ? spot.y - spot.height / 2 : spot.y, "--moment-ms": `${String(Math.round(slot * STAYS))}ms`, "--moment-at": at / STAYS } as CSSProperties;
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
