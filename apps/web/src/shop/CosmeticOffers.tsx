// R10042001, R10042002: what the Shop sells by name, under the pack in Featured: the featured cosmetics and the hero
// bundles. This holds their one read, `GET /api/shop`, and the purchase; `FeaturedCosmetics.tsx`, `Bundles.tsx` and
// `OfferDialog.tsx` draw them. THE SERVER DECIDES (CLAUDE.md rule 7): what is featured, every price, what is owned and
// every refusal. The read is never kept: it is made again after a purchase, when the page says what the account owns
// changed (`revision`), and when the featured items' time is up. What was bought plays as a pack's grants do.

import { useEffect, useState, type ReactElement } from "react";

import { cosmeticName } from "../cards/cosmeticNames.ts";
import { CosmeticPreview } from "../collection/CosmeticPreview.tsx";
import { markNewLevels } from "../collection/newLevels.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import { announceWallet, useWallet } from "../economy/wallet.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { buyBundle, buyFeatured, getShop, type BoughtCosmeticsResponse, type ShopResponse } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { orderGrantsRarestLast } from "../packs/packs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import Bundles, { BundlePieces, bundleName, ownedInFull } from "./Bundles.tsx";
import FeaturedCosmetics from "./FeaturedCosmetics.tsx";
import OfferDialog from "./OfferDialog.tsx";
import { OFFERS_REREAD_MIN_MS, OFFERS_RETRY_MS, offeredKindWords, rarityOf, shopTestid } from "./shop.ts";
import "./cosmetics-tokens.css";
import "./featured.css";

/** An answer, and when its featured items change on this device's clock. */
type Shown = { shop: ShopResponse; endsAt: number };

export default function CosmeticOffers({
  token,
  revision = 0,
  onBought,
}: {
  token: string;
  /** Counts the page's asks to read again: something else changed what the account owns. */
  revision?: number;
  onBought?: (bought: BoughtCosmeticsResponse) => void;
}): ReactElement {
  const [shown, setShown] = useState<Shown | null>(null);
  const [loadError, setLoadError] = useState<ReadFailure | null>(null);
  const [reading, setReading] = useState(true);
  const [reads, setReads] = useState(0);
  // When the next read is due by itself: the featured items' end, or a retry after a read that failed.
  const [dueAt, setDueAt] = useState<number | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  // The last refusal, held here: a cosmetic no longer featured takes its dialog with it, and the reason stays.
  const [error, setError] = useState<string | null>(null);
  const [grants, setGrants] = useState<GrantItem[]>([]);
  const wallet = useWallet(token);

  const readAgain = (): void => {
    setReading(true);
    setReads((before) => before + 1);
  };

  useEffect(() => {
    let canceled = false;
    getShop(token).then(
      (shop) => {
        if (canceled) return;
        const now = Date.now();
        setShown({ shop, endsAt: now + shop.endsInMs });
        setDueAt(now + Math.max(shop.endsInMs, OFFERS_REREAD_MIN_MS));
        setLoadError(null);
        setReading(false);
      },
      (cause: unknown) => {
        if (canceled) return;
        // Drawn only where no answer is: behind one, the read is tried again by itself.
        setLoadError(readFailureOf(cause));
        setDueAt(Date.now() + OFFERS_RETRY_MS);
        setReading(false);
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, revision, reads]);

  const answered = shown !== null;
  useEffect(() => {
    if (dueAt === null || !answered) return undefined;
    const timer = window.setTimeout(() => {
      setReads((before) => before + 1);
    }, Math.max(0, dueAt - Date.now()));
    return () => {
      window.clearTimeout(timer);
    };
  }, [dueAt, answered]);

  if (shown === null) {
    return loadError === null ? (
      <Skeleton variant="panel" label={t("Loading the featured cosmetics…")} testId={shopTestid.offersLoading} />
    ) : (
      <LoadFailed
        what={t("The featured cosmetics didn't load.")}
        failure={loadError}
        busy={reading}
        testId={shopTestid.offersLoadError}
        retryTestId={shopTestid.offersRetry}
        onRetry={readAgain}
      />
    );
  }

  const { shop, endsAt } = shown;
  const jlore = wallet ?? shop.jlore;
  const show = (id: string): void => {
    setError(null);
    setOpen(id);
  };
  const close = (): void => {
    setOpen(null);
  };
  const forgetError = (): void => {
    setError(null);
  };
  const purchase = async (send: () => Promise<BoughtCosmeticsResponse>): Promise<void> => {
    try {
      const bought = await send();
      announceWallet(bought.jlore);
      markNewLevels(
        token,
        bought.granted.map((id) => ({ id, cardId: null })),
      );
      onBought?.(bought);
      setGrants(
        orderGrantsRarestLast(
          bought.granted.map((cosmeticId) => ({ cosmeticId, cardId: null, rarity: rarityOf(cosmeticId) ?? "Epic", name: cosmeticName(cosmeticId) })),
        ),
      );
      close();
    } catch (cause) {
      setError(messageOf(cause));
    }
    // After a refusal too: it says that what is drawn here is out of date.
    readAgain();
  };

  const item = shop.featured.find(({ cosmeticId }) => cosmeticId === open);
  const bundle = shop.bundles.find(({ bundleId }) => bundleId === open);
  return (
    <>
      {error === null || item !== undefined || bundle !== undefined ? null : (
        <p className="notice" role="alert" data-testid={shopTestid.offerError}>
          {t(error)}
        </p>
      )}
      <FeaturedCosmetics items={shop.featured} endsAt={endsAt} onOpen={show} />
      <Bundles bundles={shop.bundles} onOpen={show} />
      {item === undefined ? null : (
        <OfferDialog
          key={item.cosmeticId}
          name={cosmeticName(item.cosmeticId)}
          description={`${offeredKindWords(item.cosmeticId)} · ${t(rarityOf(item.cosmeticId) ?? "Epic")}`}
          price={item.price}
          walletJlore={jlore}
          owned={item.owned}
          error={error}
          onAsk={forgetError}
          buy={() => purchase(() => buyFeatured(token, item.cosmeticId))}
          onClose={close}
        >
          <CosmeticPreview id={item.cosmeticId} />
        </OfferDialog>
      )}
      {bundle === undefined ? null : (
        <OfferDialog
          key={bundle.bundleId}
          name={bundleName(bundle)}
          description={t("A piece you own already comes off the price.")}
          price={bundle.price}
          walletJlore={jlore}
          owned={ownedInFull(bundle)}
          error={error}
          onAsk={forgetError}
          buy={() => purchase(() => buyBundle(token, bundle.bundleId))}
          onClose={close}
        >
          <BundlePieces bundle={bundle} />
        </OfferDialog>
      )}
      {grants.length === 0 ? null : (
        <GrantReveal
          items={grants}
          onDone={() => {
            setGrants([]);
          }}
        />
      )}
    </>
  );
}
