// The card bar and ping markers (#936 B62, B64), over whichever board the Duos board shows. The pass and
// Trade (`TradeControl.tsx`, R1838000) controls are live exactly when `legal` lists that card's `pass` (B19)
// or `trade` (rule 7), else greyed. The bar stays DUOS_HOVER_GRACE_MS after the pointer leaves its card, so
// the pointer can reach it. Nothing here is inside Game.tsx: bar and markers lie over the box of the element
// it draws for the spot (`spots.ts`), re-measured every frame while any is up, since cards move as the
// board animates (`game/cardBar.ts`, shared with the Trade control's bar).

import { useMemo, type ReactElement } from "react";

import type { PlayerView } from "@jackioh/shared";

import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PING_KINDS, type PingKind, type PingTarget } from "../net/duos.ts";
import { useBarCenter, useBoxes, useCardBarFocus } from "../game/cardBar.ts";
import { TradeButton, offersTrade, type TradeOffer } from "../game/TradeControl.tsx";
import { DUOS_HOVER_GRACE_MS } from "./config.ts";
import { PING_GLYPH, PING_LABEL } from "./pings.ts";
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
  onPing,
  markers,
}: CardActionsProps): ReactElement {
  useLocale();
  const { focus, close } = useCardBarFocus(container, BAR_CLASS, DUOS_HOVER_GRACE_MS);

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
            style={{ left: `${at.left}px`, top: `${at.top}px`, width: `${at.width}px`, height: `${at.height}px` }}
            role="img"
            aria-label={t("{seat}: {ping}", { seat: seatLabel(marker.from), ping: t(PING_LABEL[marker.ping]) })}
          >
            <span className="duos-ping-marker__glyph" aria-hidden="true">
              {PING_GLYPH[marker.ping]}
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
          style={{ left: `${barCenter}px`, top: `${box.top}px` }}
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
                {/* #7434: the glyph alone is hover-only words, so the caption prints them: a touch
                    sender reads which ping each button sends before the tap sends it. */}
                <span className="duos-ping-wheel__glyph" aria-hidden="true">{PING_GLYPH[kind]}</span>
                <span className="duos-ping-wheel__caption">{t(PING_LABEL[kind])}</span>
              </button>
            ))}
          </div>
          {pass === null || passCard === null ? null : (
            <button
              type="button"
              className="duos-pass"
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
              <span className="duos-pass__label">{t("Pass to teammate")}</span>
              <span className="duos-pass__meta">{t("{cost} mana · {left} left", { cost: formatNumber(pass.cost), left: formatNumber(pass.left) })}</span>
            </button>
          )}
          {trade === null || tradeCard === null ? null : (
            <TradeButton
              offer={trade}
              instanceId={tradeCard}
              onTrade={(instanceId) => {
                onTrade?.(instanceId);
                close();
              }}
            />
          )}
        </div>
      )}
    </>
  );
}
