// The Marketplace (R1853000–R1853003, R2250002, R3047002, R7580003, SPEC §10.10): Stinkyscape's shop, open
// for the rest of the game once either player gains a Resource or Credits.
//
// A toggle opens a panel that draws `view.marketplace` and `legal` alone: the viewer's Credits and the
// offers rolled for them at the start of their turn. A Buffed offer is drawn as the view's `card`, the card
// its buy adds, its changed values marked as any tuned card's are, with a line for each Buff under its price
// (R7580003); no offer is Nerfed (R7580001). "Buy" is live exactly when `legal` lists that lot's `marketBuy`,
// and sends the listed body. Otherwise the button is greyed (`aria-disabled`, so a touch press reaches it),
// its tooltip the engine's reason; a press shows that reason in a line under it and sends nothing
// (R3768000, as a greyed Activate or Trade does), and the line goes with the next view or the panel's
// closing. Nothing sells here (R4410000): a Resource or Spice pays its Credits as it is played or
// discarded, its quote in braces on it in hand. Every number shown is the view's: nothing here prices,
// filters or refuses (CLAUDE.md rule 7). The view carries nothing while the Marketplace is closed, and
// then nothing is drawn. Escape and Back (R2127000) close the panel.
//
// R8190004: a lot the view marks `glitch` wears a Glitch hovering over its card, as a charm floats over a
// shop slot: its caption is Glitch's and its price the view's (0); the buy adds a Glitch, after which the
// next view draws the lot beneath plain. The hover bobs, still under reduced motion (index.css).
//
// The toggle is a button of the control bar (Board.tsx, #2645), which owns whether the panel is open.

import { useCallback, useId, useRef, useState, type ReactElement } from "react";

import type { ActionBody, CardDef, MarketOfferView, PlayerView } from "@jackioh/shared";

import { chineseName, drawnInChinese } from "../cards/chinese.ts";
import { CardFace, faceModel, upgradeLines, useInspectTrigger } from "../cards/index.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { BackLayer } from "../net/backLayers.ts";
import { useCardInfo } from "./catalog.ts";
import { GLITCH_DEF_ID } from "../wire/engineConfig.ts";
import { testid } from "./contract.ts";
import { liveFace } from "./faces.ts";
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

/** A card's name as the reader reads it (R711000): the Chinese table's for a Chinese reader. */
function readerName(defId: string, english: string, def: CardDef | undefined): string {
  return drawnInChinese(false) ? chineseName(defId, english, def) : english;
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
function Offer(props: {
  view: PlayerView;
  offer: MarketOfferView;
  listed: MarketBuy | undefined;
  onAction: (action: ActionBody) => void;
}) {
  useLocale();
  const { view, offer, listed } = props;
  // R3768000: the view a greyed "Buy" was pressed on. Only the press is kept, never the words: the reason
  // is read off the offer of the same view as the line draws, so the next view (a new object) drops the
  // line, as Board's end-turn confirm is dropped (B25) and Game's `notice.view === shown`.
  const [pressedOn, setPressedOn] = useState<PlayerView | null>(null);
  const radiant = offer.radiant === true;
  const info = useCardInfo(offer.defId, radiant);
  // R7580003: a Buffed offer's card as its buy adds it, the Buffs on it; any other offer's printed face.
  const face =
    offer.card === undefined
      ? faceModel({ defId: offer.defId, def: info.def, name: info.name, radiant, chinese: false, inPlay: {} })
      : liveFace(info, offer.card, { inHand: true });
  const glitched = offer.glitch === true;
  const glitch = useCardInfo(GLITCH_DEF_ID, false);
  const glitchFace = faceModel({ defId: GLITCH_DEF_ID, def: glitch.def, name: glitch.name, radiant: false, chinese: false, inPlay: {} });
  const name = glitched ? readerName(GLITCH_DEF_ID, glitch.name, glitch.def) : readerName(offer.defId, info.name, info.def);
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
      {glitched ? (
        <span className="market-glitch" data-testid={testid.marketGlitch(offer.offer)} aria-hidden="true">
          <CardFace face={glitchFace} layout="full" eagerArt />
        </span>
      ) : null}
      {inspect.overlay}
      <span className="market-caption">{name}</span>
      <span className="market-price">{t("{n} Credits", { n: formatNumber(offer.price) })}</span>
      <BuffLines offer={offer} />
      <span className="marketplace-left">{t("{left} left", { left: formatNumber(offer.left) })}</span>
      <button
        type="button"
        className="marketplace-deal"
        data-testid={testid.marketBuy(offer.offer)}
        data-legal={listed === undefined ? "false" : "true"}
        aria-disabled={listed === undefined ? "true" : undefined}
        title={listed === undefined && offer.reason !== undefined ? t(offer.reason) : undefined}
        aria-label={t("Buy {name} for {n} Credits", { name, n: formatNumber(offer.price) })}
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
      {listed === undefined && pressedOn === view && offer.reason !== undefined ? (
        <span className="marketplace-reason" data-testid={testid.marketReason(offer.offer)} role="status">
          {t(offer.reason)}
        </span>
      ) : null}
    </li>
  );
}

export default function Marketplace({ view, legal, onAction, open, onOpenChange }: MarketplaceProps): ReactElement | null {
  useLocale();
  const panelId = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLElement>(null);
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

  const buys = new Map<number, MarketBuy>();
  for (const body of legal) {
    if (body.type === "marketBuy") buys.set(body.offer, body);
  }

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
            <p className="marketplace-restock">{t("New offers at the start of each of your turns")}</p>
          </header>
          {market.offers.length === 0 ? (
            <p className="market-empty">{t("Nothing on offer")}</p>
          ) : (
            <ul className="marketplace-offers">
              {market.offers.map((offer) => (
                <Offer key={offer.offer} view={view} offer={offer} listed={buys.get(offer.offer)} onAction={onAction} />
              ))}
            </ul>
          )}
        </section>
      ) : null}
    </>
  );
}
