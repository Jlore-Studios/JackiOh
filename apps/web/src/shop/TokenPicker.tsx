// The token picker (#1309, SPEC §14.5): the bars, the next step and the held counts. R1953001, R2730000:
// a token is spent in the Collection, a cosmetic or card token from a locked item's fullscreen preview
// (collection/TokenOffer.tsx), so the shop keeps no pick or card browser and links there. THE SERVER
// DECIDES (CLAUDE.md rule 7): the bars, the next step and the held counts come from `GET /api/tokens`.

import { useEffect, useState, type ReactElement } from "react";

import FillBar from "../economy/FillBar.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { getTokens, keptPaths, type OpeningBarsAnswer, type TokenBarsResponse } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { cachedRead } from "../net/readCache.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { nextStepWords, shopTestid, withOpeningBars } from "./shop.ts";
import { messageOf } from "../net/errors.ts";
import "./cosmetics-tokens.css";

/** The cards' own ids (#5821); the bars, the next step and the held counts keep `shopTestid`'s. */
export const tokenPickerTestid = {
  card: "token-card-card",
  cosmetic: "token-cosmetic-card",
  cardSpend: "token-card-spend",
} as const;

/**
 * The panel. `revision` is how many times the page has asked it to read again (the held counts, which no
 * spend's answer carries); `opening` is the last opening's bars, whose points and sizes fold in with no read
 * (R3211000).
 */
export default function TokenPicker({
  token,
  revision = 0,
  opening,
}: {
  token: string;
  revision?: number;
  opening?: OpeningBarsAnswer | null;
}): ReactElement {
  // R2125000: a revisit starts on the answers the last visit kept and reads again behind them.
  const [bars, setBars] = useState<TokenBarsResponse | null>(
    () => cachedRead<TokenBarsResponse>(token, keptPaths.tokens) ?? null,
  );
  const [loadError, setLoadError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  // The read in flight is the one for this token, revision and attempt until it answers.
  const readKey = JSON.stringify([token, revision, attempt]);
  const [readDone, setReadDone] = useState<string | null>(null);
  const reading = readDone !== readKey;

  useEffect(() => {
    let canceled = false;
    getTokens(token).then(
      (barsAnswer) => {
        if (!canceled) {
          setBars(barsAnswer);
          setLoadError(null);
          setReadDone(readKey);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReadDone(readKey);
          // R2125000: a read that fails behind kept answers leaves them and says nothing; only a first visit says why.
          const keptBars = cachedRead<TokenBarsResponse>(token, keptPaths.tokens);
          if (keptBars === undefined) {
            setLoadError(messageOf(cause));
          } else {
            setBars(keptBars);
            setLoadError(null);
          }
        }
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, readKey]);

  // R3211000: an opening's bars hold the points and sizes they left; the panel shows them with no
  // read. Folded in during render, once per answer (the first render's included). When the marker
  // lands before the first read does, the answer folds into nothing, so the read's answer stands.
  const [foldedOpening, setFoldedOpening] = useState(opening);
  if (opening !== foldedOpening) {
    setFoldedOpening(opening);
    if (opening !== undefined && opening !== null) {
      setBars((before) => (before === null ? before : withOpeningBars(before, opening)));
    }
  }

  return (
    <div className="shop-section token-panel" data-testid={shopTestid.tokenPanel}>
      <h2 className="shop-heading">{t("Card and cosmetic tokens")}</h2>
      {loadError === null ? null : (
        <>
          <p className="notice" role="alert" data-testid={shopTestid.tokenLoadError}>
            {t(loadError)}
          </p>
          <div className="account-actions">
            <button
              type="button"
              data-testid={shopTestid.tokenRetry}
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
      {bars === null ? (
        loadError === null ? (
          <Skeleton variant="panel" label={t("Loading your tokens…")} testId={shopTestid.tokenLoading} />
        ) : null
      ) : (
        <TokenBody bars={bars} />
      )}
    </div>
  );
}

/**
 * #5821: the two bars as two cards, each with its own link to the Collection where its tokens are spent
 * (R1953001, R2730000); the shop keeps no picker.
 */
function TokenBody({ bars }: { bars: TokenBarsResponse }): ReactElement {
  return (
    <div className="token-cards">
      <section className="token-card" aria-labelledby="token-card-title" data-testid={tokenPickerTestid.card}>
        <h3 className="shop-subheading" id="token-card-title">
          {t("Card tokens")}
        </h3>
        <FillBar
          label={t("Card token bar")}
          size={bars.cardBar.size}
          value={bars.cardBar.points}
          testid={shopTestid.cardBar}
        />
        <p className="token-held" data-testid={shopTestid.heldCard}>
          {t("Card tokens held: {count}", { count: formatNumber(bars.tokens.card) })}
        </p>
        {bars.tokens.card < 1 ? (
          <p className="token-held" data-testid={shopTestid.cardHint}>
            {t("A full card token bar pays a card token.")}
          </p>
        ) : null}
        <a
          className="button-secondary token-card__spend"
          href={paths.collectionSection("cards")}
          data-testid={tokenPickerTestid.cardSpend}
          onClick={followInApp(paths.collectionSection("cards"))}
        >
          {t("Spend card tokens in the Collection")}
        </a>
      </section>

      <section className="token-card" aria-labelledby="token-cosmetic-title" data-testid={tokenPickerTestid.cosmetic}>
        <h3 className="shop-subheading" id="token-cosmetic-title">
          {t("Cosmetic tokens")}
        </h3>
        <FillBar
          label={t("Cosmetic token bar")}
          size={bars.cosmeticBar.size}
          value={bars.cosmeticBar.points}
          testid={shopTestid.cosmeticBar}
        />
        <p className="token-next" data-testid={shopTestid.nextStep}>
          {t("Next: {step}", { step: nextStepWords(bars.nextStep) })}
        </p>
        <p className="token-held" data-testid={shopTestid.heldRare}>
          {t("Rare tokens held: {count}", { count: formatNumber(bars.tokens.cosmeticRare) })}
        </p>
        <p className="token-held" data-testid={shopTestid.heldEpic}>
          {t("Epic tokens held: {count}", { count: formatNumber(bars.tokens.cosmeticEpic) })}
        </p>
        <p className="token-held" data-testid={shopTestid.heldLegendary}>
          {t("Legendary tokens held: {count}", { count: formatNumber(bars.tokens.cosmeticLegendary) })}
        </p>
        <a
          className="button-secondary token-card__spend"
          href={paths.collectionSection("cosmetics")}
          data-testid={shopTestid.cosmeticSpend}
          onClick={followInApp(paths.collectionSection("cosmetics"))}
        >
          {t("Spend cosmetic tokens in the Collection")}
        </a>
      </section>
    </div>
  );
}
