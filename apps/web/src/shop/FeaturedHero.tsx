// The storefront's Featured hero (#5818, part of #5816): the newest set that ships, as a large
// `PackObject`, with its name, its server price and a Buy that takes one pack through the existing
// `buyPack`, exactly as the Shop shelf's Buy does (ONE SPEND AT A TIME, R2378000: while any spend of
// the tab is out the Buy waits, disabled). THE SERVER DECIDES (CLAUDE.md rule 7): the price comes
// from `GET /api/packs` and a refused buy shows the server's words. Its answer folds into the route
// (`onBought`), the wallet (`announceWallet`) and the kept packs, which the top bar's badge redraws
// from. Until part 3 lands, Buy goes straight through `buyPack`; part 3 points it at the pack's
// product detail.

import { useEffect, useState, type ReactElement } from "react";

import { announceWallet } from "../economy/wallet.ts";
import "../economy/spend.css";
import { t } from "../i18n/i18n.ts";
import {
  buyPack,
  getPacks,
  getWallet,
  keptPaths,
  type BoughtPackResponse,
  type PacksResponse,
  type WalletResponse,
} from "../net/api.ts";
import { cachedRead } from "../net/readCache.ts";
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import { messageOf } from "../net/errors.ts";
import PackObject from "../packs/PackObject.tsx";
import { packName } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { newestShippedSet } from "../wire/catalog.ts";
import { shortfallOf, withBought } from "./shop.ts";

export const featuredHeroTestid = {
  hero: "storefront-featured",
  name: "storefront-featured-name",
  price: "storefront-featured-price",
  buy: (pack: string): string => `storefront-featured-buy-${pack}`,
  loadError: "storefront-featured-load-error",
  retry: "storefront-featured-retry",
  error: "storefront-featured-error",
  shortfall: "storefront-featured-shortfall",
} as const;

export default function FeaturedHero({
  token,
  onBought,
}: {
  token: string;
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
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [reading, setReading] = useState(true);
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
  }, [token, attempt]);

  const buy = (): void => {
    if (busy || spendOutNow()) return;
    setBusy(true);
    setError(null);
    buyPack(token, featured).then(
      (bought) => {
        setWallet({ jlore: bought.jlore });
        setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
        announceWallet(bought.jlore);
        onBought(bought);
      },
      (cause: unknown) => {
        setError(messageOf(cause));
      },
    ).finally(() => {
      setBusy(false);
    });
  };

  if (info === null || wallet === null) {
    return (
      <section className="storefront-hero" data-testid={featuredHeroTestid.hero}>
        {loadError === null ? (
          <Skeleton variant="rows" label={t("Loading the featured pack…")} />
        ) : (
          <>
            <p className="notice" role="alert" data-testid={featuredHeroTestid.loadError}>
              {t(loadError)}
            </p>
            <div className="account-actions">
              <button
                type="button"
                data-testid={featuredHeroTestid.retry}
                disabled={reading}
                onClick={() => {
                  // The read below starts at once: mark it before asking for it, not in its effect.
                  setReading(true);
                  setAttempt((before) => before + 1);
                }}
              >
                {t("Try again")}
              </button>
            </div>
          </>
        )}
      </section>
    );
  }

  const short = shortfallOf(info.price, wallet.jlore);
  return (
    <section className="storefront-hero" data-testid={featuredHeroTestid.hero} aria-label={t("Featured pack")}>
      <PackObject pack={featured} size="hero" state={busy ? "pressed" : "idle"} />
      <div className="storefront-hero__info">
        <p className="storefront-hero__name" data-testid={featuredHeroTestid.name}>
          {packName(featured)}
        </p>
        <p className="storefront-hero__price" data-testid={featuredHeroTestid.price}>
          {t("{price} Jlore", { price: info.price })}
        </p>
        <div className="account-actions">
          <button
            type="button"
            className="spend-wait storefront-hero__buy"
            data-testid={featuredHeroTestid.buy(featured)}
            disabled={short > 0 || busy || spendOut}
            aria-busy={spendOut && short === 0}
            onClick={buy}
          >
            {busy ? t("Buying…") : t("Buy")}
          </button>
        </div>
        {short > 0 ? (
          <p className="notice" data-testid={featuredHeroTestid.shortfall}>
            {t("Short by {shortfall} Jlore", { shortfall: short })}
          </p>
        ) : null}
      </div>
      {error === null ? null : (
        <p className="notice" role="alert" data-testid={featuredHeroTestid.error}>
          {t(error)}
        </p>
      )}
    </section>
  );
}
