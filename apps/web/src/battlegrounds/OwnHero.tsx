// What the viewer's game stands on: the hero power's words, the augments picked, and what lasts all game.

import type { ReactElement } from "react";

import type { BgHero } from "@jackioh/run";

import { EmptyState } from "../empty/EmptyState.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { AugmentIcon, augmentTierWord, HeroPowerIcon } from "./bgIcons.tsx";
import { powerPrice } from "./HeroPick.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { augmentText } from "./augmentText.ts";
import { bgContent } from "./content.ts";
import { tribeWord } from "./face.ts";
import { useShop } from "./shop/table.ts";
import { bgTestid } from "./testids.ts";

export function OwnHero({ hero, name, onClose }: { hero: BgHero; name: string; onClose: () => void }): ReactElement {
  useLocale();
  const { view, deadline } = useShop();
  const { augments, augmentNumbers, standing, letters } = view.own;
  const content = bgContent();
  return (
    <Dialog
      role="dialog"
      header={<ShopClock deadline={deadline} />}
      title={name}
      onClose={onClose}
      actions={[]}
      testid={bgTestid.heroDialog}
      className="bg-dialog"
    >
      <section className="bg-owned">
        <h3>{t(hero.power.name)}</h3>
        <HeroPowerIcon hero={hero.id} size="lg" />
        <p className="bg-heard">{powerPrice(hero)}</p>
        <p>{t(hero.power.text)}</p>
        {letters !== "" && <p>{t("Letters so far: {letters}", { letters })}</p>}
      </section>
      <section className="bg-owned">
        <h3>{t("Augments")}</h3>
        {augments.length === 0 && <EmptyState text={t("You have no augments yet.")} testId={bgTestid.heroNoAugments} />}
        <ul>
          {augments.flatMap((id, index) => {
            const augment = content.augments[id];
            return augment === undefined
              ? []
              : [
                  <li key={index}>
                    <AugmentIcon id={id} px={44} numbers={augmentNumbers} />
                    <span>
                      <strong>{t(augment.name)}</strong> <span className="bg-heard">{augmentTierWord(augment.tier)}</span>
                      <p>{augmentText(augment, augmentNumbers)}</p>
                    </span>
                  </li>,
                ];
          })}
        </ul>
      </section>
      {standing.length > 0 && (
        <section className="bg-owned">
          <h3>{t("For the rest of the game")}</h3>
          <ul>
            {standing.map(({ tribe, attack, health }) => (
              <li key={tribe}>
                {t("Your {tribe} Units have +{attack}/+{health}.", {
                  tribe: tribeWord(tribe),
                  attack: formatNumber(attack),
                  health: formatNumber(health),
                })}
              </li>
            ))}
          </ul>
        </section>
      )}
    </Dialog>
  );
}
