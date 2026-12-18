// "Concede this game?": what the board's Concede control opens, in every mode. A concede ends the game
// at once and cannot be taken back, so it asks first; only "Concede" sends it (the caller dispatches
// `{ type: "concede" }`). A costlier route passes its own body (a dungeon fight ends its run, R2972000).

import type { ReactElement } from "react";
import { testid } from "./contract.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import StayConfirm from "./StayConfirm.tsx";

export type ConfirmConcedeProps = { onConfirm(): void; onCancel(): void; body?: string };

export const CONCEDE_TITLE = "Concede this game?";
export const CONCEDE_BODY = "Your opponent wins and the game ends here.";

export default function ConfirmConcede({ onConfirm, onCancel, body }: ConfirmConcedeProps): ReactElement {
  useLocale();
  return (
    <StayConfirm
      testids={{ dialog: testid.concedeDialog, stay: testid.concedeCancel, confirm: testid.concedeConfirm }}
      title={t(CONCEDE_TITLE)}
      description={body ?? t(CONCEDE_BODY)}
      confirmLabel={t("Concede")}
      onStay={onCancel}
      onConfirm={onConfirm}
    />
  );
}
