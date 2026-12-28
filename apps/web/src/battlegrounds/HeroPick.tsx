// The hero pick: one of the heroes offered, each with its power, its price and its Armor.

import type { ReactElement } from "react";

import type { BgHero } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { HeroPowerIcon } from "./bgIcons.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { ShopAlarm } from "./ShopAlarm.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { WayOut } from "./WayOut.tsx";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

/** What a hero power costs, in words: a price, or none for one that always holds. */
export function powerPrice(hero: BgHero): string {
  return hero.power.price === undefined ? t("Passive") : t("{amount} gold", { amount: formatNumber(hero.power.price) });
}

export function HeroPick(): ReactElement {
  useLocale();
  const { view, act, deadline, refusal } = useBattlegrounds();
  const { heroes } = bgContent();
  const picked = view.seats[view.seat]?.hero;
  return (
    <div className="bg-pick" data-testid={bgTestid.heroPick}>
      <header className="bg-pick__head">
        <PageTitle>{picked === undefined ? t("Pick your hero") : t("Waiting for the others")}</PageTitle>
        <ShopClock deadline={deadline} />
        {picked === undefined ? <ShopAlarm deadline={deadline} /> : null}
        <WayOut />
      </header>
      <p className="bg-pick__note" role="status">
        {refusal !== null && t(refusal.text)}
      </p>
      <ul className="bg-heroes">
        {view.own.heroOffer.flatMap((id) => {
          const hero = heroes[id];
          if (hero === undefined) return [];
          const name = entryName(hero);
          return [
            <li key={id} className="bg-hero" data-picked={picked === id ? "true" : undefined}>
              <HeroPortrait hero={id} moving />
              <h2>{name}</h2>
              <p className="bg-hero__armor">{t("{armor} Armor", { armor: formatNumber(hero.armor) })}</p>
              <HeroPowerIcon hero={id} size="lg" />
              <h3>{t(hero.power.name)}</h3>
              <p className="bg-hero__price">{powerPrice(hero)}</p>
              <p className="bg-hero__text">{t(hero.power.text)}</p>
              <button
                type="button"
                className="button-primary"
                data-testid={bgTestid.hero(id)}
                disabled={picked !== undefined}
                aria-label={t("Pick {name}", { name })}
                onClick={() => {
                  act({ type: "pickHero", id });
                }}
              >
                {t("Pick")}
              </button>
            </li>,
          ];
        })}
      </ul>
    </div>
  );
}
