// R10042001, R10042002: what a featured cosmetic's or a bundle's tile opens: it can be looked at and tried whole
// (`collection/CosmeticPreview.tsx`) before its Buy, which asks first (R2683000). The caller sends the purchase and
// says how it went; a refusal's words show here with nothing moved. One spend at a time (R2378000): while one is out
// a press sends nothing, so a double press buys once.

import { useRef, useState, type ReactElement, type ReactNode } from "react";

import JloreMark from "../economy/JloreMark.tsx";
import "../economy/spend.css";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import { useSheet } from "./PackDetail.tsx";
import { shopTestid, shortfallOf } from "./shop.ts";

export default function OfferDialog({
  name,
  description,
  price,
  walletJlore,
  owned,
  children,
  error,
  onAsk,
  buy,
  onClose,
}: {
  name: string;
  description: string;
  price: number;
  walletJlore: number;
  /** Owned, or a bundle owned in full: there is no Buy. */
  owned: boolean;
  children: ReactNode;
  /** The last purchase's refusal, in the server's words. */
  error: string | null;
  /** The question opens: an earlier refusal is over. */
  onAsk: () => void;
  /** Sends the purchase and settles once it is answered, either way. */
  buy: () => Promise<void>;
  onClose: () => void;
}): ReactElement {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const spendOut = useSpendOut();
  const sheet = useSheet();
  const buyRef = useRef<HTMLButtonElement | null>(null);
  const short = shortfallOf(price, walletJlore);

  const ask = (): void => {
    if (busy || spendOutNow()) return;
    onAsk();
    setAsking(true);
  };
  const cancel = (): void => {
    setAsking(false);
    buyRef.current?.focus();
  };
  // The spend is checked before the question closes, so a Confirm met by a spend out keeps the question.
  const confirm = (): void => {
    if (busy || spendOutNow()) return;
    setBusy(true);
    void buy().finally(() => {
      setBusy(false);
      setAsking(false);
    });
  };

  return (
    <>
      <Dialog role="dialog" testid={shopTestid.offerDetail} className="shop-offer-dialog" title={name} description={description} onClose={onClose} sheet={sheet} actions={[]}>
        {children}
        {owned ? (
          <p className="shop-offer__owned">{t("Owned")}</p>
        ) : (
          <>
            <p className="shop-detail__total shop-plate">
              <JloreMark />
              {t("{price} Jlore", { price: formatNumber(price) })}
            </p>
            {short > 0 ? (
              <p className="notice" data-testid={shopTestid.offerShortfall}>
                {t("Short by {shortfall} Jlore", { shortfall: formatNumber(short) })}
              </p>
            ) : null}
            <div className="account-actions">
              <button
                ref={buyRef}
                type="button"
                className="spend-wait"
                data-testid={shopTestid.offerBuy}
                disabled={short > 0 || busy || spendOut}
                aria-busy={spendOut && short === 0}
                onClick={ask}
              >
                {busy ? t("Buying…") : t("Buy")}
              </button>
            </div>
          </>
        )}
        {error === null ? null : (
          <p className="notice" role="alert" data-testid={shopTestid.offerError}>
            {t(error)}
          </p>
        )}
      </Dialog>
      {asking ? (
        <Dialog
          role="alertdialog"
          testid={shopTestid.offerAsk}
          title={t("Buy {name} for {price} Jlore?", { name, price: formatNumber(price) })}
          onClose={cancel}
          sheet={sheet}
          cancel={{ label: t("Cancel"), kind: "secondary", testid: shopTestid.offerCancel }}
          actions={[
            { label: t("Confirm"), kind: "primary", onClick: confirm, testid: shopTestid.offerConfirm, disabled: busy || spendOut, busy },
          ]}
        />
      ) : null}
    </>
  );
}
