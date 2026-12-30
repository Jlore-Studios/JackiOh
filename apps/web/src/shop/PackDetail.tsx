// A pack's product detail (#5819, part of #5816, §14.3, §14.6): the default export is a card pack's, and
// `PackBuyDetail` any pack's, with the buy, the words and the Open now its caller gives (R10042000: the cosmetic
// pack's, `CosmeticPacks.tsx`). It holds a link to "Odds & pity" on `/purchases`, a
// quantity capped by `PACKS_BUY_MAX` and the wallet, and a Buy that asks first (R2683000's pattern). The
// quantity also shows as packs on a stage (R10188000): fixed places marked on or off in the number's own
// render, so the stylesheet moves them and nothing here times or queues a drop. THE
// SERVER DECIDES (rule 7): the price and the wallet are the caller's reads, and a refusal shows the server's
// words through `t()` (R711000) with nothing moved.
// ONE SPEND AT A TIME (R2378000): while any spend of the tab is out, a press sends nothing. `onBought` hands
// the answer to the caller (R3211000), which moves the wallet and the held counts.

import { useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactElement } from "react";

import { PACK_FLOOR_RARITY, PACK_SLOTS } from "@jackioh/server-config";

import { PHONE_SHEET_QUERY } from "../breakpoints.ts";
import { useReducedMotion } from "../economy/FillBar.tsx";
import JloreMark from "../economy/JloreMark.tsx";
import "../economy/spend.css";
import { Dialog } from "../game/Dialog.tsx";
import { queryList, subscribeTo } from "../game/mediaQuery.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { buyPack, type BoughtPackResponse } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { navigate, paths } from "../net/navigate.ts";
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import { openTray } from "../packs/HeldPacksTray.tsx";
import PackObject from "../packs/PackObject.tsx";
import { packName, packTestid } from "../packs/packs.ts";
import { followInApp } from "../routes/nav.tsx";
import { SHOP_FLY_MS, STAGE_PACKS_MAX, buyCap, clampCount, shopTestid, shortfallOf } from "./shop.ts";
import { shopPath } from "./storefront.ts";
import { storefrontTopBarTestid } from "./StorefrontTopBar.tsx";
import "./pack-grid.css";

const QUICK_PICKS: readonly number[] = [1, 5, 10];

/** R10188000: the places beside the front pack, the farther ones first so the nearer paint over them. */
const BESIDE_SLOTS: readonly number[] = Array.from({ length: STAGE_PACKS_MAX - 1 }, (_, index) => STAGE_PACKS_MAX - 1 - index);

function subscribeSheet(onChange: () => void): () => void {
  return subscribeTo(PHONE_SHEET_QUERY, onChange);
}

/** A host with no `matchMedia` (a test's jsdom) takes the dialog. */
function readSheet(): boolean {
  return queryList(PHONE_SHEET_QUERY)?.matches === true;
}

/** Whether a detail is a sheet rather than a dialog: on a phone. */
export function useSheet(): boolean {
  return useSyncExternalStore(subscribeSheet, readSheet, () => false);
}

/** A card pack's detail: its buy, and an Open now that leads to the held-packs tray. */
export default function PackDetail({
  token,
  pack,
  onClose,
  ...rest
}: {
  token: string;
  pack: string;
  price: number;
  walletJlore: number;
  /** The buy's answer, to fold into the wallet and the held packs (R3211000). */
  onBought: (bought: BoughtPackResponse) => void;
  onClose: () => void;
}): ReactElement {
  const openNow = (): void => {
    onClose();
    // The held-packs tray (#5820) lives in the Card Packs category, so a buy from the Featured hero
    // goes there first (a no-op already there); the tray brings the bought pack forward with its
    // Open button, and the focus follows to that Open, else the tray's entry, falling back to the
    // tile when no tray is mounted.
    navigate(shopPath("packs"), { replace: true });
    openTray(pack);
    focusFirstOf([packTestid.open(pack), packTestid.trayEntry, shopTestid.tile(pack)]);
  };
  return (
    <PackBuyDetail
      pack={pack}
      description={t("{slots} cards, at least one {floor} or better", {
        slots: formatNumber(PACK_SLOTS),
        floor: t(PACK_FLOOR_RARITY),
      })}
      oddsWords={t("Odds & pity")}
      flyTo={storefrontTopBarTestid.badge}
      buy={(count) => buyPack(token, pack, count)}
      onOpenNow={openNow}
      onClose={onClose}
      {...rest}
    />
  );
}

/** Once the closing dialog has given the focus back, moves it to the first of `testids` on the page. */
export function focusFirstOf(testids: readonly string[]): void {
  window.setTimeout(() => {
    for (const id of testids) {
      const target = document.querySelector(`[data-testid="${id}"]`);
      if (target instanceof HTMLElement) {
        target.focus();
        return;
      }
    }
  }, 0);
}

export function PackBuyDetail<Bought>({
  pack,
  description,
  oddsWords,
  price,
  walletJlore,
  flyTo,
  buy,
  onBought,
  onOpenNow,
  onClose,
}: {
  pack: string;
  /** What the pack holds, already translated. */
  description: string;
  /** The link to `/purchases`, already translated. */
  oddsWords: string;
  price: number;
  walletJlore: number;
  /** The testid of what a bought pack flies to. */
  flyTo: string;
  buy: (count: number) => Promise<Bought>;
  onBought: (bought: Bought) => void;
  /** Closes the detail and leads to where the pack is opened. */
  onOpenNow: () => void;
  onClose: () => void;
}): ReactElement {
  const cap = buyCap(walletJlore, price);
  // The wallet may cover less, so the detail sells the want pinned in the cap.
  const [wanted, setWanted] = useState(1);
  const qty = clampCount(wanted, cap);
  const [phase, setPhase] = useState<"detail" | "ask" | "bought">("detail");
  const [busy, setBusy] = useState(false);
  // The count the last Confirm sent: the answer lowers the wallet, and with it `qty`, before the
  // confirmation draws, so the confirmation names what was bought, not what the wallet now covers.
  const [boughtCount, setBoughtCount] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [flights, setFlights] = useState(0);
  const spendOut = useSpendOut();
  const reduced = useReducedMotion();
  const sheet = useSheet();
  // Cancel and Escape hand the focus back to Buy, wherever it has moved since.
  const buyRef = useRef<HTMLButtonElement | null>(null);
  const flyRef = useRef<HTMLSpanElement | null>(null);

  // #5816: the badge is measured when the copy mounts (the answer has just drawn it); with no badge the
  // stylesheet's own path up and to the right stands.
  useLayoutEffect(() => {
    const copy = flyRef.current;
    const badge = document.querySelector(`[data-testid="${flyTo}"]`);
    if (copy === null || !(badge instanceof HTMLElement)) return;
    const from = copy.getBoundingClientRect();
    const to = badge.getBoundingClientRect();
    copy.style.setProperty("--shop-fly-x", `${String(to.left + to.width / 2 - from.left)}px`);
    copy.style.setProperty("--shop-fly-y", `${String(to.top + to.height / 2 - from.top)}px`);
  }, [flights, flyTo]);

  const total = price * qty;
  const short = shortfallOf(total, walletJlore);

  const ask = (): void => {
    if (busy || spendOutNow()) return;
    setError(null);
    setPhase("ask");
  };

  const cancel = (): void => {
    setPhase("detail");
    buyRef.current?.focus();
  };

  // The spend is checked before the question closes, so a Confirm met by a spend out keeps the question.
  const confirm = (): void => {
    if (busy || spendOutNow()) return;
    setBusy(true);
    const count = qty;
    buy(count).then(
      (bought) => {
        setBoughtCount(count);
        setFlights((before) => before + 1);
        onBought(bought);
        setPhase("bought");
      },
      (cause: unknown) => {
        setError(messageOf(cause));
        setPhase("detail");
      },
    ).finally(() => {
      setBusy(false);
    });
  };

  return (
    <>
      <Dialog
        role="dialog"
        testid={shopTestid.detail}
        title={packName(pack)}
        description={description}
        onClose={onClose}
        sheet={sheet}
        actions={[]}
      >
        <div className="shop-stage" data-testid={shopTestid.stage} data-pack={pack} data-motion={reduced ? "reduce" : "full"}>
          {BESIDE_SLOTS.map((slot) => (
            // A screen reader meets the front pack alone; the quantity's <output> says the count.
            <span
              key={slot}
              className="shop-stage__slot"
              data-testid={shopTestid.stageSlot(slot)}
              data-slot={slot}
              data-on={slot < qty}
              aria-hidden="true"
            >
              <PackObject pack={pack} size="scene" />
            </span>
          ))}
          <div className="shop-detail__object">
            <PackObject pack={pack} size="scene" state={busy ? "pressed" : "idle"} testid={shopTestid.detailObject} />
            {flights === 0 || reduced ? null : (
              <span
                key={flights}
                ref={flyRef}
                className="shop-fly"
                aria-hidden="true"
                data-testid={shopTestid.fly(pack)}
                style={{ "--shop-fly-ms": `${String(SHOP_FLY_MS)}ms` } as CSSProperties}
              >
                <PackObject pack={pack} size="scene" />
              </span>
            )}
          </div>
        </div>
        <p className="shop-detail__odds">
          <a href={paths.purchases} data-testid={shopTestid.detailOdds} onClick={followInApp(paths.purchases)}>
            {oddsWords}
          </a>
        </p>
        <div className="shop-qty" role="group" aria-label={t("How many packs")}>
          <button
            type="button"
            className="shop-qty__step"
            data-testid={shopTestid.dec}
            aria-label={t("One fewer pack")}
            disabled={qty <= 1}
            onClick={() => {
              setWanted(clampCount(qty - 1, cap));
            }}
          >
            −
          </button>
          <output data-testid={shopTestid.qty}>{formatNumber(qty)}</output>
          <button
            type="button"
            className="shop-qty__step"
            data-testid={shopTestid.inc}
            aria-label={t("One more pack")}
            disabled={qty >= Math.max(cap, 1)}
            onClick={() => {
              setWanted(clampCount(qty + 1, cap));
            }}
          >
            +
          </button>
          {QUICK_PICKS.map((pick) => (
            <button
              key={pick}
              type="button"
              className="shop-qty__quick button-toggle"
              data-testid={shopTestid.quick(pick)}
              disabled={pick > cap}
              aria-pressed={qty === pick}
              onClick={() => {
                setWanted(clampCount(pick, cap));
              }}
            >
              {pick}
            </button>
          ))}
        </div>
        <p className="shop-detail__total shop-plate" data-testid={shopTestid.total}>
          <JloreMark />
          {t("{price} Jlore", { price: formatNumber(total) })}
        </p>
        {short > 0 ? (
          <p className="notice" data-testid={shopTestid.shortfall(pack)}>
            {t("Short by {shortfall} Jlore", { shortfall: formatNumber(short) })}
          </p>
        ) : null}
        <div className="account-actions">
          <button
            ref={buyRef}
            type="button"
            className="spend-wait"
            data-testid={shopTestid.buy(pack)}
            disabled={short > 0 || busy || spendOut}
            aria-busy={spendOut && short === 0}
            onClick={ask}
          >
            {busy ? t("Buying…") : t("Buy")}
          </button>
        </div>
        {error === null ? null : (
          <p className="notice" role="alert" data-testid={shopTestid.detailError}>
            {t(error)}
          </p>
        )}
      </Dialog>
      {phase === "ask" ? (
        <Dialog
          role="alertdialog"
          testid={shopTestid.ask}
          title={t("Buy {count} × {pack} for {total} Jlore?", {
            count: formatNumber(qty),
            pack: packName(pack),
            total: formatNumber(total),
          })}
          onClose={cancel}
          sheet={sheet}
          cancel={{ label: t("Cancel"), kind: "secondary", testid: shopTestid.cancel }}
          actions={[
            {
              label: t("Confirm"),
              kind: "primary",
              onClick: confirm,
              testid: shopTestid.confirm,
              disabled: busy || spendOut,
              busy,
            },
          ]}
        />
      ) : null}
      {phase === "bought" ? (
        <Dialog
          role="dialog"
          testid={shopTestid.bought}
          title={t("Bought!")}
          description={t("{count} × {pack} added to your unopened packs.", {
            count: formatNumber(boughtCount),
            pack: packName(pack),
          })}
          onClose={onClose}
          sheet={sheet}
          actions={[
            { label: t("Keep shopping"), kind: "secondary", onClick: onClose, testid: shopTestid.keepShopping },
            { label: t("Open now"), kind: "primary", onClick: onOpenNow, testid: shopTestid.openNow },
          ]}
        />
      ) : null}
    </>
  );
}
