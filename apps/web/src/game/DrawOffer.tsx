// The draw offer on the table (SPEC §2.5, R36, R269), as each seat sees it.
//
// Only the active player offers, once per turn, and the other seat answers. The offer stands, on
// both seats' views, as `PlayerView.drawOffer` until it is answered or lapses at the end of the
// offerer's turn; what became of it is in the view's event window (`drawAnswered`). The other
// seat's Accept and Decline are a notice beside the board rather than a modal. The buttons render
// only once the board shows the view they answer (`answerable`), are live exactly when `legal`
// lists the matching `answerDraw`, and each sends that listed body: no rule is applied here
// (CLAUDE.md rule 7).
//
// All of it sits in one element, `draw-toast`, which the animation table's `drawOffered` and
// `drawAnswered` rows play on (animations.ts). It is drawn from the NEWEST view, not the one the
// board still shows, so the entry that animates its arrival has the element there.

import { useId, type ReactElement } from "react";

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";

import { animTestid } from "./animations.ts";
import { testid } from "./contract.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import "./notices.css";

export type DrawNotice =
  /** The viewer offered and the offer stands. */
  | { kind: "waiting" }
  /** The opponent offered and the viewer owes the answer. */
  | { kind: "offered" }
  | { kind: "declined"; byYou: boolean }
  | { kind: "accepted" }
  | { kind: "expired" };

/** How many turns an "expired" note outlives its offer. */
const EXPIRED_NOTE_TURNS = 1;

function isDrawEvent(event: GameEvent): event is Extract<GameEvent, { type: "drawOffered" | "drawAnswered" }> {
  return event.type === "drawOffered" || event.type === "drawAnswered";
}

/** What the viewer is shown about the draw offer, read off the view alone. */
export function drawNoticeFor(view: PlayerView): DrawNotice | null {
  const standing = view.drawOffer;
  if (standing !== undefined) return standing.by === view.viewer ? { kind: "waiting" } : { kind: "offered" };

  let at = -1;
  for (let index = view.events.length - 1; index >= 0; index -= 1) {
    const event = view.events[index];
    if (event !== undefined && isDrawEvent(event)) {
      at = index;
      break;
    }
  }
  const last = view.events[at];
  if (last === undefined || !isDrawEvent(last)) return null;
  const turnsSince = view.events.slice(at + 1).filter((event) => event.type === "turnStarted").length;

  if (last.type === "drawAnswered" && last.accept) return { kind: "accepted" };
  // A game that is over has no offer to answer and no decline to report: the result says it all
  // (R216). A conceded or timed-out game is not a lapsed offer either.
  if (view.result !== null) return null;
  if (last.type === "drawAnswered") {
    return turnsSince === 0 ? { kind: "declined", byYou: last.player === view.viewer } : null;
  }
  // An offer with no answer and no `drawOffer` has lapsed with its offerer's turn (R269).
  return turnsSince >= 1 && turnsSince <= EXPIRED_NOTE_TURNS ? { kind: "expired" } : null;
}

export const DRAW_TEXT = {
  waiting: "Draw offered — waiting for reply",
  offered: "Your opponent offers a draw",
  declinedByYou: "You declined the draw",
  declinedByOpponent: "Your opponent declined the draw",
  accepted: "Draw accepted",
  expired: "The draw offer expired",
  offerBlocked: "Draw blocked ({count})",
  offerBlockedTitle: "Offer draw blocked ({count} of your turns left)",
} as const;

export function drawNoticeText(notice: DrawNotice): string {
  switch (notice.kind) {
    case "waiting":
      return DRAW_TEXT.waiting;
    case "offered":
      return DRAW_TEXT.offered;
    case "declined":
      return notice.byYou ? DRAW_TEXT.declinedByYou : DRAW_TEXT.declinedByOpponent;
    case "accepted":
      return DRAW_TEXT.accepted;
    case "expired":
      return DRAW_TEXT.expired;
  }
}

/**
 * R36: what the Offer draw control reads. While a declined offer still blocks the viewer, the view
 * counts the turns of theirs it covers (`drawOfferBlockedTurns`, on their own view only). Whether it
 * is live is still `legal`'s alone (CLAUDE.md rule 7): this only says why it is dark.
 */
export function offerDrawControlText(view: PlayerView): { label: string; title?: string } {
  const left = view.drawOfferBlockedTurns;
  if (left === undefined) return { label: t("Offer draw") };
  return { label: t(DRAW_TEXT.offerBlocked, { count: formatNumber(left) }), title: t(DRAW_TEXT.offerBlockedTitle, { count: formatNumber(left) }) };
}

/** The engine's own `answerDraw` body, when `legal` lists it. */
function answerFor(legal: readonly ActionBody[], accept: boolean): ActionBody | undefined {
  return legal.find((body) => body.type === "answerDraw" && body.accept === accept);
}

export type DrawOfferNoticeProps = {
  /** The newest view (see the header). */
  view: PlayerView;
  /** The moves the board may make now; the answers are live only when they are listed here. */
  legal: readonly ActionBody[];
  /**
   * True once the board shows `view`. While it still lags, the offered line renders with no
   * actions, so the toast's words and its answers always belong to the same board.
   */
  answerable: boolean;
  /** The animation runner's mark for `draw-toast`, if it is animating. */
  animating?: string;
  onAction(body: ActionBody): void;
};

export default function DrawOfferNotice({ view, legal, answerable, animating, onAction }: DrawOfferNoticeProps): ReactElement {
  useLocale();
  const titleId = useId();
  const notice = drawNoticeFor(view);
  const text = notice === null ? "" : drawNoticeText(notice);
  const accept = answerFor(legal, true);
  const decline = answerFor(legal, false);

  return (
    // Always in the tree so an arriving notice is read out; the notice has no role, so nothing is said twice.
    <div className="draw-notices" aria-live="assertive">
      {notice === null ? null : (
        <div
          className="draw-toast"
          data-testid={animTestid.drawToast}
          data-animating={animating}
          data-draw={notice.kind}
        >
          {notice.kind === "waiting" ? (
            <p className="draw-toast__line" data-testid={testid.drawOfferStatus}>
              {t(text)}
            </p>
          ) : notice.kind === "offered" ? (
            <section className="draw-offer" data-testid={testid.drawOffer} role="region" aria-labelledby={titleId}>
              <p className="draw-toast__line" id={titleId}>
                {t(text)}
              </p>
              {answerable ? (
                <div className="draw-offer__actions">
                  <button
                    type="button"
                    className="draw-offer__accept button-primary"
                    data-testid={testid.drawAccept}
                    disabled={accept === undefined}
                    onClick={() => {
                      if (accept !== undefined) onAction(accept);
                    }}
                  >
                    {t("Accept")}
                  </button>
                  <button
                    type="button"
                    className="draw-offer__decline"
                    data-testid={testid.drawDecline}
                    disabled={decline === undefined}
                    onClick={() => {
                      if (decline !== undefined) onAction(decline);
                    }}
                  >
                    {t("Decline")}
                  </button>
                </div>
              ) : null}
            </section>
          ) : (
            <p className="draw-toast__line" data-testid={testid.drawOutcome} data-outcome={notice.kind}>
              {t(text)}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
