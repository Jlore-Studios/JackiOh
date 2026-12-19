// The board's two Stay confirms in one place: one `alertdialog` with Stay first and one danger act
// last. Stay is the default (focus; Escape, Back (R2127000) or a click outside means the same),
// through `Dialog.tsx` (R3220000). It decides nothing (CLAUDE.md rule 7): each answer is its caller's.

import type { ReactElement } from "react";
import { Dialog } from "./Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";

export type StayConfirmProps = {
  testids: { dialog: string; stay: string; confirm: string };
  title: string;
  description?: string;
  confirmLabel: string;
  onStay(): void;
  onConfirm(): void;
};

export default function StayConfirm({
  testids, title, description, confirmLabel, onStay, onConfirm
}: StayConfirmProps): ReactElement {
  useLocale();
  return (
    <Dialog
      role="alertdialog"
      testid={testids.dialog}
      title={title}
      description={description}
      onClose={onStay}
      cancel={{ label: t("Stay"), kind: "primary", testid: testids.stay }}
      actions={[{ label: confirmLabel, kind: "danger", onClick: onConfirm, testid: testids.confirm }]}
    />
  );
}
