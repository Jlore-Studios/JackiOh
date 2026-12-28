// The viewer's hero on the table: the portrait with its Health and Armor, the hero power beside it, and a mark for each
// augment. A press on the portrait opens all three in words.

import type { ReactElement } from "react";

import type { BgHero } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { augmentTierWord } from "../AugmentPick.tsx";
import { Coin } from "../Coin.tsx";
import { powerPrice } from "../HeroPick.tsx";
import { HeroPortrait } from "../HeroPortrait.tsx";
import { lastOf } from "../Standings.tsx";
import { bgContent } from "../content.ts";
import { entryName } from "../face.ts";
import { seatState } from "../heroState.ts";
import { powerMove } from "../moves.ts";
import { bgTestid } from "../testids.ts";
import { useNote } from "./Note.tsx";
import { markOf } from "./mark.ts";
import { POWER, useShop } from "./table.ts";
import "./heroSeat.css";

function Power({ hero }: { hero: BgHero }): ReactElement {
  const { view, own, aim, make } = useShop();
  const { ref, handlers, draw } = useNote<HTMLButtonElement>();
  const { price } = hero.power;
  const name = t(hero.power.name);
  const refused = own.powerRefusal;
  const ready = refused === undefined;
  return (
    <>
      <button
        type="button"
        className="button-secondary bg-power"
        ref={ref}
        {...handlers}
        data-testid={bgTestid.power}
        data-bg-drag={own.powerTargets !== undefined && ready ? POWER : undefined}
        data-spent={ready ? undefined : "true"}
        data-passive={price === undefined ? "true" : undefined}
        data-aiming={aim?.on === "power" ? "true" : undefined}
        onClick={() => {
          make(powerMove(view));
        }}
      >
        <span className="bg-heard">{`${name}, ${powerPrice(hero)}`}</span>
        <span className="bg-power__mark" aria-hidden="true">
          {markOf(name)}
        </span>
        {price !== undefined && <Coin amount={price} />}
      </button>
      {draw(
        <>
          <strong>{name}</strong>
          <span className="bg-note__dim">{powerPrice(hero)}</span>
          <span className="bg-note__line">{t(hero.power.text)}</span>
          {refused !== undefined && price !== undefined && <span className="bg-note__dim">{t(refused)}</span>}
        </>,
      )}
    </>
  );
}

function AugmentMark({ id }: { id: string }): ReactElement | null {
  const { ref, handlers, read, draw } = useNote<HTMLLIElement>();
  const augment = bgContent().augments[id];
  if (augment === undefined) return null;
  const name = t(augment.name);
  return (
    <li ref={ref} {...handlers} className="bg-mark" data-tier={augment.tier} onClick={read}>
      <span className="bg-heard">{name}</span>
      <span aria-hidden="true">{markOf(name)}</span>
      {draw(
        <>
          <strong>{name}</strong>
          <span className="bg-note__dim">{augmentTierWord(augment.tier)}</span>
          <span className="bg-note__line">{t(augment.text)}</span>
        </>,
      )}
    </li>
  );
}

export function HeroSeat({ onOpen }: { onOpen: () => void }): ReactElement {
  useLocale();
  const { view, own, me, hero } = useShop();
  const [health, armor] = [me?.health ?? 0, me?.armor ?? 0];
  const vitals = t("{health} Health, {armor} Armor", { health: formatNumber(health), armor: formatNumber(armor) });
  return (
    <div className="bg-seat">
      <button
        type="button"
        className="button-secondary bg-own"
        data-testid={bgTestid.heroInfo}
        onClick={onOpen}
      >
        <span className="bg-heard">{[t("Your hero"), hero === undefined ? "" : entryName(hero), vitals].filter((word) => word !== "").join(". ")}</span>
        <HeroPortrait hero={me?.hero} state={me === undefined ? "idle" : seatState(me, lastOf(view, me))} />
        {armor > 0 && (
          <span className="bg-own__armor" aria-hidden="true">
            {formatNumber(armor)}
          </span>
        )}
        <span className="bg-own__health" aria-hidden="true">
          {formatNumber(health)}
        </span>
      </button>
      {hero !== undefined && <Power hero={hero} />}
      {own.augments.length > 0 && (
        <ul className="bg-marks" aria-label={t("Augments")}>
          {own.augments.map((id, index) => (
            <AugmentMark key={`${id}-${String(index)}`} id={id} />
          ))}
        </ul>
      )}
    </div>
  );
}
