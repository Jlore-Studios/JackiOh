// "Leave this fight?": the fight waits where it stood (R3476000). Staying is the default: Escape, Back
// (R2127000) or a click outside means stay. Leaving makes the held move (R1754000); it decides nothing
// (rule 7). Practice's question minus Save and leave (R2972000), through `Dialog.tsx` (R3220000).

import type { ReactElement } from "react";

import { Dialog } from "../../game/Dialog.tsx";
import { t } from "../../i18n/i18n.ts";
import { fightTestid } from "./testids.ts";

export type ConfirmLeaveFightProps = {
  onStay(): void;
  onLeave(): void;
};

export default function ConfirmLeaveFight({ onStay, onLeave }: ConfirmLeaveFightProps): ReactElement {
  return (
    <Dialog
      role="alertdialog"
      testid={fightTestid.leaveDialog}
      title={t("Leave this fight?")}
      description={t("It waits here and picks up where you left it.")}
      onClose={onStay}
      cancel={{ label: t("Stay"), kind: "primary", testid: fightTestid.leaveStay }}
      actions={[{ label: t("Leave"), kind: "danger", onClick: onLeave, testid: fightTestid.leaveConfirm }]}
    />
  );
}
