// A hand (BUILD M5-T1). `SideView.hand` is `CardView[] | { count: number }`, the privacy boundary (SPEC §10.8):
// the viewer's hand is full cards (`hand-card-<instanceId>`), the opponent's a number drawn as that many
// identical backs; the `Array.isArray` narrowing leaves no branch where a count renders as cards.
// The fan (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S6, S11, B26, B27): `.hand-slot` carries its index as `--i`, `.hand-cards`
// the size as `--n`, so board.css lays it out without measuring. On the viewer's own hand a tap lifts a card
// (`data-lifted`) to read it, legal or not: local view state, not an action. Drag to play is
// game/drag/DragLayer.tsx; the card a drop just played is `data-landing` (drag/landing.ts), out of the fan
// while the board catches up. A pointer on the viewer's own card is reported to the board's hover
// context (`onHover` overrides it, #991) so the field can ring what its preview counts.
// R504: an empty hand keeps its place with one card-sized outline (`hand-empty-<side>`, `data-empty="true"`).
// R434: the game's end reveals both hands (`reveal.ts`): each back turns face up where it lay, read and never
// played. R1297000, R1834004: the opponent's backs wear their seat's card back (`seat`), and a revealed card
// or the lower hand of a watched or replayed game its seat's loadout (game/wearer.ts). #2267: the viewer's own
// cards wear the hand hints that apply (HandHints.tsx, handHints.ts); backs and revealed cards (R434) wear none.
// R7599000: while the game runs, each of the opponent's cards the viewer has seen (`SideView.revealedHand`) is
// face up where it sits among the backs, read and never played, as R434's are.

import { Suspense, memo, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactElement, type ReactNode } from "react";

import type { CardView, PlayerId, PlayerView, RevealedHandCard } from "@jackioh/shared";

import { BadgeBubble } from "./badgeBubble.tsx";
import { sameButFor, sameCardsAt } from "./boardSlices.ts";
import Card, { isSelected } from "./Card.tsx";
import { useSetHoveredHandCard } from "./hoveredHandCard.tsx";
import type { HandHint, HintView } from "./handHints.ts";
import { testid, type AnimatingMap, type ClickTarget, type Highlight, type Side } from "./contract.ts";
import { useLanding } from "./drag/landing.ts";
import { FOCUS_HOME } from "./focusKeeper.ts";
import { PanelErrorBoundary, type PanelFailure } from "../failed/PanelErrorBoundary.tsx";
import { premoveMarksChunk } from "../jlards/jlardsChunks.ts";
import { usePremoveBoard } from "../jlards/usePremoves.ts";
import { useHandSpring } from "./handSpring.ts";
import { revealTestid } from "./reveal.ts";
import { useSetting } from "../settings/index.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { handPlace } from "./placeWords.ts";

export type HandProps = {
  side: Side;
  seat?: PlayerId;
  hand: CardView[] | { count: number };
  /** R1143: this seat's hand size, once set for the rest of the game (Meditative #79). Shown beside the count. */
  cap?: number | undefined;
  /** R1141: on the opponent's seat, how many of their hand cards carry a mark. Never which. */
  marked?: number | undefined;
  /** R7599000: on the opponent's seat while their hand is a count, each card in it the viewer has seen, at its place. */
  seen?: RevealedHandCard[] | undefined;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
  /**
   * #3478: where a pointer on the viewer's own card is reported (#991). Absent, the board's hover
   * context takes it; a test passes its own to override the context.
   */
  onHover?: (instanceId: string | null) => void;
  /** R318: the card a full hand burned, drawn over the hand (OverflowNotices.tsx `BurnNotice`). */
  notice?: ReactNode;
  /** #2267: the view the viewer's own hand cards' hints read; Board.tsx gives it to `side="you"` only. Without it, no hint is drawn. */
  view?: PlayerView | undefined;
  /** #2267: the hints to draw, handHints.ts `HAND_HINTS` when absent; a test passes its own. */
  hints?: readonly HandHint[] | undefined;
};

export function handCount(hand: CardView[] | { count: number }): number {
  return Array.isArray(hand) ? hand.length : hand.count;
}

/** A marks chunk's rejection retry, over the card the marks would have stood on (#10510). */
function MarksRetry({ failure }: { failure: PanelFailure }): ReactElement {
  return (
    <span className="jl-marks" role="alert">
      <button type="button" className="jl-mark" aria-label={t("Queued moves didn't load. Try again")} disabled={failure.busy} onClick={failure.retry} />
    </span>
  );
}

export const HAND_EMPTY_TEXT = "Hand empty";

export function handEmptyTestid(side: Side): string {
  return `hand-empty-${side}`;
}

/** R504: the outline an empty hand holds in place of its cards: one card's size (board.css, per layout). */
function EmptyHand({ side }: { side: Side }): ReactElement {
  return (
    <div className="hand-empty" data-testid={handEmptyTestid(side)}>
      <span className="hand-empty-text">{t(HAND_EMPTY_TEXT)}</span>
    </div>
  );
}

/**
 * R434: one of the opponent's cards at the game's end, a back turning over to its face. Both are
 * drawn; board.css shows the back first and flips to the face, and a reduced motion shows the face.
 * R7599000: a card the viewer has seen turns over the same way as it is first seen.
 */
function RevealedSlot({
  card,
  index,
  seat,
}: {
  card: CardView;
  index: number;
  seat?: PlayerId;
}): ReactElement {
  return (
    <div className="hand-slot hand-slot--revealed" style={{ "--i": index } as CSSProperties}>
      <div className="hand-flip">
        <div className="hand-flip-back" aria-hidden="true">
          <Card card={null} className="card-hand" backOf={seat} />
        </div>
        <div className="hand-flip-face">
          <Card testId={revealTestid.handCard(card.instanceId)} card={card} className="card-hand" inHandOf={seat} />
        </div>
      </div>
    </div>
  );
}

function Hand(props: HandProps): ReactElement {
  const { hand, side, cap, marked, view } = props;
  // A hand keeps what it drew over another region's change (below), so it listens for the language itself (R711000).
  useLocale();
  const count = handCount(hand);
  const yours = side === "you";
  const revealed = !yours && Array.isArray(hand);
  // R7599000: the opponent's seen cards by their place in a hand that is a count.
  const seenAt = new Map<number, CardView>();
  if (!yours && !Array.isArray(hand)) {
    for (const shown of props.seen ?? []) seenAt.set(shown.index, shown.card);
  }
  const hoverPreviews = useSetting("hoverPreviews");
  const landing = useLanding();
  // #3609: what the hint rows read of the view, one object while the viewer's Trades are one, so a new
  // view draws no hand card again (Card.tsx compares a card's hint row by its props).
  const trades = view?.trades;
  const hintView = useMemo<HintView>(() => (trades === undefined ? {} : { trades }), [trades]);

  // #3478: the board's hover context, so a pointer re-renders the field's rings and nothing else.
  const contextHover = useSetHoveredHandCard();
  const report = props.onHover ?? contextHover;

  const rootRef = useRef<HTMLDivElement>(null);
  // #3347: the fan springs where it reflows. A card's key is its instance id; a back has only its place.
  useHandSpring(
    rootRef,
    Array.isArray(hand) && !revealed
      ? hand.map((card) => card.instanceId)
      : Array.from({ length: count }, (_unused, index) => seenAt.get(index)?.instanceId ?? `back-${index}`),
  );
  /** The instance id tapped up, or null. Only ever set on the viewer's own hand. */
  const [tapped, setTapped] = useState<string | null>(null);
  const tappedInHand = tapped !== null && Array.isArray(hand) && hand.some((card) => card.instanceId === tapped);

  // The card left the hand (played, discarded, stolen): forget it, so that the same instance
  // coming back later does not come back lifted.
  if (tapped !== null && !tappedInHand) setTapped(null);
  // Jlore Jlards (JJ9): a queued card stays in the hand, and goes back down among the others.
  // #10510: the marks ride the premoves chunk, drawn only where a queue board could mark them.
  const premoves = usePremoveBoard();
  const queued = premoves?.queue.moves.length ?? 0;
  const [queuedSeen, setQueuedSeen] = useState(queued);
  if (queuedSeen !== queued) {
    setQueuedSeen(queued);
    if (tapped !== null) setTapped(null);
  }

  // A press anywhere outside this hand lowers the tapped card. Capture phase on `window`, so a
  // press the board or a prompt swallows still counts, and so does one dispatched at the document.
  useEffect(() => {
    if (!tappedInHand) return undefined;
    const lower = (event: Event): void => {
      const root = rootRef.current;
      const target = event.target;
      if (root !== null && target instanceof Node && root.contains(target)) return;
      setTapped(null);
    };
    window.addEventListener("pointerdown", lower, true);
    return () => window.removeEventListener("pointerdown", lower, true);
  }, [tappedInHand]);

  function toggle(instanceId: string): void {
    setTapped((current) => (current === instanceId ? null : instanceId));
  }

  let cards: ReactNode;
  if (!Array.isArray(hand)) {
    cards = Array.from({ length: hand.count }, (_unused, index) => {
      const seen = seenAt.get(index);
      if (seen !== undefined) return <RevealedSlot key={seen.instanceId} card={seen} index={index} seat={props.seat} />;
      return (
        <div key={`back-${index}`} className="hand-slot" style={{ "--i": index } as CSSProperties}>
          <Card card={null} className="card-hand" backOf={props.seat} />
        </div>
      );
    });
  } else if (revealed) {
    cards = hand.map((card, index) => <RevealedSlot key={card.instanceId} card={card} index={index} seat={props.seat} />);
  } else {
    cards = hand.map((card, index) => {
      const handTestid = testid.handCard(card.instanceId);
      const lifted = yours && ((tappedInHand && tapped === card.instanceId) || isSelected(props.highlight, handTestid));
      return (
        <div
          key={card.instanceId}
          className="hand-slot"
          style={{ "--i": index } as CSSProperties}
          data-lifted={lifted ? "true" : undefined}
          data-landing={yours && landing === card.instanceId ? "true" : undefined}
          // R9663030: a returned Unit that can attack from here wears a gold aura.
          data-attacks-from-hand={yours && card.attacksFromHand === true ? "true" : undefined}
          // R3893000: a click that reaches here through a React portal (the inspect sheet a touch hold
          // opened, its Close among it) is no tap on the card.
          onClickCapture={
            yours
              ? (event) => {
                  if (event.currentTarget.contains(event.target as Node)) toggle(card.instanceId);
                }
              : undefined
          }
          onPointerEnter={yours ? () => report(card.instanceId) : undefined}
          onPointerLeave={yours ? () => report(null) : undefined}
        >
          <Card
            testId={handTestid}
            card={card}
            className="card-hand"
            inOwnHand={yours}
            inHandOf={props.seat}
            target={{ on: "hand", instanceId: card.instanceId }}
            highlight={props.highlight}
            animating={props.animating}
            onClick={props.onClick}
            // #8624: the card feeds the face it already computed into the row (Card.tsx), so the
            // row crosses the face model nothing on its own.
            hintView={yours && view !== undefined ? hintView : undefined}
            hints={yours && view !== undefined ? props.hints : undefined}
          />
          {yours && view?.jlards !== undefined && premoves !== null ? (
            <PanelErrorBoundary load={premoveMarksChunk.load} fallback={(failure) => <MarksRetry failure={failure} />}>
              <Suspense fallback={null}>
                <premoveMarksChunk.Screen at={handTestid} />
              </Suspense>
            </PanelErrorBoundary>
          ) : null}
        </div>
      );
    });
  }

  return (
    <div
      ref={rootRef}
      className={`hand hand-${side}`}
      data-testid={`hand-${side}`}
      data-side={side}
      data-count={count}
      data-empty={count === 0 ? "true" : undefined}
      data-revealed={revealed && count > 0 ? "true" : undefined}
      data-hover-preview={yours ? (hoverPreviews ? "on" : "off") : undefined}
      data-marked={marked}
      aria-label={handPlace(side)}
      // R7363002: the keyboard's focus comes back here after a play.
      {...(side === "you" ? { [FOCUS_HOME]: "hand" } : {})}
    >
      <span className="pile">
        <span className="pile-label">{t("Hand")}</span>
        <span className="pile-n" data-testid={`hand-count-${side}`}>
          {formatNumber(count)}
        </span>
        {cap === undefined ? null : (
          // R1143: the pill keeps its text and testid; a tap opens the same hand-size words
          // in a bubble (#6988), so a touch player reads what the number means.
          <BadgeBubble
            note={t("Hand size {cap} for the rest of the game", { cap: formatNumber(cap) })}
            className="pile-cap"
            data-testid={`hand-cap-${side}`}
            title={t("Hand size {cap} for the rest of the game", { cap: formatNumber(cap) })}
          >
            /{formatNumber(cap)}
          </BadgeBubble>
        )}
        {marked === undefined ? null : (
          // R1141: the pill keeps its text and testid; a tap opens the same marked-count words
          // in a bubble (#6988). Only the count is public to this seat, never which cards.
          <BadgeBubble
            note={t("{count} marked: at the start of the caster's next turn, steal each marked card still in the hand", {
              count: formatNumber(marked),
            })}
            className="pile-marked"
            data-testid={`hand-marked-${side}`}
            title={t("{count} marked: at the start of the caster's next turn, steal each marked card still in the hand", {
              count: formatNumber(marked),
            })}
          >
            {t("{count} marked", { count: formatNumber(marked) })}
          </BadgeBubble>
        )}
      </span>
      <div className="hand-cards" style={{ "--n": count } as CSSProperties}>
        {count === 0 ? <EmptyHand side={side} /> : null}
        {cards}
      </div>
      {props.notice}
    </div>
  );
}

const HAND_SLICED: ReadonlySet<string> = new Set(["highlight", "animating"] satisfies (keyof HandProps)[]);

/** #8852: whether a hand would draw what it drew: the runner and the highlight count only at its own cards, and a back reads neither. */
export function sameHandProps(prev: Readonly<HandProps>, next: Readonly<HandProps>): boolean {
  if (!sameButFor(prev, next, HAND_SLICED)) return false;
  const cards = Array.isArray(next.hand) ? next.hand.map((card) => card.instanceId) : [];
  return sameCardsAt(prev, next, cards, testid.handCard);
}

export default memo(Hand, sameHandProps);
