// The Jlore shop (#1309, #1667, #5819, SPEC §14.1, §14.3): the wallet and one tile per shipped
// pack kind, each a `PackObject` with the server's price and the held count; tapping a tile opens
// the pack's product detail (`PackDetail`). THE SERVER DECIDES (CLAUDE.md rule 7): the price comes
// from `GET /api/packs` and the balance from `GET /api/wallet`.

import { useEffect, useState, type ReactElement } from "react";

import { announceWallet } from "../economy/wallet.ts";
import "../economy/spend.css";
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
import PackObject from "../packs/PackObject.tsx";
import { packName, withOpening } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import PackDetail from "./PackDetail.tsx";
import { shopPacks, shopTestid, withBought } from "./shop.ts";
import { messageOf } from "../net/errors.ts";
import "./pack-grid.css";
import "./shop.css";

/**
 * `revision` counts the page's asks to read again; `onChanged` hands the answer of a bought pack to
 * the page and the opening scene (R3211000); `bought` is the last pack the page bought, from this
 * grid or the Featured hero, whose wallet and count the grid takes with no read; and `opened` is the
 * last card pack the page opened, whose count the grid takes with no read.
 */
export default function Shop({
  token,
  revision = 0,
  bought,
  opened,
  onChanged,
}: {
  token: string;
  revision?: number;
  bought?: BoughtPackResponse | null;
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
  const [loadError, setLoadError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  // The read in flight is the one for this token, revision and attempt until it answers.
  const readKey = JSON.stringify([token, revision, attempt]);
  const [readDone, setReadDone] = useState<string | null>(null);
  const reading = readDone !== readKey;
  // The pack whose product detail stands open; none when the grid stands alone.
  const [selected, setSelected] = useState<string | null>(null);
  const spendOut = useSpendOut();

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
          // R2125000: a read that fails behind kept answers leaves them and says nothing; only a first visit says why.
          const keptInfo = cachedRead<PacksResponse>(token, keptPaths.packs);
          const keptWallet = cachedRead<WalletResponse>(token, keptPaths.wallet);
          if (keptInfo === undefined || keptWallet === undefined) {
            setLoadError(messageOf(cause));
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

  // R3211000: the page's last buy, the hero's as much as this grid's, holds the wallet and the count it left;
  // they are shown with no read, and folding this panel's own answer again changes nothing. React's
  // "adjust state while rendering" pattern, once per answer: one that lands before the mount is
  // already in the kept reads the state starts from.
  const [foldedBought, setFoldedBought] = useState(bought);
  if (bought !== foldedBought) {
    setFoldedBought(bought);
    if (bought !== undefined && bought !== null) {
      setWallet({ jlore: bought.jlore });
      setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
    }
  }

  // R3211000: an opening's answer holds the count it left; the grid shows it with no read.
  // Folded in during render, once per answer (the first render's included), as the bought fold does.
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
        <>
          <p className="notice" role="alert" data-testid={shopTestid.loadError}>
            {t(loadError)}
          </p>
          <div className="account-actions">
            <button
              type="button"
              data-testid={shopTestid.retry}
              disabled={reading}
              onClick={() => {
                setAttempt((before) => before + 1);
              }}
            >
              {t("Try again")}
            </button>
          </div>
        </>
      )}
      {info === null || wallet === null ? (
        loadError === null ? (
          <Skeleton variant="rows" label={t("Loading your shop…")} testId={shopTestid.loading} />
        ) : null
      ) : (
        <>
          <p className="shop-wallet" data-testid={shopTestid.wallet}>
            {t("{jlore} Jlore", { jlore: formatNumber(wallet.jlore) })}
          </p>
          <div className="shop-grid" data-testid={shopTestid.grid}>
            {shopPacks().map((pack) => {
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
                  <span className="shop-tile__price" data-testid={shopTestid.price(pack)}>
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
