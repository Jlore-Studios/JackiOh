// The storefront's Featured hero (#5818, #5819, part of #5816): the newest set that ships, with its server price
// and a Buy that opens its `PackDetail` as a Shop tile does (R2378000: disabled while any spend of the tab is
// out). THE SERVER DECIDES (rule 7): the price comes from `GET /api/packs` and a refused buy shows the server's
// words. Its answer folds into the route (`onBought`), the wallet (`announceWallet`) and the kept packs the top
// bar's badge redraws from; any buy's answer (`bought`) gives the hero its wallet with no read (R3211000).

import { useEffect, useState, type ReactElement } from "react";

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
  type PacksResponse,
  type WalletResponse,
} from "../net/api.ts";
import { cachedRead } from "../net/readCache.ts";
import { useSpendOut } from "../net/spending.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import PackObject from "../packs/PackObject.tsx";
import { packName } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { newestShippedSet } from "../wire/catalog.ts";
import PackDetail from "./PackDetail.tsx";
import { shortfallOf, withBought } from "./shop.ts";

export const featuredHeroTestid = {
  hero: "storefront-featured",
  name: "storefront-featured-name",
  price: "storefront-featured-price",
  buy: (pack: string): string => `storefront-featured-buy-${pack}`,
  loadError: "storefront-featured-load-error",
  retry: "storefront-featured-retry",
  shortfall: "storefront-featured-shortfall",
} as const;

export default function FeaturedHero({
  token,
  bought,
  balance,
  onBought,
}: {
  token: string;
  bought?: BoughtPackResponse | null;
  /** The balance a cosmetic purchase of this page left (R10042000), which no card pack's answer says. */
  balance?: WalletResponse | null;
  onBought: (bought: BoughtPackResponse) => void;
}): ReactElement {
  const featured = newestShippedSet();
  // R2125000: a revisit starts on the answers the last visit kept and reads again behind them.
  const [info, setInfo] = useState<PacksResponse | null>(
    () => cachedRead<PacksResponse>(token, keptPaths.packs) ?? null,
  );
  const [wallet, setWallet] = useState<WalletResponse | null>(
    () => cachedRead<WalletResponse>(token, keptPaths.wallet) ?? null,
  );
  const [loadError, setLoadError] = useState<ReadFailure | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [reading, setReading] = useState(true);
  const [detail, setDetail] = useState(false);
  const spendOut = useSpendOut();

  useEffect(() => {
    let canceled = false;
    Promise.all([getPacks(token), getWallet(token)]).then(
      ([packs, balance]) => {
        if (!canceled) {
          setInfo(packs);
          setWallet(balance);
          setLoadError(null);
          setReading(false);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReading(false);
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
  }, [token, attempt]);

  // R3211000: the page's last buy (the grid's too) is shown with no read; folding it again changes nothing.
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

  // R3211000: the detail's answer folds into the wallet and the held packs; nothing reads again.
  const handleBought = (bought: BoughtPackResponse): void => {
    setWallet({ jlore: bought.jlore });
    setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
    announceWallet(bought.jlore);
    onBought(bought);
  };

  if (info === null || wallet === null) {
    return (
      <section className="storefront-hero" data-testid={featuredHeroTestid.hero}>
        {loadError === null ? (
          <Skeleton variant="rows" label={t("Loading the featured pack…")} />
        ) : (
          <LoadFailed
            what={t("The featured pack didn't load.")}
            failure={loadError}
            busy={reading}
            testId={featuredHeroTestid.loadError}
            retryTestId={featuredHeroTestid.retry}
            onRetry={() => {
              // Mark the read before asking for it, not in its effect: it starts at once.
              setReading(true);
              setAttempt((before) => before + 1);
            }}
          />
        )}
      </section>
    );
  }

  const short = shortfallOf(info.price, wallet.jlore);
  return (
    <section className="storefront-hero" data-testid={featuredHeroTestid.hero} aria-label={t("Featured pack")}>
      <PackObject pack={featured} size="hero" state={detail && spendOut ? "pressed" : "idle"} />
      <div className="storefront-hero__info">
        <p className="storefront-hero__name" data-testid={featuredHeroTestid.name}>
          {packName(featured)}
        </p>
        <p className="storefront-hero__price shop-plate" data-testid={featuredHeroTestid.price}>
          <JloreMark />
          {t("{price} Jlore", { price: formatNumber(info.price) })}
        </p>
        <div className="account-actions">
          <button
            type="button"
            className="spend-wait storefront-hero__buy"
            data-testid={featuredHeroTestid.buy(featured)}
            disabled={short > 0 || spendOut}
            aria-busy={spendOut && short === 0}
            onClick={() => {
              if (spendOut) return;
              setDetail(true);
            }}
          >
            {t("Buy")}
          </button>
        </div>
        {short > 0 ? (
          <p className="notice" data-testid={featuredHeroTestid.shortfall}>
            {t("Short by {shortfall} Jlore", { shortfall: formatNumber(short) })}
          </p>
        ) : null}
      </div>
      {detail ? (
        <PackDetail
          token={token}
          pack={featured}
          price={info.price}
          walletJlore={wallet.jlore}
          onBought={handleBought}
          onClose={() => {
            setDetail(false);
          }}
        />
      ) : null}
    </section>
  );
}
