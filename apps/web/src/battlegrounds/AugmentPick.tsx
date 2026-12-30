// The augment pick (R9260001): three options over the shop, each swapped once for another while the view says there
// is one (R9249008). It comes before anything else in the shop, so nothing closes it but a pick.

import type { ReactElement } from "react";

import type { BgOfferView } from "@jackioh/run";

import { Dialog } from "../game/Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { augmentText } from "./augmentText.ts";
import { AugmentIcon, augmentTierWord } from "./bgIcons.tsx";
import { bgContent } from "./content.ts";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

export function AugmentPick({ offer }: { offer: BgOfferView }): ReactElement {
  useLocale();
  const { act, refusal, view } = useBattlegrounds();
  const { augments } = bgContent();
  // An option not yet swapped that cannot be has nothing left to swap to, and then neither has any other.
  const exhausted = offer.options.some((_, index) => offer.swapped[index] === false && offer.swappable[index] === false);
  return (
    <Dialog
      role="dialog"
      owed
      title={t("Pick an augment")}
      description={
        exhausted
          ? t("There is no other augment left to swap to.")
          : t("It lasts the whole game. You can swap each option once.")
      }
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
              <AugmentIcon id={id} size="lg" numbers={view.own.augmentNumbers} />
              <p className="bg-heard">{augmentTierWord(augment.tier)}</p>
              <h3>{name}</h3>
              <p className="bg-augment__text">{augmentText(augment, view.own.augmentNumbers)}</p>
              <div className="bg-augment__buttons">
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={bgTestid.swap(id)}
                  disabled={offer.swappable[index] === false}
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
