// Another player's shop, to look at (R9939000): what the shop's own screen (`ShopScreen.tsx`) lays out, with nothing to
// press, drag or pick, and no alarm for a clock that is not the viewer's.

import { useContext, type CSSProperties, type ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { CardBack } from "../cards/CardBack.tsx";
import { readerComma } from "../cards/chinese.ts";
import { DEFAULT_CARD_COSMETICS } from "../cards/cosmetics.ts";
import { CardFace } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { TheirCopy } from "../cards/loadouts.ts";
import { watchedHandPlace, watchedZonePlace } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { usePhonePortrait } from "../game/phoneBar.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { Backdrop } from "./shop/Backdrop.tsx";
import { faceWords } from "./BgCard.tsx";
import { Coin } from "./Coin.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { Standings, seatName } from "./Standings.tsx";
import TableBadges from "./TableBadges.tsx";
import { TableFace } from "./TableFace.tsx";
import { TierStars } from "./TierStars.tsx";
import { bgFace } from "./face.ts";
import { SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import { useSeatLoadout } from "./wear.ts";
import "../game/board.css";
import "../game/table.css";
import "./shop/shop.css";
import "./shop/shopRow.css";
import "./shop/lanes.css";
import "./shop/handRow.css";

/** Read whole on a hover or a hold, as a final warband's card is. One that is not for sale wears its player's picks (R9962002). */
function WatchedCard({ card, table = false, sold = false }: { card: BgCardView; table?: boolean; sold?: boolean }): ReactElement {
  const locale = useLocale();
  const seat = useBattlegrounds().view.seat;
  const wear = useSeatLoadout(sold ? null : seat);
  const face = bgFace(card, locale);
  // #10444: beside the hidden face, never inside it, so the "+n" stays a tab stop (axe
  // `aria-hidden-focus`). It stays inside the card's own box (its positioning context); the card root
  // keeps `role="img"` and the plain marks stay hidden with the face.
  const portrait = usePhonePortrait();
  const badged = table && face !== null && portrait;
  const inspect = useInspectTrigger(face === null ? null : { key: `bg-watched-${String(card.uid)}`, face }, { touchSheet: true });
  const words = [face === null ? t("Trap") : faceWords(face), ...(sold ? [t("{amount} gold", { amount: formatNumber(card.gold) })] : [])];
  return (
    <TheirCopy loadout={wear}>
      <span
        className="bg-card"
        role="img"
        aria-label={words.join(readerComma())}
        data-testid={bgTestid.card(card.uid)}
        data-card={card.id}
        data-table={table ? (face?.type === "Unit" ? "unit" : "card") : undefined}
        {...inspect.handlers}
      >
        <span className="bg-card__face" aria-hidden="true">
          {face === null ? <CardBack back={wear.seat.cardBack} /> : table ? <TableFace card={card} face={face} sold={sold} /> : <CardFace face={face} />}
        </span>
        {badged && face !== null ? <TableBadges face={face} /> : null}
        {sold && (
          <span className="bg-price" aria-hidden="true">
            <Coin amount={card.gold} />
          </span>
        )}
      </span>
      {inspect.overlay}
    </TheirCopy>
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
              {card !== null && <WatchedCard card={card} table />}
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
  const { table } = useSeatLoadout(view.seat).seat;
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
  const { units, spell, backrow, closed, frozen } = own.shop;
  const wares = [spell, backrow].filter((card) => card !== null);
  const tier = view.seats[view.seat]?.tier ?? 1;
  const cell = (card: BgCardView, ware: boolean): ReactElement => (
    <div key={card.uid} className="bg-cell" data-ware={ware ? "true" : undefined}>
      <WatchedCard card={card} table sold />
    </div>
  );
  return (
    <div className="bg-screen" data-testid={bgTestid.screen}>
      <div className="bg-shop bg-shop--watched" data-testid={bgTestid.watchedShop}>
        <Backdrop seat={view.seat} />
        <Standings view={view} />
        <header className="bg-head">
          <PageTitle>{t("Round {round}", { round: formatNumber(view.round) })}</PageTitle>
          <ShopClock deadline={deadline} />
          <span className="bg-gold">
            <span className="bg-heard" data-testid={bgTestid.gold}>{t("{amount} gold", { amount: formatNumber(own.gold) })}</span>
            <span className="bg-gold__amount" aria-hidden="true">
              <Coin />
              {formatNumber(own.gold)}
            </span>
          </span>
          <span className="bg-watched-tier" data-testid={bgTestid.tier}>
            <span className="bg-heard">{t("Tier {tier}", { tier: formatNumber(tier) })}</span>
            <TierStars tier={tier} />
          </span>
        </header>
        <section
          className="bg-tavern"
          aria-label={t("Tavern")}
          data-testid={bgTestid.tavern}
          data-frozen={frozen ? "true" : undefined}
          style={{ "--bg-units": units.length, "--bg-wares": wares.length } as CSSProperties}
        >
          {units.map((card) => cell(card, false))}
          {wares.map((card) => cell(card, true))}
          {closed && units.length + wares.length === 0 && <p className="bg-empty">{t("The tavern is closed this round.")}</p>}
        </section>
        <div className="bg-lanes bg-mat" data-table={table === DEFAULT_CARD_COSMETICS.table ? undefined : table}>
          <Row on="units" cards={own.board} slots={own.board.length} />
          <Row on="backrow" cards={own.backrow} slots={own.slots} />
        </div>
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
