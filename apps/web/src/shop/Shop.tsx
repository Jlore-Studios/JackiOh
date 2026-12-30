// The Jlore shop (#1309, #1667, #5819, §14.1, §14.3): the wallet and one tile per shipped pack kind,
// in a row per set family (R10187000); a tile opens its `PackDetail`. THE SERVER DECIDES (rule 7): price from `GET /api/packs`, balance from `GET /api/wallet`.

import { useEffect, useId, useState, type ReactElement } from "react";

import { GLOBAL_PACK_NAME } from "@jackioh/server-config";

import JloreMark from "../economy/JloreMark.tsx";
import { announceWallet } from "../economy/wallet.ts";
import "../economy/spend.css";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import {
  getPacks,
  getWallet,
  keptPaths,
  type BoughtPackResponse,
  type OpenedPackResponse,
  type PacksResponse,
  type WalletResponse,
} from "../net/api.ts";
import { cachedRead } from "../net/readCache.ts";
import { useSpendOut } from "../net/spending.ts";
import PackObject, { emblemOf } from "../packs/PackObject.tsx";
import { packName, withOpening } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import PackDetail from "./PackDetail.tsx";
import { packRows, shopTestid, withBought } from "./shop.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import "./pack-grid.css";
import "./shop.css";

/**
 * `revision` counts the page's asks to read again; `onChanged` hands a buy's answer to the page and the
 * opening scene (R3211000); `bought` (from this grid or the Featured hero) and `opened` are the page's last
 * buy and opening, whose counts the grid takes with no read.
 */
export default function Shop({
  token,
  revision = 0,
  bought,
  balance,
  opened,
  onChanged,
}: {
  token: string;
  revision?: number;
  bought?: BoughtPackResponse | null;
  /** The balance a cosmetic purchase of this page left (R10042000), which no card pack's answer says. */
  balance?: WalletResponse | null;
  opened?: OpenedPackResponse | null;
  onChanged?: (bought: BoughtPackResponse) => void;
}): ReactElement {
  // R2125000: a revisit starts on the answers the last visit kept and reads again behind them.
  const [info, setInfo] = useState<PacksResponse | null>(
    () => cachedRead<PacksResponse>(token, keptPaths.packs) ?? null,
  );
  const [wallet, setWallet] = useState<WalletResponse | null>(
    () => cachedRead<WalletResponse>(token, keptPaths.wallet) ?? null,
  );
  const [loadError, setLoadError] = useState<ReadFailure | null>(null);
  const [attempt, setAttempt] = useState(0);
  const readKey = JSON.stringify([token, revision, attempt]);
  const [readDone, setReadDone] = useState<string | null>(null);
  const reading = readDone !== readKey;
  const [selected, setSelected] = useState<string | null>(null);
  const spendOut = useSpendOut();
  const rowId = useId();

  useEffect(() => {
    let canceled = false;
    Promise.all([getPacks(token), getWallet(token)]).then(
      ([packs, balance]) => {
        if (!canceled) {
          setInfo(packs);
          setWallet(balance);
          setLoadError(null);
          setReadDone(readKey);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReadDone(readKey);
          // R2125000: a failed read behind kept answers leaves them silently; only a first visit says why.
          const keptInfo = cachedRead<PacksResponse>(token, keptPaths.packs);
          const keptWallet = cachedRead<WalletResponse>(token, keptPaths.wallet);
          if (keptInfo === undefined || keptWallet === undefined) {
            setLoadError(readFailureOf(cause));
          } else {
            setInfo(keptInfo);
            setWallet(keptWallet);
            setLoadError(null);
          }
        }
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, readKey]);

  // R3211000: the page's last buy (the hero's too) is shown with no read; folding it again changes nothing.
  // React's "adjust state while rendering", once per answer: one before the mount is in the kept reads.
  const [foldedBought, setFoldedBought] = useState(bought);
  if (bought !== foldedBought) {
    setFoldedBought(bought);
    if (bought !== undefined && bought !== null) {
      setWallet({ jlore: bought.jlore });
      setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
    }
  }

  const [foldedBalance, setFoldedBalance] = useState(balance);
  if (balance !== foldedBalance) {
    setFoldedBalance(balance);
    if (balance !== undefined && balance !== null) setWallet(balance);
  }

  // R3211000: an opening's count shows with no read, folded during render as the bought fold is.
  const [foldedOpened, setFoldedOpened] = useState(opened);
  if (opened !== foldedOpened) {
    setFoldedOpened(opened);
    if (opened !== undefined && opened !== null) {
      setInfo((before) => (before === null ? before : withOpening(before, opened)));
    }
  }

  // R3211000: the detail's answer folds into the wallet and the held counts; nothing reads again.
  const handleBought = (bought: BoughtPackResponse): void => {
    setWallet({ jlore: bought.jlore });
    setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
    announceWallet(bought.jlore);
    onChanged?.(bought);
  };

  return (
    <div className="form-card shop-panel" data-testid={shopTestid.panel}>
      <h2 className="shop-heading">{t("Jlore shop")}</h2>
      {loadError === null ? null : (
        <LoadFailed
          what={t("The card packs didn't load.")}
          failure={loadError}
          busy={reading}
          testId={shopTestid.loadError}
          retryTestId={shopTestid.retry}
          onRetry={() => {
            setAttempt((before) => before + 1);
          }}
        />
      )}
      {info === null || wallet === null ? (
        loadError === null ? (
          <Skeleton variant="rows" label={t("Loading your shop…")} testId={shopTestid.loading} />
        ) : null
      ) : (
        <>
          <p className="shop-wallet shop-plate" data-testid={shopTestid.wallet}>
            <JloreMark />
            {t("{jlore} Jlore", { jlore: formatNumber(wallet.jlore) })}
          </p>
          <div className="shop-rows" data-testid={shopTestid.grid}>
            {packRows().map(({ set, packs }, at) => (
              <div key={set} className="shop-row" role="group" aria-labelledby={`${rowId}-${String(at)}`} data-testid={shopTestid.row(set)}>
                <div className="shop-row__lead">
                  <img className="shop-row__mark" src={emblemOf(set)} alt="" aria-hidden="true" draggable={false} decoding="async" />
                  <h3 className="shop-row__name" id={`${rowId}-${String(at)}`}>
                    {set === GLOBAL_PACK_NAME ? t("All sets") : t(set)}
                  </h3>
                </div>
                <div className="shop-grid">
                  {packs.map((pack) => {
                    const held = info.unopened.find((entry) => entry.pack === pack)?.count ?? 0;
                    return (
                      <button
                        key={pack}
                        type="button"
                        className="shop-tile"
                        data-testid={shopTestid.tile(pack)}
                        onClick={() => {
                          setSelected(pack);
                        }}
                      >
                        <PackObject
                          pack={pack}
                          size="shelf"
                          state={selected === pack && spendOut ? "pressed" : "idle"}
                          testid={shopTestid.packObject(pack)}
                        />
                        <span className="shop-tile__name">{packName(pack)}</span>
                        <span className="shop-tile__price shop-plate" data-testid={shopTestid.price(pack)}>
                          <JloreMark />
                          {t("{price} Jlore", { price: formatNumber(info.price) })}
                        </span>
                        {held === 0 ? null : (
                          <span className="shop-tile__badge" data-testid={shopTestid.held(pack)}>
                            {t("{count} owned", { count: formatNumber(held) })}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
          {selected === null ? null : (
            <PackDetail
              token={token}
              pack={selected}
              price={info.price}
              walletJlore={wallet.jlore}
              onBought={handleBought}
              onClose={() => {
                setSelected(null);
              }}
            />
          )}
        </>
      )}
    </div>
  );
}
