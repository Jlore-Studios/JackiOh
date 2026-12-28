// The icon sheet (#9963, dev only): every augment and hero power icon at 24, 48 and 96 pixels with its
// name, so one look shows each tells apart from the rest. It stays for the next icon.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { augmentTierWord } from "./bgIcons.tsx";
import { AugmentIcon, HeroPowerIcon } from "./bgIcons.tsx";
import { bgContent } from "./content.ts";
import { bgTestid } from "./testids.ts";

const SIZES = [24, 48, 96] as const;

export default function IconSheet(): ReactElement {
  useLocale();
  const { augments, heroes } = bgContent();
  const tiers = ["silver", "gold", "prismatic"] as const;
  return (
    <div className="bg-iconsheet-page" data-testid={bgTestid.iconSheetPage}>
      <h1>{t("Augment icons")}</h1>
      {tiers.map((tier) => (
        <section key={tier}>
          <h2>{augmentTierWord(tier)}</h2>
          <div className="bg-iconsheet-page__row">
            {Object.values(augments)
              .filter((augment) => augment.tier === tier)
              .map((augment) => (
                <figure key={augment.id}>
                  {SIZES.map((px) => (
                    <AugmentIcon key={px} id={augment.id} px={px} />
                  ))}
                  <figcaption>
                    {t(augment.name)} · {augment.icon}
                  </figcaption>
                </figure>
              ))}
          </div>
        </section>
      ))}
      <section>
        <h1>{t("Hero power icons")}</h1>
        <div className="bg-iconsheet-page__row">
          {Object.values(heroes).map((hero) => (
            <figure key={hero.id}>
              {SIZES.map((px) => (
                <HeroPowerIcon key={px} hero={hero.id} px={px} />
              ))}
              <figcaption>
                {t(hero.power.name)} · {hero.power.icon}
              </figcaption>
            </figure>
          ))}
        </div>
      </section>
    </div>
  );
}
