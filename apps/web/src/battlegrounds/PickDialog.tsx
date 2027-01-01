// The shell of the two picks over the shop: the phase clock, the store's last refusal, and a ✕ back to the board.

import type { ReactElement, ReactNode } from "react";

import { Dialog } from "../game/Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { ShopClock } from "./ShopClock.tsx";
import { useShop } from "./shop/table.ts";

export function PickDialog({
  title,
  description,
  testid,
  closeTestid,
  onClose,
  children,
}: {
  title: string;
  description: string | undefined;
  testid: string;
  closeTestid: string;
  onClose: () => void;
  children: ReactNode;
}): ReactElement {
  useLocale();
  const { refused, deadline } = useShop();
  return (
    <Dialog
      role="dialog"
      header={<ShopClock deadline={deadline} />}
      title={title}
      description={description}
      onClose={onClose}
      closeTestid={closeTestid}
      closeLabel={t("View the board")}
      actions={[]}
      testid={testid}
      className="bg-dialog"
    >
      <p className="bg-dialog__note" role="status">
        {refused !== null && t(refused.text)}
      </p>
      {children}
    </Dialog>
  );
}
