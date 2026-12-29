// The shop: one table, top to bottom the tavern, the viewer's lanes and backrow, the hero and the hand, with everyone's
// standing down one side and what is said and pressed down the other. Everything is dragged or tapped, and both ask
// through `moves.ts`; the crate answers, a refusal in words. Each part is a component of `shop/`, on `shop/table.ts`.

import { useState, type ReactElement } from "react";

import { useLocale } from "../i18n/i18n.ts";
import { AugmentPick } from "./AugmentPick.tsx";
import BgDrag from "./BgDrag.tsx";
import { FindPick } from "./FindPick.tsx";
import { OwnHero } from "./OwnHero.tsx";
import { Standings } from "./Standings.tsx";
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
import { heldName, ShopContext, useShopTable } from "./shop/table.ts";
import "./shop/shop.css";

export function ShopScreen(): ReactElement {
  useLocale();
  const table = useShopTable();
  const { view, own, hero, drop, lift, hush } = table;
  const [heroOpen, setHeroOpen] = useState(false);
  /** The find the viewer stepped away from, by its first option. */
  const [waiting, setWaiting] = useState<number | null>(null);
  const [find] = own.finds;
  const findKey = find?.options[0]?.uid ?? null;
  const steppedAway = find !== undefined && waiting === findKey;

  return (
    <ShopContext.Provider value={table}>
      <ShopMotion view={view}>
        <Backdrop seat={view.seat} />
        <Standings view={view} />
        <ShopHead />
        <TavernBar />
        <ShopRow />
        <Lanes />
        <HeroSeat
          onOpen={() => {
            setHeroOpen(true);
          }}
        />
        <HandRow />
        <ShopBar
          onFind={
            steppedAway
              ? () => {
                  setWaiting(null);
                }
              : null
          }
        />
        <ReadyButton />
        <Purse />
      </ShopMotion>

      <BgDrag onDrop={drop} onLift={lift} nameOf={(what) => heldName(view, hero, what)} />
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
        <AugmentPick offer={own.offer} />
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
