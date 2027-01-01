// The shop: one table, top to bottom the tavern, the viewer's lanes and backrow, the hero and the hand, with everyone's
// standing down one side and what is said and pressed down the other. Everything is dragged or tapped, and both ask
// through `moves.ts`; the crate answers, a refusal in words. Each part is a component of `shop/`, on `shop/table.ts`.

import { useState, type ReactElement, type ReactNode } from "react";

import type { BgHero, BgView } from "@jackioh/run";

import { t, useLocale } from "../i18n/i18n.ts";
import { AugmentPick } from "./AugmentPick.tsx";
import BgDrag from "./BgDrag.tsx";
import { FindPick } from "./FindPick.tsx";
import { OwnHero } from "./OwnHero.tsx";
import { Standings } from "./Standings.tsx";
import { HeldCard } from "./BgCard.tsx";
import { entryName } from "./face.ts";
import { Backdrop } from "./shop/Backdrop.tsx";
import { HandRow } from "./shop/HandRow.tsx";
import { HeroSeat } from "./shop/HeroSeat.tsx";
import { Lanes } from "./shop/Lanes.tsx";
import { Purse } from "./shop/Purse.tsx";
import { ShopBar } from "./shop/ShopBar.tsx";
import { ReadyButton, ShopHead } from "./shop/ShopHead.tsx";
import { ShopRow } from "./shop/ShopRow.tsx";
import { TavernBar } from "./shop/TavernBar.tsx";
import { ShopMotion } from "./shop/motion.tsx";
import { carriedBy, heldRows, ShopContext, useShopTable } from "./shop/table.ts";
import { bgTestid } from "./testids.ts";
import "./shop/shop.css";

/** What a drag's ghost draws: the card as it lay, or the hero power's name. */
function ghostFace(view: BgView, hero: BgHero | undefined, what: string): ReactNode {
  const source = carriedBy(view, what);
  if (source === null) return null;
  if (source.on === "power") return <span className="bg-ghost__name">{t(hero?.power.name ?? "")}</span>;
  return <HeldCard card={source.card} table={source.on !== "hand"} own={source.on !== "shop"} />;
}

/** `onSubmit`: a puzzle's shop (§18.15), which ends with that press, and has no next round to freeze or be Ready for. */
export function ShopScreen({ onSubmit }: { onSubmit?: () => void }): ReactElement {
  useLocale();
  const table = useShopTable();
  const { view, own, hero, drop, lift, hush } = table;
  const [heroOpen, setHeroOpen] = useState(false);
  /** The find the viewer stepped away from, by its first option. */
  const [waiting, setWaiting] = useState<number | null>(null);
  const [find] = own.finds;
  const findKey = find?.options[0]?.uid ?? null;
  const steppedAway = find !== undefined && waiting === findKey;
  /** The round whose augments the viewer stepped away from. */
  const [offerWaits, setOfferWaits] = useState<number | null>(null);
  const offerAway = own.offer !== null && offerWaits === view.round;
  const reopen = (open: () => void) => () => {
    hush();
    open();
  };
  const openOffer = reopen(() => {
    setOfferWaits(null);
  });

  return (
    <ShopContext.Provider value={table}>
      <ShopMotion view={view}>
        <Backdrop seat={view.seat} />
        <Standings view={view} />
        <ShopHead titled={onSubmit === undefined} />
        <TavernBar freezes={onSubmit === undefined} />
        <ShopRow />
        <Lanes />
        <HeroSeat
          onOpen={() => {
            setHeroOpen(true);
          }}
        />
        <HandRow />
        <ShopBar
          onAugment={offerAway ? openOffer : null}
          onFind={
            steppedAway && own.offer === null
              ? reopen(() => {
                  setWaiting(null);
                })
              : null
          }
        />
        {onSubmit === undefined ? (
          <ReadyButton onOwed={offerAway ? openOffer : null} />
        ) : (
          <button type="button" className="button-primary bg-ready" data-testid={bgTestid.puzzleSubmit} onClick={onSubmit}>
            {t("Submit")}
          </button>
        )}
        <Purse />
      </ShopMotion>

      <BgDrag onDrop={drop} onLift={lift} ghostOf={(what) => ghostFace(view, hero, what)} rowsFor={(what) => heldRows(view, what)} />
      {heroOpen && hero !== undefined && (
        <OwnHero
          hero={hero}
          name={entryName(hero)}
          onClose={() => {
            setHeroOpen(false);
          }}
        />
      )}
      {own.offer !== null ? (
        !offerAway && (
          <AugmentPick
            offer={own.offer}
            onClose={() => {
              setOfferWaits(view.round);
              hush();
            }}
          />
        )
      ) : (
        find !== undefined &&
        !steppedAway && (
          <FindPick
            key={findKey}
            finds={own.finds}
            onClose={() => {
              setWaiting(findKey);
              hush();
            }}
          />
        )
      )}
    </ShopContext.Provider>
  );
}
