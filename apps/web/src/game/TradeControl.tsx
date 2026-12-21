// The Trade control (R1838000, SPEC §10.10): the Duos pass control borrowed for a Tradable hand card.
//
// Pointing at one of the viewer's own hand cards puts a small bar above it, as the Duos card bar does
// (`duos/CardActions.tsx`, the same `game/cardBar.ts` underneath). It is offered only on a card
// `legal` lists a `trade` for, or whose view carries a `tradeReason`; it is live exactly when `legal`
// lists that card's `trade`, and otherwise greyed (`aria-disabled`, still focusable), the engine's reason its
// tooltip and its accessible description, and a press reports that reason (R3768000) and sends nothing
// (CLAUDE.md rule 7: no keyword, cost or count is read here to decide anything). On a Duos board the
// Trade button rides the card bar beside the pass control instead, and Game's own bar is off (`tradeBar`);
// its press shows the reason in a line in that bar (R8539000).
//
// R8377000: with drag to play on, neither bar offers Trade: a Tradable card is Traded by dragging it onto
// the viewer's own Deck (R5705000), as a Disenchant card is dragged onto the graveyard (R7760023). The
// control stays only with drag to play off, the one way to Trade without a drag.
//
// R8538000: the same bar carries "Disenchant" on a hand card `legal` lists a `disenchant` for, or whose view
// carries a `disenchantReason`, again only with drag to play off: the one way to Disenchant without a drag.
// It is live and greyed as Trade is, and a card that is both gets both buttons in the one bar.

import { useId, useMemo, type ReactElement } from "react";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import { spotTestid } from "../duos/spots.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { useSetting } from "../settings/index.ts";
import { tradesLeftWord } from "./countWords.ts";
import { CARD_BAR_HOVER_GRACE_MS, useBarCenter, useBoxes, useCardBarFocus } from "./cardBar.ts";
import { testid } from "./contract.ts";
import "./cardBarButton.css";
import "./trade.css";

export type TradeOffer = {
  /** The hand cards `legal` lists a `trade` for, by instance id: only these are live. */
  legal: ReadonlySet<string>;
  /** The engine's refusal for each Tradable hand card it lists no `trade` for (`tradeReason`). */
  reasons: ReadonlyMap<string, string>;
  /** The Trades left this turn, as the view says it. */
  left: number;
};

/** The Trade offer the view and `legal` make, or null while the viewer holds no Tradable card. */
export function tradeOfferFor(view: PlayerView, legal: readonly ActionBody[]): TradeOffer | null {
  const trades = view.trades;
  if (trades === undefined) return null;
  const listed = new Set<string>();
  for (const body of legal) {
    if (body.type === "trade") listed.add(body.instanceId);
  }
  const reasons = new Map<string, string>();
  for (const card of Array.isArray(view.you.hand) ? view.you.hand : []) {
    if (card.tradeReason !== undefined) reasons.set(card.instanceId, card.tradeReason);
  }
  if (listed.size === 0 && reasons.size === 0) return null;
  return { legal: listed, reasons, left: trades.left };
}

/**
 * R8377000: the offer a Trade control shows, or null while drag to play is on, when the card is dragged
 * onto the Deck instead (R5705000).
 */
export function useTradeControlOffer(view: PlayerView, legal: readonly ActionBody[]): TradeOffer | null {
  const dragToPlay = useSetting("dragToPlay");
  return useMemo(() => (dragToPlay ? null : tradeOfferFor(view, legal)), [dragToPlay, view, legal]);
}

/** Whether the offer puts a Trade control on this hand card, live or greyed. */
export function offersTrade(offer: TradeOffer, instanceId: string): boolean {
  return offer.legal.has(instanceId) || offer.reasons.has(instanceId);
}

export type DisenchantOffer = {
  /** The hand cards `legal` lists a `disenchant` for, by instance id: only these are live. */
  legal: ReadonlySet<string>;
  /** The engine's refusal for each Disenchant hand card it lists no `disenchant` for (`disenchantReason`). */
  reasons: ReadonlyMap<string, string>;
};

/** R8538000: the Disenchant offer the view and `legal` make, or null while the viewer holds none to offer. */
export function disenchantOfferFor(view: PlayerView, legal: readonly ActionBody[]): DisenchantOffer | null {
  const listed = new Set<string>();
  for (const body of legal) {
    if (body.type === "disenchant") listed.add(body.instanceId);
  }
  const reasons = new Map<string, string>();
  for (const card of Array.isArray(view.you.hand) ? view.you.hand : []) {
    if (card.disenchantReason !== undefined) reasons.set(card.instanceId, card.disenchantReason);
  }
  if (listed.size === 0 && reasons.size === 0) return null;
  return { legal: listed, reasons };
}

/**
 * R8538000: the offer a Disenchant control shows, or null while drag to play is on, when the card is dragged
 * onto the viewer's own graveyard instead (R7760023).
 */
export function useDisenchantControlOffer(view: PlayerView, legal: readonly ActionBody[]): DisenchantOffer | null {
  const dragToPlay = useSetting("dragToPlay");
  return useMemo(() => (dragToPlay ? null : disenchantOfferFor(view, legal)), [dragToPlay, view, legal]);
}

/** Whether the offer puts a Disenchant control on this hand card, live or greyed. */
export function offersDisenchant(offer: DisenchantOffer, instanceId: string): boolean {
  return offer.legal.has(instanceId) || offer.reasons.has(instanceId);
}

export type DisenchantButtonProps = {
  offer: DisenchantOffer;
  instanceId: string;
  onDisenchant: (instanceId: string) => void;
  /** A press on the greyed control, with the engine's reason (R3768000); nothing is sent. */
  onRefused?: (reason: string) => void;
};

/** R8538000: "Disenchant" on one hand card, drawn as the Trade button is (`cardBarButton.css`), with no count. */
export function DisenchantButton({ offer, instanceId, onDisenchant, onRefused }: DisenchantButtonProps): ReactElement {
  useLocale();
  const reasonId = useId();
  const live = offer.legal.has(instanceId);
  const reason = offer.reasons.get(instanceId);
  return (
    <button
      type="button"
      className="duos-pass card-bar-button trade-control"
      data-testid={testid.disenchant(instanceId)}
      data-instance-id={instanceId}
      data-legal={live ? "true" : "false"}
      aria-disabled={live ? undefined : "true"}
      aria-describedby={!live && reason !== undefined ? reasonId : undefined}
      title={live || reason === undefined ? undefined : t(reason)}
      onClick={() => {
        if (!live) {
          if (reason !== undefined) onRefused?.(reason);
          return;
        }
        onDisenchant(instanceId);
      }}
    >
      <span className="card-bar-button__label">{t("Disenchant")}</span>
      {!live && reason !== undefined ? (
        <span id={reasonId} className="trade-reason" hidden>
          {t(reason)}
        </span>
      ) : null}
    </button>
  );
}

export type TradeButtonProps = {
  offer: TradeOffer;
  instanceId: string;
  onTrade: (instanceId: string) => void;
  /** A press on the greyed control, with the engine's reason (R3768000); nothing is sent. */
  onRefused?: (reason: string) => void;
};

/** "Trade" on one hand card: the Duos pass control's button (`duos-pass`), with its look from `cardBarButton.css`, shared with it. */
export function TradeButton({ offer, instanceId, onTrade, onRefused }: TradeButtonProps): ReactElement {
  useLocale();
  const reasonId = useId();
  const live = offer.legal.has(instanceId);
  const reason = offer.reasons.get(instanceId);
  return (
    <button
      type="button"
      className="duos-pass card-bar-button trade-control"
      data-testid={testid.trade(instanceId)}
      data-instance-id={instanceId}
      data-legal={live ? "true" : "false"}
      aria-disabled={live ? undefined : "true"}
      aria-describedby={!live && reason !== undefined ? reasonId : undefined}
      title={live || reason === undefined ? undefined : t(reason)}
      onClick={() => {
        if (!live) {
          if (reason !== undefined) onRefused?.(reason);
          return;
        }
        onTrade(instanceId);
      }}
    >
      <span className="card-bar-button__label">{t("Trade")}</span>
      <span className="card-bar-button__meta">
        {tradesLeftWord(offer.left)}
      </span>
      {!live && reason !== undefined ? (
        <span id={reasonId} className="trade-reason" hidden>
          {t(reason)}
        </span>
      ) : null}
    </button>
  );
}

/** The class the 1v1 bar wears, which `cardBar.ts` keeps open while the pointer is on it. */
const TRADE_BAR_CLASS = "trade-bar";

export type TradeBarProps = {
  /** The Game's root element, once it is mounted (an element, not a ref: see CardActions.tsx). */
  container: HTMLDivElement | null;
  view: PlayerView;
  legal: readonly ActionBody[];
  /** Sends the listed `trade` or (R8538000) `disenchant`. */
  onTrade: (body: ActionBody) => void;
  /** A press on a greyed control, with the engine's reason (R3768000). */
  onRefused?: (reason: string) => void;
};

/**
 * The 1v1 board's hand-card bar: over the pointed-at hand card while an offer puts a Trade (R8377000) or a
 * Disenchant (R8538000) control on it, with drag to play off.
 */
export function TradeBar({ container, view, legal, onTrade, onRefused }: TradeBarProps): ReactElement | null {
  const offer = useTradeControlOffer(view, legal);
  const disenchant = useDisenchantControlOffer(view, legal);
  const { focus, close } = useCardBarFocus(container, TRADE_BAR_CLASS, CARD_BAR_HOVER_GRACE_MS);
  const focused = focus?.at === "hand" ? focus.instanceId : null;
  const trading = offer !== null && focused !== null && offersTrade(offer, focused);
  const disenchanting = disenchant !== null && focused !== null && offersDisenchant(disenchant, focused);
  const card = trading || disenchanting ? focused : null;
  const boxes = useBoxes(container, card === null ? "" : testid.handCard(card), "viewport");
  const box = card === null || focus === null ? undefined : boxes.get(spotTestid(focus));
  // The bar is fixed, so its room is the viewport's.
  const [barRef, barCenter] = useBarCenter(box === undefined ? 0 : box.left + box.width / 2, "viewport");
  if (card === null || focus === null) return null;
  if (box === undefined) return null;
  const send = (type: "trade" | "disenchant", instanceId: string): void => {
    const body = legal.find((action) => action.type === type && action.instanceId === instanceId);
    if (body !== undefined) onTrade(body);
    close();
  };
  return (
    <div
      ref={barRef}
      className={TRADE_BAR_CLASS}
      data-testid={testid.tradeBar}
      data-spot={spotTestid(focus)}
      style={{ position: "fixed", left: 0, top: 0, translate: `${barCenter}px ${box.top}px` }}
    >
      {trading ? (
        <TradeButton
          offer={offer}
          instanceId={card}
          onRefused={(reason) => {
            onRefused?.(reason);
          }}
          onTrade={(instanceId) => {
            send("trade", instanceId);
          }}
        />
      ) : null}
      {disenchanting ? (
        <DisenchantButton
          offer={disenchant}
          instanceId={card}
          onRefused={(reason) => {
            onRefused?.(reason);
          }}
          onDisenchant={(instanceId) => {
            send("disenchant", instanceId);
          }}
        />
      ) : null}
    </div>
  );
}
