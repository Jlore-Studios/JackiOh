// The Marketplace (R1853000–R1853003, R2250002, R3047002, R7580003, R10343017, SPEC §10.10): Stinkyscape's
// shop, open for the rest of the game once either player gains a Resource or Credits.
//
// A toggle opens a panel that draws `view.marketplace` and `legal` alone: the viewer's Credits and the
// offers stocked for them at the start of their turn, a page for each shop's contracts and one for the lots
// cards add, turned by "Cycle shops" when there is more than one. "Radiant mode" (R10343019) draws each
// contract Radiant at the view's `radiantPrice`, and its "Buy" is then the listed Radiant buy. A Buffed offer is drawn as the view's `card`, the card
// its buy adds, its changed values marked as any tuned card's are, with a line for each Buff under its price
// (R7580003); no offer is Nerfed (R7580001). "Buy" is live exactly when `legal` lists that lot's `marketBuy`,
// and sends the listed body. Otherwise the button is greyed (`aria-disabled`, so a touch press reaches it),
// its tooltip the engine's reason; a press shows that reason in a line above it and sends nothing
// (R3768000, as a greyed Activate or Trade does), and the line goes with the next view or the panel's
// closing. Nothing sells here (R4410000): a Resource or Spice pays its Credits as it is played or
// discarded, its quote in braces on it in hand. Every number shown is the view's: nothing here prices,
// filters or refuses (CLAUDE.md rule 7). The view carries nothing while the Marketplace is closed, and
// then nothing is drawn. Escape and Back (R2127000) close the panel.
//
// R8190004: a lot marked `glitch` wears a Glitch over its card, at the view's price (0).
//
// The toggle is a button of the control bar (Board.tsx, #2645), which owns whether the panel is open.

import { useCallback, useId, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody, MarketOfferView, PlayerView } from "@jackioh/shared";

import { readerNameOf } from "../cards/chinese.ts";
import { CardFace, upgradeLines, useInspectTrigger } from "../cards/index.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { BackLayer } from "../net/backLayers.ts";
import { useCardInfo } from "./catalog.ts";
import { GLITCH_DEF_ID } from "../wire/engineConfig.ts";
import { testid } from "./contract.ts";
import { faceModelIn, liveFace, sameFaceInfo, useFaceModel } from "./faces.ts";
import { MarketEmpty } from "./MarketEmpty.tsx";
import { useKept } from "./useKept.ts";
import "./market.css";

type MarketplaceProps = {
  view: PlayerView;
  legal: readonly ActionBody[];
  onAction: (action: ActionBody) => void;
  /** Whether the panel is open, which the board holds (#2645). */
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

type MarketBuy = Extract<ActionBody, { type: "marketBuy" }>;

/** What a page holds: one shop's contracts, or the lots of no shop (an Item, a lot a card added). */
type Page = MarketOfferView["shop"] | "other";

const pageOf = (offer: MarketOfferView): Page => offer.shop ?? "other";

/** R10343017: the pages in the view's order, the lots of no shop last. */
function pagesOf(offers: readonly MarketOfferView[]): Page[] {
  const pages = [...new Set(offers.map(pageOf))];
  return [...pages.filter((page) => page !== "other"), ...pages.filter((page) => page === "other")];
}

function pageName(page: Page): string {
  if (page === "stinkyscape") return t("Stinkyscape shop");
  return page === "vainglorious" ? t("Vainglorious shop") : t("Other offers");
}

/** The buy `legal` lists for the lot `offer`, Radiant or not. */
function listedBuy(legal: readonly ActionBody[], offer: number, radiant: boolean): MarketBuy | undefined {
  return legal.find(
    (body): body is MarketBuy => body.type === "marketBuy" && body.offer === offer && (body.radiant === true) === radiant,
  );
}

/**
 * R3047002, R7580003: a Buffed offer's Buffs, a line each in the order its buy lands them, in the face model's
 * words ("+1 Attack", "Damage 2 → 3"); nothing for an offer with none. No count is shown.
 */
function BuffLines(props: { offer: MarketOfferView }): ReactElement | null {
  useLocale();
  const { upgrades } = props.offer;
  if (upgrades === undefined || upgrades.length === 0) return null;
  return (
    <ul className="market-buffs" data-testid={testid.marketBuffs(props.offer.offer)} aria-label={t("Buffs")}>
      {upgradeLines(upgrades).map((line, at) => (
        <li key={at} className="market-buff">
          {line}
        </li>
      ))}
    </ul>
  );
}

/**
 * Like the night market's lot (MarketPrompt.tsx), the face opens the hover preview and, on a phone,
 * the long-press sheet, so a lot can be read before it is bought; "Buy" is its own button, so a greyed
 * one never stops the face from being read.
 */
/**
 * R8190004: the Glitch over a glitched lot, at the view's price. A child of its own so its face is
 * built only where the lot is glitched (#8678): a non-glitched offer crosses no glitch face.
 */
function GlitchFace({ offer }: { offer: number }) {
  const glitch = useCardInfo(GLITCH_DEF_ID, false);
  const face = useFaceModel({ defId: GLITCH_DEF_ID, def: glitch.def, name: glitch.name, radiant: false, chinese: false, inPlay: {} });
  return (
    <span className="market-glitch" data-testid={testid.marketGlitch(offer)} aria-hidden="true">
      <CardFace face={face} layout="full" eagerArt />
    </span>
  );
}

/**
 * #9906: the reason is drawn above its Buy, so where the shop is scrolled until only the Buy shows at its
 * top, the shop scrolls just far enough to show the line. Seen whole already, nothing scrolls.
 */
function showWhole(line: HTMLElement | null): void {
  line?.scrollIntoView?.({ block: "nearest" });
}

function Offer(props: {
  view: PlayerView;
  offer: MarketOfferView;
  legal: readonly ActionBody[];
  /** R10343019: Radiant mode, which a lot with no Radiant price leaves alone. */
  radiantMode: boolean;
  onAction: (action: ActionBody) => void;
}) {
  // A language change rebuilds the face, as CardFace's labels redraw (R711000).
  const locale = useLocale();
  const { view, offer } = props;
  const radiantPrice = props.radiantMode ? offer.radiantPrice : undefined;
  const radiantBuy = radiantPrice !== undefined;
  const listed = listedBuy(props.legal, offer.offer, radiantBuy);
  const price = radiantPrice ?? offer.price;
  const reason = radiantBuy ? offer.radiantReason : offer.reason;
  // R3768000: the view a greyed "Buy" was pressed on. Only the press is kept, never the words: the reason
  // is read off the offer of the same view as the line draws, so the next view (a new object) drops the
  // line, as Board's end-turn confirm is dropped (B25) and Game's `notice.view === shown`.
  const [pressedOn, setPressedOn] = useState<PlayerView | null>(null);
  const radiant = radiantBuy || offer.radiant === true;
  const info = useCardInfo(offer.defId, radiant);
  // #8678: the offer's face memoized on what it draws, as the prompt's options are (Prompt.tsx,
  // #4511): a re-render that leaves the offer unchanged builds no face. The memo takes exactly one
  // path — a Buffed offer's live card or any other offer's printed face — so the other path never
  // crosses. `info` is a fresh object per render, so it keeps one identity while its `def`/`name`
  // do not change, and `offer.card` keeps the view's own identity while the view does.
  const kept = useKept(info, sameFaceInfo);
  // R7580003: a Buffed offer's card as its buy adds it, the Buffs on it; any other offer's printed face.
  const face = useMemo(
    () =>
      offer.card === undefined
        ? faceModelIn({ defId: offer.defId, def: kept.def, name: kept.name, radiant, chinese: false, inPlay: {} }, locale)
        : liveFace(kept, offer.card, { inHand: true }, locale),
    [kept, offer.card, offer.defId, radiant, locale],
  );
  const glitched = offer.glitch === true;
  const glitch = useCardInfo(GLITCH_DEF_ID, false);
  const name = glitched ? readerNameOf(GLITCH_DEF_ID, glitch.name, glitch.def) : readerNameOf(offer.defId, info.name, info.def);
  // Lines of code is a hidden stat in matches.
  const inspect = useInspectTrigger({ key: `marketplace-offer-${String(offer.offer)}`, face }, { prefer: "above", showLoc: false });
  return (
    <li
      className="marketplace-offer"
      data-offer={offer.offer}
      data-fixed={offer.fixed === true ? "true" : undefined}
      data-glitch={glitched ? "true" : undefined}
    >
      <span className="marketplace-face" {...inspect.handlers}>
        <CardFace face={face} layout="full" eagerArt fetchPriority="high" />
      </span>
      {glitched ? <GlitchFace offer={offer.offer} /> : null}
      {inspect.overlay}
      <span className="market-caption">{name}</span>
      <span className="market-price">{t("{n} Credits", { n: formatNumber(price) })}</span>
      <BuffLines offer={offer} />
      <span className="marketplace-left">{t("{left} left", { left: formatNumber(offer.left) })}</span>
      <div className="marketplace-buy">
        <button
          type="button"
          className="marketplace-deal"
          data-testid={testid.marketBuy(offer.offer)}
          data-legal={listed === undefined ? "false" : "true"}
          aria-disabled={listed === undefined ? "true" : undefined}
          title={listed === undefined && reason !== undefined ? t(reason) : undefined}
          aria-label={t("Buy {name} for {n} Credits", { name, n: formatNumber(price) })}
          onClick={() => {
            if (listed === undefined) {
              setPressedOn(view);
              return;
            }
            props.onAction(listed);
          }}
        >
          {t("Buy")}
        </button>
        {listed === undefined && pressedOn === view && reason !== undefined ? (
          <span ref={showWhole} className="marketplace-reason" data-testid={testid.marketReason(offer.offer)} role="status">
            {t(reason)}
          </span>
        ) : null}
      </div>
    </li>
  );
}

export default function Marketplace({ view, legal, onAction, open, onOpenChange }: MarketplaceProps): ReactElement | null {
  useLocale();
  const panelId = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLElement>(null);
  const [radiantMode, setRadiantMode] = useState(false);
  // The page last turned to; a view without it shows its first.
  const [turned, setTurned] = useState<Page>("stinkyscape");
  // Escape and Back (R2127000) close the shop and give the focus back to its toggle, unless the
  // player put it elsewhere (a prompt drawn over the shop keeps it), as the portrait picker does (#1569).
  const close = useCallback((): void => {
    const focused = document.activeElement;
    const inside = focused === null || focused === document.body || panel.current?.contains(focused) === true;
    onOpenChange(false);
    if (inside) toggle.current?.focus({ preventScroll: true });
  }, [onOpenChange]);
  const market = view.marketplace;
  if (market === undefined) return null;

  const pages = pagesOf(market.offers);
  const at = Math.max(pages.indexOf(turned), 0);
  const page = pages[at];
  const shown = market.offers.filter((offer) => pageOf(offer) === page);
  const sellsRadiant = shown.some((offer) => offer.radiantPrice !== undefined);

  return (
    <>
      <button
        ref={toggle}
        type="button"
        className="marketplace-toggle"
        data-testid={testid.marketplace}
        aria-expanded={open}
        aria-controls={panelId}
        aria-label={t("Marketplace")}
        title={t("Marketplace")}
        onClick={() => {
          onOpenChange(!open);
        }}
      >
        <span className="marketplace-toggle-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" width="20" height="20" focusable="false">
            <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeWidth="2" />
            <circle cx="12" cy="12" r="4" fill="currentColor" />
          </svg>
        </span>
        <span className="marketplace-toggle-label">{t("Marketplace")}</span>
      </button>
      {open ? (
        <section
          ref={panel}
          className="marketplace-panel"
          id={panelId}
          data-testid={testid.marketplacePanel}
          aria-label={t("Marketplace")}
          onKeyDown={(event) => {
            if (event.key === "Escape") close();
          }}
        >
          <BackLayer onClose={close} />
          <header className="marketplace-header">
            <h2 className="market-title">{t("Marketplace")}</h2>
            {/* R1840005: the view's Credits are absent until first gained: none yet. */}
            <p className="market-purse" role="status">
              {t("{n} Credits", { n: formatNumber(view.you.marketCredits ?? 0) })}
            </p>
            <p className="marketplace-restock">{t("Restocks at the start of each of your turns")}</p>
            {pages.length > 1 && page !== undefined ? (
              <h3 className="marketplace-shop" data-testid={testid.marketShop} role="status">
                {pageName(page)}
              </h3>
            ) : null}
            {pages.length > 1 || sellsRadiant ? (
              <div className="marketplace-modes">
                {sellsRadiant ? (
                  <button
                    type="button"
                    className="marketplace-deal"
                    data-testid={testid.marketRadiant}
                    aria-pressed={radiantMode}
                    onClick={() => {
                      setRadiantMode(!radiantMode);
                    }}
                  >
                    {t("Radiant mode")}
                  </button>
                ) : null}
                {pages.length > 1 ? (
                  <button
                    type="button"
                    className="marketplace-deal"
                    data-testid={testid.marketCycle}
                    onClick={() => {
                      setTurned(pages[(at + 1) % pages.length]);
                    }}
                  >
                    {t("Cycle shops")}
                  </button>
                ) : null}
              </div>
            ) : null}
          </header>
          {market.offers.length === 0 ? (
            <MarketEmpty text={t("Marketplace empty")} />
          ) : (
            <ul className="marketplace-offers">
              {shown.map((offer) => (
                <Offer key={offer.offer} view={view} offer={offer} legal={legal} radiantMode={radiantMode} onAction={onAction} />
              ))}
            </ul>
          )}
        </section>
      ) : null}
    </>
  );
}
