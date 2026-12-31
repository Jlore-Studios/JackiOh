// A find: one of its options goes to the hand, or is cast at once (R9255004). It can wait (R9260001), since a full hand refuses the pick until a card
// is played or sold, so it closes and a button brings it back.

import type { ReactElement } from "react";

import type { BgCardView, BgFindView } from "@jackioh/run";

import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, sentenceGap, t, useLocale } from "../i18n/i18n.ts";
import { BgCard, InspectCardButton } from "./BgCard.tsx";
import { bgFace } from "./face.ts";
import { ShopClock } from "./ShopClock.tsx";
import { useShop } from "./shop/table.ts";
import { bgTestid } from "./testids.ts";

/** What a small face leaves out: its tribes and its words. A screen reader has them with the card. */
function FindWords({ card }: { card: BgCardView }): ReactElement | null {
  const face = bgFace(card, useLocale());
  if (face === null) return null;
  const tribes = face.tagChips.map(({ full }) => full);
  return (
    <div className="bg-find__words" aria-hidden="true">
      {tribes.length > 0 && <p className="bg-find__tribes">{tribes.join(" · ")}</p>}
      <p>{face.text.full}</p>
    </div>
  );
}

export function FindPick({ finds, onClose }: { finds: readonly BgFindView[]; onClose: () => void }): ReactElement | null {
  useLocale();
  const { send, refused, deadline } = useShop();
  const [find] = finds;
  if (find === undefined) return null;
  const words = [
    find.to === "shop" ? t("The others go back to your shop.") : "",
    finds.length > 1 ? t("Picks after this one: {left}", { left: formatNumber(finds.length - 1) }) : "",
  ].filter((line) => line !== "");
  return (
    <Dialog
      role="dialog"
      header={<ShopClock deadline={deadline} />}
      title={find.to === "cast" ? t("Pick a card to cast now") : t("Pick a card for your hand")}
      description={words.length > 0 ? words.join(sentenceGap()) : undefined}
      onClose={onClose}
      closeTestid={bgTestid.findClose}
      closeLabel={t("See the board")}
      actions={[]}
      testid={bgTestid.find}
      className="bg-dialog"
    >
      <p className="bg-dialog__note" role="status">
        {refused !== null && t(refused.text)}
      </p>
      <ul className="bg-finds">
        {find.options.map((card) => (
          <li key={card.uid} className="bg-find">
            <div className="bg-cell">
              <BgCard
                card={card}
                drag={false}
                testId={bgTestid.findCard(card.uid)}
                onPick={() => {
                  send({ type: "pickFind", uid: card.uid });
                }}
              />
            </div>
            <FindWords card={card} />
            <InspectCardButton card={card} testId={bgTestid.findInspect(card.uid)} />
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
