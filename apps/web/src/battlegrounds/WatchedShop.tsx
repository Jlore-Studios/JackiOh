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
import { HAND_EMPTY_TEXT, watchedHandPlace, watchedZonePlace } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { Backdrop } from "./shop/Backdrop.tsx";
import { faceWords } from "./BgCard.tsx";
import { Coin } from "./Coin.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { Standings, seatName } from "./Standings.tsx";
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
export function WatchedCard({ card, table = false, sold = false, testid = bgTestid.card(card.uid) }: { card: BgCardView; table?: boolean; sold?: boolean; testid?: string }): ReactElement {
  const locale = useLocale();
  const seat = useBattlegrounds().view.seat;
  const wear = useSeatLoadout(sold ? null : seat);
  const face = bgFace(card, locale);
  const inspect = useInspectTrigger(face === null ? null : { key: `bg-watched-${testid}`, face }, { touchSheet: true });
  const words = [face === null ? t("Trap") : faceWords(face), ...(sold ? [t("{amount} gold", { amount: formatNumber(card.gold) })] : [])];
  return (
    <TheirCopy loadout={wear}>
      <span
        className="bg-card"
        role="img"
        aria-label={words.join(readerComma())}
        data-testid={testid}
        data-card={card.id}
        data-table={table ? (face?.type === "Unit" ? "unit" : "card") : undefined}
        {...inspect.handlers}
      >
        <span className="bg-card__face" aria-hidden="true">
          {face === null ? <CardBack back={wear.seat.cardBack} /> : table ? <TableFace card={card} face={face} sold={sold} /> : <CardFace face={face} />}
        </span>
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
          {/* A phone stands the wares on a line of their own where the Units leave none beside them. */}
          {units.length > 0 && wares.length > 0 && <span className="bg-tavern__gap" data-break={units.length <= 4 ? "true" : undefined} />}
          {wares.map((card) => cell(card, true))}
          {units.length + wares.length === 0 && (
            <p className="bg-empty" data-closed={closed ? "true" : undefined}>
              {closed ? t("The tavern is closed this round.") : t("{name} bought everything here.", { name })}
            </p>
          )}
          {frozen && (
            <svg className="bg-frost" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
              <path d="M0 0H100V3L97 9L94 2L88 4L85 12L82 3L74 2L70 7L66 2L58 4L54 10L51 3L43 2L39 6L35 2L27 4L23 11L20 3L12 2L8 7L5 3L2 13L0 5Z" />
              <path d="M0 100H100V95L96 98L91 94L86 98L77 96L71 99L62 95L55 98L46 96L38 99L30 95L22 98L13 96L6 98L0 93Z" />
            </svg>
          )}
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
          {own.hand.length === 0 && (
            <>
              <li className="bg-hand-empty" data-testid={bgTestid.handEmpty} aria-hidden="true">
                {t(HAND_EMPTY_TEXT)}
              </li>
              <li className="bg-heard">{t("{name}'s hand is empty.", { name })}</li>
            </>
          )}
        </ul>
      </div>
    </div>
  );
}
