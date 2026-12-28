// Another player's shop, to look at (R9939000): what the shop's own screen (`ShopScreen.tsx`) lays out, with nothing to
// press, drag or pick, and no alarm for a clock that is not the viewer's.

import { useContext, type ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { CardBack } from "../cards/CardBack.tsx";
import { readerComma } from "../cards/chinese.ts";
import { CardFace } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { watchedHandPlace, watchedZonePlace } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { faceWords } from "./BgCard.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { Standings, seatName } from "./Standings.tsx";
import { bgFace } from "./face.ts";
import { SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "../game/board.css";

/** Read whole on a hover or a hold, as a final warband's card is. */
function WatchedCard({ card, sold = false }: { card: BgCardView; sold?: boolean }): ReactElement {
  const locale = useLocale();
  const face = bgFace(card, locale);
  const inspect = useInspectTrigger(face === null ? null : { key: `bg-watched-${String(card.uid)}`, face }, { touchSheet: true });
  const words = [face === null ? t("Trap") : faceWords(face), ...(sold ? [t("{amount} gold", { amount: formatNumber(card.gold) })] : [])];
  return (
    <>
      <span className="bg-card" role="img" aria-label={words.join(readerComma())} data-testid={bgTestid.card(card.uid)} data-card={card.id} {...inspect.handlers}>
        <span className="bg-card__face" aria-hidden="true">
          {face === null ? <CardBack /> : <CardFace face={face} defaultLooks />}
        </span>
        {sold && (
          <span className="bg-price" aria-hidden="true">
            {formatNumber(card.gold)}
          </span>
        )}
      </span>
      {inspect.overlay}
    </>
  );
}

function Row({ on, cards, slots }: { on: "units" | "backrow"; cards: readonly (BgCardView | null)[]; slots: number }): ReactElement {
  return (
    <div className="bg-row" data-area={on}>
      {cards.map((card, index) => {
        const lane = index + 1;
        return (
          <div key={lane} className="bg-place">
            <div
              className={`zone zone-${on}${lane > slots ? " zone-locked" : ""}`}
              role="group"
              aria-label={watchedZonePlace(on, lane)}
              data-testid={bgTestid.zone(on, lane)}
              data-side="you"
              data-row={on}
              data-lane={lane}
              data-locked={lane > slots ? "true" : undefined}
            >
              {card !== null && <WatchedCard card={card} />}
            </div>
          </div>
        );
      })}
    </div>
  );
}

export function WatchedShop(): ReactElement {
  useLocale();
  const { view, deadline } = useBattlegrounds();
  const name = seatName(view, view.seat, useContext(SpectatorContext));
  const { own } = view;
  if (view.phase === "hero") {
    return (
      <div className="bg-screen" data-testid={bgTestid.screen}>
        <div className="bg-between" data-testid={bgTestid.watchedShop}>
          <Standings view={view} />
          <div className="bg-between__card">
            <PageTitle>{t("{name} is picking a hero", { name })}</PageTitle>
            <ShopClock deadline={deadline} />
          </div>
        </div>
      </div>
    );
  }
  const offered = [...own.shop.units, own.shop.spell, own.shop.backrow].filter((card) => card !== null);
  return (
    <div className="bg-screen" data-testid={bgTestid.screen}>
      <div className="bg-shop bg-shop--watched" data-testid={bgTestid.watchedShop} data-frozen={own.shop.frozen ? "true" : undefined}>
        <Standings view={view} />
        <header className="bg-head">
          <PageTitle>{t("Round {round}", { round: formatNumber(view.round) })}</PageTitle>
          <ShopClock deadline={deadline} />
          <span className="bg-gold" data-testid={bgTestid.gold}>
            {t("{amount} gold", { amount: formatNumber(own.gold) })}
          </span>
          <span className="bg-tier" data-testid={bgTestid.tier}>
            {t("Tier {tier}", { tier: formatNumber(view.seats[view.seat]?.tier ?? 1) })}
          </span>
        </header>
        <section className="bg-tavern" aria-label={t("Tavern")} data-testid={bgTestid.tavern}>
          {offered.map((card) => (
            <div key={card.uid} className="bg-cell">
              <WatchedCard card={card} sold />
            </div>
          ))}
          {own.shop.closed && offered.length === 0 && <p className="bg-empty">{t("The tavern is closed this round.")}</p>}
        </section>
        <Row on="units" cards={own.board} slots={own.board.length} />
        <Row on="backrow" cards={own.backrow} slots={own.slots} />
        <ul className="bg-hand" aria-label={watchedHandPlace(name)} data-testid={bgTestid.hand}>
          {own.hand.map((card) => (
            <li key={card.uid}>
              <WatchedCard card={card} />
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
