// The tavern's counter: its keeper, and the three things gold or a word does to the shop, each with its price on a coin.

import { useContext, type ReactElement, type ReactNode } from "react";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { Coin } from "../Coin.tsx";
import { goldWords } from "../gold.ts";
import { PuzzleTableContext } from "../store.ts";
import { bgTestid } from "../testids.ts";
import { useNote } from "./Note.tsx";
import { TavernIcon } from "./icons.tsx";
import { TavernKeeper } from "./TavernKeeper.tsx";
import { useShop } from "./table.ts";

type ControlProps = {
  testid: string;
  icon: "refresh" | "freeze" | "tierUp";
  name: string;
  /** What it does, under its name in the note. */
  words: string;
  price?: number | undefined;
  /** There is gold for it. */
  affordable?: boolean;
  pressed?: boolean;
  disabled?: boolean;
  children?: ReactNode;
  onPress: () => void;
};

function Control({ testid, icon, name, words, price, affordable = true, pressed, disabled = false, children, onPress }: ControlProps): ReactElement {
  const { ref, handlers, draw } = useNote<HTMLButtonElement>();
  const cost = price === undefined ? "" : goldWords(price);
  return (
    <>
      <button
        type="button"
        className="button-secondary bg-control"
        ref={ref}
        {...handlers}
        data-testid={testid}
        data-control={icon}
        data-poor={affordable ? undefined : "true"}
        aria-pressed={pressed}
        aria-label={cost === "" ? name : `${name}, ${cost}`}
        disabled={disabled}
        onClick={onPress}
      >
        <TavernIcon name={icon} />
        {children}
        {price !== undefined && <Coin amount={price} />}
      </button>
      {draw(
        <>
          <strong>{name}</strong>
          <span className="bg-note__line">{words}</span>
        </>,
      )}
    </>
  );
}

export function TavernBar(): ReactElement {
  useLocale();
  const { view, own, me, send } = useShop();
  const { refreshPrice, tierUpPrice, frozen } = own.shop;
  const tier = me?.tier ?? 1;
  const puzzle = useContext(PuzzleTableContext);
  const locked = puzzle?.locked === true;
  const dealtOut = puzzle !== null && puzzle.next === null;
  return (
    <div className="bg-counter">
      <Control
        testid={bgTestid.tierUp}
        icon="tierUp"
        name={tierUpPrice === undefined ? t("Top tier") : t("To tier {tier}", { tier: formatNumber(tier + 1) })}
        words={t("Raise your tavern's tier to see stronger cards. It gets cheaper each round you wait.")}
        price={tierUpPrice}
        affordable={tierUpPrice === undefined || own.gold >= tierUpPrice}
        disabled={tierUpPrice === undefined || locked}
        onPress={() => {
          send({ type: "tierUp", tier: tier + 1 });
        }}
      />
      <TavernKeeper tier={tier} />
      <div className="bg-counter__pair">
        <Control
          testid={bgTestid.refresh}
          icon="refresh"
          name={t("Refresh")}
          words={dealtOut ? t("This puzzle has no more shops to show.") : t("See new cards.")}
          price={refreshPrice}
          affordable={own.gold >= refreshPrice}
          disabled={dealtOut || locked}
          onPress={() => {
            send({ type: "refresh", round: view.round });
          }}
        />
        {puzzle === null && (
          <Control
            testid={bgTestid.freeze}
            icon="freeze"
            name={t("Freeze")}
            words={t("Keep for next round")}
            pressed={frozen}
            onPress={() => {
              send({ type: "freeze", on: !frozen });
            }}
          />
        )}
      </div>
    </div>
  );
}
