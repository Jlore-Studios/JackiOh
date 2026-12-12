// "Leave this fight?": an Infinite Assault fight waits where it stood and resumes (R4582001). Stay is
// the default: focused, and Escape, Back (R2127000) or a click outside means stay. Leave makes the held
// move (R1754000). It decides nothing (rule 7). Copies ConfirmLeaveFight.tsx, through `Dialog.tsx` (R3220000).

import type { ReactElement } from "react";

import { Dialog } from "../../game/Dialog.tsx";
import { t } from "../../i18n/i18n.ts";
import { assaultFightTestid } from "./testids.ts";

export type ConfirmLeaveProps = {
  onStay(): void;
  onLeave(): void;
};

export default function ConfirmLeave({ onStay, onLeave }: ConfirmLeaveProps): ReactElement {
  return (
    <Dialog
      role="alertdialog"
      testid={assaultFightTestid.leaveDialog}
      title={t("Leave this fight?")}
      description={t("It waits here and picks up where you left it.")}
      onClose={onStay}
      cancel={{ label: t("Stay"), kind: "primary", testid: assaultFightTestid.leaveStay }}
      actions={[{ label: t("Leave"), kind: "danger", onClick: onLeave, testid: assaultFightTestid.leaveConfirm }]}
    />
  );
}
