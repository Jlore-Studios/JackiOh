// The augment pick (R9260001): three options over the shop, each swapped once for another. It closes for a look at the
// board, which some of them depend on, and a button brings it back.

import type { ReactElement } from "react";

import type { BgOfferView } from "@jackioh/run";

import { Dialog } from "../game/Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { augmentText } from "./augmentText.ts";
import { AugmentIcon, augmentTierWord } from "./bgIcons.tsx";
import { bgContent } from "./content.ts";
import { useShop } from "./shop/table.ts";
import { bgTestid } from "./testids.ts";

export function AugmentPick({ offer, onClose }: { offer: BgOfferView; onClose: () => void }): ReactElement {
  useLocale();
  const { send, refused, view } = useShop();
  const { augments } = bgContent();
  return (
    <Dialog
      role="dialog"
      title={t("Pick an augment")}
      description={t("It lasts the whole game. You can swap each option once.")}
      onClose={onClose}
      closeTestid={bgTestid.augmentsClose}
      closeLabel={t("See the board")}
      actions={[]}
      testid={bgTestid.augments}
      className="bg-dialog"
    >
      <p className="bg-dialog__note" role="status">
        {refused !== null && t(refused.text)}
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
                  disabled={offer.swapped[index] === true}
                  aria-label={t("Swap {name}", { name })}
                  onClick={() => {
                    send({ type: "swapAugment", id });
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
                    send({ type: "pickAugment", id });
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
