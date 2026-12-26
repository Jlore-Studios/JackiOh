// A find: one of its options goes to the hand. It can wait (R9260001), since a full hand refuses the pick until a card
// is played or sold, so it closes and a button brings it back.

import type { ReactElement } from "react";

import type { BgFindView } from "@jackioh/run";

import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { BgCard, InspectCardButton } from "./BgCard.tsx";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

export function FindPick({ finds, onClose }: { finds: readonly BgFindView[]; onClose: () => void }): ReactElement | null {
  useLocale();
  const { act, refusal } = useBattlegrounds();
  const [find] = finds;
  if (find === undefined) return null;
  return (
    <Dialog
      role="dialog"
      title={t("Pick a card for your hand")}
      description={finds.length > 1 ? t("Picks after this one: {left}", { left: formatNumber(finds.length - 1) }) : undefined}
      onClose={onClose}
      closeTestid={bgTestid.findClose}
      closeLabel={t("See the board")}
      actions={[]}
      testid={bgTestid.find}
      className="bg-dialog"
    >
      <p className="bg-dialog__note" role="status">
        {refusal !== null && t(refusal.text)}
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
                  act({ type: "pickFind", uid: card.uid });
                }}
              />
            </div>
            <InspectCardButton card={card} testId={bgTestid.findInspect(card.uid)} />
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
