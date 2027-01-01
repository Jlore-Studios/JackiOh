// Whom a puzzle's warband has to beat (§18.15): the hero with its Health, Armor, tier, power and augments, and the
// warband and backrow in their lanes, each card read whole on a hover or a hold.

import type { ReactElement } from "react";

import type { BgCardView, BgView } from "@jackioh/run";

import { heroPlace, zonePlace } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { TierStar } from "./TierStar.tsx";
import { WatchedCard } from "./WatchedShop.tsx";
import { AugmentIcon, HeroPowerIcon } from "./bgIcons.tsx";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { readHealth } from "./heroState.ts";
import type { BgRow } from "./moves.ts";
import { bgTestid } from "./testids.ts";

function Row({ on, cards }: { on: BgRow; cards: readonly (BgCardView | null)[] }): ReactElement {
  return (
    <div className="bg-enemy__row" data-area={on}>
      {cards.map((card, index) => {
        const lane = index + 1;
        const zone = bgTestid.puzzleEnemyZone(on, lane);
        return (
          <div key={lane} className="bg-place">
            <div className={`zone zone-${on}`} role="group" aria-label={zonePlace("opponent", on, lane)} data-testid={zone} data-row={on} data-lane={lane}>
              {card !== null && <WatchedCard card={card} table testid={`${zone}-card`} />}
            </div>
          </div>
        );
      })}
    </div>
  );
}

/** `view` is the enemy's own seat's. */
export function PuzzleEnemy({ view }: { view: BgView }): ReactElement {
  useLocale();
  const { own } = view;
  const seat = view.seats[view.seat];
  const hero = seat?.hero === undefined ? undefined : bgContent().heroes[seat.hero];
  return (
    <section className="bg-enemy" aria-label={heroPlace("opponent")} data-testid={bgTestid.puzzleEnemy}>
      <div className="bg-enemy__hero">
        <HeroPortrait hero={seat?.hero} />
        {seat !== undefined && (
          <p>
            {hero !== undefined && <strong>{entryName(hero)}</strong>}
            <span>{t("{health} Health, {armor} Armor", { health: readHealth(seat.health), armor: formatNumber(seat.armor) })}</span>
          </p>
        )}
        {seat !== undefined && (
          <span className="bg-enemy__tier">
            <span className="bg-heard">{t("Tier {tier}", { tier: formatNumber(seat.tier) })}</span>
            <span aria-hidden="true">
              <TierStar tier={seat.tier} className="bg-enemy__star" />
            </span>
          </span>
        )}
        {hero !== undefined && <HeroPowerIcon hero={hero.id} />}
        {own.augments.map((id, index) => (
          <AugmentIcon key={`${id}-${String(index)}`} id={id} numbers={own.augmentNumbers} />
        ))}
      </div>
      <Row on="units" cards={own.board} />
      <Row on="backrow" cards={own.backrow} />
    </section>
  );
}
