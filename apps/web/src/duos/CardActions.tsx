// The card bar and ping markers (#936 B62, B64), over whichever board the Duos board shows. The pass and
// Trade (`TradeControl.tsx`, R1838000) controls are live exactly when `legal` lists that card's `pass` (B19)
// or `trade` (rule 7), else greyed; so is Disenchant (R8538000), `disenchant` listed or greyed with its reason. The bar stays CARD_BAR_HOVER_GRACE_MS after the pointer leaves its card, so
// the pointer can reach it. Nothing here is inside Game.tsx: bar and markers lie over the box of the element
// it draws for the spot (`spots.ts`), re-measured every frame while any is up, since cards move as the
// board animates (`game/cardBar.ts`, shared with the Trade control's bar). A press on a greyed Trade shows
// the engine's reason in a line under the button, inside the bar, and sends nothing (R8539000, R3768000).

import { useMemo, useState, type ReactElement } from "react";

import type { PlayerView } from "@jackioh/shared";

import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PING_KINDS, type PingKind, type PingTarget } from "../net/duos.ts";
import { CARD_BAR_HOVER_GRACE_MS, useBarCenter, useBoxes, useCardBarFocus } from "../game/cardBar.ts";
import "../game/cardBarButton.css";
import { DisenchantButton, TradeButton, offersDisenchant, offersTrade, type DisenchantOffer, type TradeOffer } from "../game/TradeControl.tsx";
import { PingArt } from "./PingArt.tsx";
import { PING_LABEL } from "./pings.ts";
import { seatLabel } from "./seats.ts";
import { spotTestid, targetOfSpot, type BoardSpot } from "./spots.ts";
import { duosTestid } from "./testids.ts";

/** The pass control on the seat's own hand cards (B62). */
export type PassOffer = {
  /** Hand cards `legal` lists a `pass` for, by instance id: only these are live. */
  legal: ReadonlySet<string>;
  cost: number;
  /** `pass_cap` less this round's passes (B22). */
  left: number;
};

export type PingMarker = { key: string; spot: BoardSpot; ping: PingKind; from: DuosSeat; mine: boolean };

export type CardActionsProps = {
  /** The board's element once mounted; not a ref, since a parent's ref attaches after its children's layout effects, delaying a ping's marker a frame. */
  container: HTMLDivElement | null;
  view: PlayerView;
  duel: 0 | 1;
  enabled: boolean;
  /** On the seat's own board; null on the teammate's. */
  pass: PassOffer | null;
  onPass: (instanceId: string) => void;
  /** R1838000: on the seat's own Tradable hand cards; null on the teammate's board. */
  trade?: TradeOffer | null;
  onTrade?: (instanceId: string) => void;
  /** R8538000: on the seat's own Disenchant hand cards, with drag to play off; null on the teammate's board. */
  disenchant?: DisenchantOffer | null;
  onDisenchant?: (instanceId: string) => void;
  onPing: (ping: PingKind, target: PingTarget) => void;
  markers: readonly PingMarker[];
};

const BAR_CLASS = "duos-card-actions";

export function CardActions({
  container,
  view,
  duel,
  enabled,
  pass,
  onPass,
  trade = null,
  onTrade,
  disenchant = null,
  onDisenchant,
  onPing,
  markers,
}: CardActionsProps): ReactElement {
  useLocale();
  const { focus, close } = useCardBarFocus(container, BAR_CLASS, CARD_BAR_HOVER_GRACE_MS);

  // R8539000: the card and the view a greyed Trade was pressed on. Only the press is kept, never the words:
  // the reason is read off the offer as the line draws, so the next view (a new object) or a bar moved to
  // another card drops the line with no effect or timer, as the Marketplace's Buy line goes (R3768000).
  const [refused, setRefused] = useState<{ card: string; view: PlayerView } | null>(null);

  const shownFocus = enabled ? focus : null;
  const idsKey = useMemo(() => {
    const ids = new Set<string>();
    if (shownFocus !== null) ids.add(spotTestid(shownFocus));
    for (const marker of markers) ids.add(spotTestid(marker.spot));
    return [...ids].sort().join("|");
  }, [shownFocus, markers]);
  const boxes = useBoxes(container, idsKey);

  const box = shownFocus === null ? undefined : boxes.get(spotTestid(shownFocus));
  // The bar is absolute inside the board's container, so its room is the container's width.
  const [barRef, barCenter] = useBarCenter(box === undefined ? 0 : box.left + box.width / 2, container);
  const handCard = shownFocus?.at === "hand" ? shownFocus.instanceId : null;
  const ownHand = Array.isArray(view.you.hand) ? view.you.hand : [];
  const ownCard = handCard !== null && ownHand.some((card) => card.instanceId === handCard) ? handCard : null;
  const passCard = pass !== null ? ownCard : null;
  const tradeCard = trade !== null && ownCard !== null && offersTrade(trade, ownCard) ? ownCard : null;
  // The press is forgotten once the bar leaves its card, so pointing back at it shows no stale line.
  if (refused !== null && refused.card !== tradeCard) setRefused(null);
  const tradeReason =
    trade !== null && tradeCard !== null && refused?.card === tradeCard && refused.view === view && !trade.legal.has(tradeCard)
      ? trade.reasons.get(tradeCard)
      : undefined;
  const disenchantCard = disenchant !== null && ownCard !== null && offersDisenchant(disenchant, ownCard) ? ownCard : null;

  return (
    <>
      {markers.map((marker) => {
        const at = boxes.get(spotTestid(marker.spot));
        if (at === undefined) return null;
        return (
          <span
            key={marker.key}
            className="duos-ping-marker"
            data-testid={duosTestid.pingMarker}
            data-ping={marker.ping}
            data-from={marker.from}
            data-mine={marker.mine ? "true" : undefined}
            style={{ left: 0, top: 0, translate: `${at.left}px ${at.top}px`, width: `${at.width}px`, height: `${at.height}px` }}
            role="img"
            aria-label={t("{seat}: {ping}", { seat: seatLabel(marker.from), ping: t(PING_LABEL[marker.ping]) })}
          >
            <span className="duos-ping-marker__glyph" aria-hidden="true">
              <PingArt kind={marker.ping} />
            </span>
          </span>
        );
      })}
      {shownFocus === null || box === undefined ? null : (
        <div
          ref={barRef}
          className={BAR_CLASS}
          data-testid={duosTestid.cardActions}
          data-spot={spotTestid(shownFocus)}
          style={{ left: 0, top: 0, translate: `${barCenter}px ${box.top}px` }}
        >
          <div className="duos-ping-wheel" data-testid={duosTestid.pingWheel} role="group" aria-label={t("Ping your teammate")}>
            {PING_KINDS.map((kind) => (
              <button
                key={kind}
                type="button"
                className="duos-ping-wheel__ping"
                data-testid={duosTestid.ping(kind)}
                data-ping={kind}
                aria-label={t(PING_LABEL[kind])}
                title={t(PING_LABEL[kind])}
                onClick={() => {
                  const target = targetOfSpot(shownFocus, view, duel);
                  if (target !== null) onPing(kind, target);
                  close();
                }}
              >
                <PingArt kind={kind} />
                <span className="duos-ping-wheel__label" aria-hidden="true">
                  {t(PING_LABEL[kind])}
                </span>
              </button>
            ))}
          </div>
          {pass === null || passCard === null ? null : (
            <button
              type="button"
              className="duos-pass card-bar-button"
              data-testid={duosTestid.pass}
              data-instance-id={passCard}
              data-legal={pass.legal.has(passCard) ? "true" : "false"}
              disabled={!pass.legal.has(passCard)}
              onClick={() => {
                if (!pass.legal.has(passCard)) return;
                onPass(passCard);
                close();
              }}
            >
              <span className="card-bar-button__label">{t("Pass to teammate")}</span>
              <span className="card-bar-button__meta">{t("{cost} mana · {left} left", { cost: formatNumber(pass.cost), left: formatNumber(pass.left) })}</span>
            </button>
          )}
          {trade === null || tradeCard === null ? null : (
            <TradeButton
              offer={trade}
              instanceId={tradeCard}
              onRefused={() => {
                // Not `close()`: the bar hosts the line, so closing it would hide the reason at once.
                setRefused({ card: tradeCard, view });
              }}
              onTrade={(instanceId) => {
                onTrade?.(instanceId);
                close();
              }}
            />
          )}
          {tradeReason === undefined ? null : (
            <span className="duos-trade-reason" data-testid={duosTestid.tradeReason} role="status">
              {t(tradeReason)}
            </span>
          )}
          {disenchant === null || disenchantCard === null ? null : (
            <DisenchantButton
              offer={disenchant}
              instanceId={disenchantCard}
              onDisenchant={(instanceId) => {
                onDisenchant?.(instanceId);
                close();
              }}
            />
          )}
        </div>
      )}
    </>
  );
}
