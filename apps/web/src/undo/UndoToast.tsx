// R2119000: a held deletion's toast (`hold.ts`), a card of the one stack (R7325000): what went, Undo, and its ✕,
// which lets the deletion go at once. A status, so nothing takes the focus and Undo is reached by the keyboard; under
// Reduce motion (the media query or the settings switch) it appears, not slides in (`toast/Toast.tsx`). It waits for
// its window (`UNDO_WINDOW_MS`), which the hold keeps, not the toast.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { Toast } from "../toast/Toast.tsx";
import type { HeldDeletion } from "./hold.ts";

export const UNDO_TOAST = "undo-toast";
export const UNDO_TOAST_UNDO = "undo-toast-undo";
export const UNDO_TOAST_DISMISS = "undo-toast-dismiss";

export function UndoToast({
  held,
  onUndo,
  onSend,
}: {
  held: HeldDeletion | null;
  onUndo: () => void;
  /** The ✕: the held request goes now, and Undo with it. */
  onSend: () => void;
}): ReactElement | null {
  useLocale();
  if (held === null) return null;
  return (
    <Toast
      kind="undo"
      testid={UNDO_TOAST}
      title={held.words()}
      actions={
        <button type="button" className="button-primary" data-testid={UNDO_TOAST_UNDO} onClick={onUndo}>
          {t("Undo")}
        </button>
      }
      dismissTestid={UNDO_TOAST_DISMISS}
      onDismiss={onSend}
    />
  );
}
