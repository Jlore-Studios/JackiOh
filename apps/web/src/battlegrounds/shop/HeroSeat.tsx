// The viewer's hero on the table: the portrait with its Health and Armor, the hero power beside it, and an icon for each
// augment. A press on the portrait opens all three in words.

import type { ReactElement } from "react";

import type { BgHero } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { HeroPortrait } from "../HeroPortrait.tsx";
import { lastOf } from "../Standings.tsx";
import { AugmentIcon, HeroPowerIcon, ownPowerShowing } from "../bgIcons.tsx";
import { entryName } from "../face.ts";
import { readHealth, seatState } from "../heroState.ts";
import { powerMove } from "../moves.ts";
import { bgTestid } from "../testids.ts";
import { POWER, useShop } from "./table.ts";
import "./heroSeat.css";

function Power({ hero }: { hero: BgHero }): ReactElement {
  const { view, own, aim, make } = useShop();
  const showing = ownPowerShowing(view);
  const left = showing?.usesLeft ?? null;
  const rounds = showing?.roundsLeft ?? 0;
  return (
    <HeroPowerIcon
      hero={hero.id}
      showing={showing ?? undefined}
      onUse={() => {
        make(powerMove(view));
      }}
      drag={own.powerTargets !== undefined && own.powerRefusal === undefined ? POWER : undefined}
      spent={own.powerRefusal !== undefined}
      aiming={aim?.on === "power"}
      testId={bgTestid.power}
    >
      {(rounds > 0 || left !== null) && (
        <span className="bg-power__left" aria-hidden="true">
          {rounds === 0
            ? t("{count} left", { count: formatNumber(left ?? 0) })
            : rounds === 1
              ? t("Next round")
              : t("Round {round}", { round: formatNumber(own.powerRound) })}
        </span>
      )}
    </HeroPowerIcon>
  );
}

export function HeroSeat({ onOpen }: { onOpen: () => void }): ReactElement {
  useLocale();
  const { view, own, me, hero } = useShop();
  const [health, armor] = [me?.health ?? 0, me?.armor ?? 0];
  const vitals = t("{health} Health, {armor} Armor", { health: readHealth(health), armor: formatNumber(armor) });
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
          {readHealth(health)}
        </span>
      </button>
      {hero !== undefined && <Power hero={hero} />}
      {own.augments.length > 0 && (
        <ul className="bg-marks" data-testid={bgTestid.heldAugments} aria-label={t("Augments")}>
          {own.augments.map((id, index) => (
            <li key={`${id}-${String(index)}`}>
              <AugmentIcon id={id} numbers={own.augmentNumbers} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
