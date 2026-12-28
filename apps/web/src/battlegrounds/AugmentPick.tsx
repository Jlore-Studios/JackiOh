// The augment pick (R9260001): three options over the shop, each swapped once for another. It comes before anything
// else in the shop, so nothing closes it but a pick.

import type { ReactElement } from "react";

import type { BgAugmentTier, BgOfferView } from "@jackioh/run";

import { Dialog } from "../game/Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { bgContent } from "./content.ts";
import { markOf } from "./shop/mark.ts";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

export function augmentTierWord(tier: BgAugmentTier): string {
  if (tier === "silver") return t("Silver");
  return tier === "gold" ? t("Gold") : t("Prismatic");
}

export function AugmentPick({ offer }: { offer: BgOfferView }): ReactElement {
  useLocale();
  const { act, refusal } = useBattlegrounds();
  const { augments } = bgContent();
  return (
    <Dialog
      role="dialog"
      owed
      title={t("Pick an augment")}
      description={t("It lasts the whole game. You can swap each option once.")}
      onClose={() => undefined}
      actions={[]}
      testid={bgTestid.augments}
      className="bg-dialog"
    >
      <p className="bg-dialog__note" role="status">
        {refusal !== null && t(refusal.text)}
      </p>
      <ul className="bg-augments">
        {offer.options.flatMap((id, index) => {
          const augment = augments[id];
          if (augment === undefined) return [];
          const name = t(augment.name);
          return [
            // By its place, so a swap changes the option under the pointer and keeps the focus there.
            <li key={index} className="bg-augment" data-tier={augment.tier}>
              <span className="bg-mark" data-tier={augment.tier} aria-hidden="true">
                {markOf(name)}
              </span>
              <p className="bg-augment__tier">{augmentTierWord(augment.tier)}</p>
              <h3>{name}</h3>
              <p className="bg-augment__text">{t(augment.text)}</p>
              <div className="bg-augment__buttons">
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={bgTestid.swap(id)}
                  disabled={offer.swapped[index] === true}
                  aria-label={t("Swap {name}", { name })}
                  onClick={() => {
                    act({ type: "swapAugment", id });
                  }}
                >
                  {offer.swapped[index] === true ? t("Swapped") : t("Swap")}
                </button>
                <button
                  type="button"
                  className="button-primary"
                  data-testid={bgTestid.augment(id)}
                  aria-label={t("Pick {name}", { name })}
                  onClick={() => {
                    act({ type: "pickAugment", id });
                  }}
                >
                  {t("Pick")}
                </button>
              </div>
            </li>,
          ];
        })}
      </ul>
    </Dialog>
  );
}
