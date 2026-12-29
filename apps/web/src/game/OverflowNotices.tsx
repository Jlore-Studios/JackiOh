// Notices for §2.4's overflows (SPEC §10.10, R318) use the runner's entries: the newest wins per pile or hand.
// R3910000 adds the draw limit's "Draw limit" on that Deck pile, drawn as "Deck full" is.
// R4821002: a ceased card reads "Ceased to exist", since a deck with room reports it too.
// #33 Unstable Clone Machine is the library-overflow fixture.
// `data-playing="true"` follows its entry; reduced motion starts none.
// No rule lives here (CLAUDE.md rule 7); only redacted event data is read (R97, R202), showing a back for the sentinel.

import { useContext, useMemo, type MouseEvent, type ReactElement } from "react";

import type { GameEvent, GameEventType, LibraryOverflowOutcome, PlayerView } from "@jackioh/shared";

import { CardBack, CardFace, useInspectTrigger } from "../cards/index.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { animTestid } from "./animations.ts";
import { CatalogContext } from "./catalog.ts";
import { sideOf, type AnimatingMap, type AnimationFrames, type Side } from "./contract.ts";
import { cardInView, HIDDEN_CARD, namedFace } from "./faces.ts";
import "./overflow.css";

const NOTICE_EVENTS: readonly GameEventType[] = ["fatigue", "libraryOverflow", "burned", "drawLimited"];

/** Event card data preserves the R97 sentinel; R316 and R5355000 radiant status accompanies viewer-readable cards. */
export type NoticeCard = { instanceId: string; defId: string; radiant?: boolean };

export type PileNoticeModel =
  | { kind: "fatigue"; count: number; playing: boolean; entry: number }
  | { kind: "drawLimit"; playing: boolean; entry: number }
  | { kind: "libraryFull"; card: NoticeCard; outcome: LibraryOverflowOutcome; playing: boolean; entry: number };

export type BurnNoticeModel = { card: NoticeCard; playing: boolean; entry: number };

export type OverflowNotices = {
  pile: ReadonlyMap<Side, PileNoticeModel>;
  burn: ReadonlyMap<Side, BurnNoticeModel>;
};

export const NO_NOTICES: OverflowNotices = { pile: new Map(), burn: new Map() };

/** e2e contract (R318). */
export const noticeTestid = {
  pile: (side: Side): string => `pile-notice-${side}`,
  overflowCard: (side: Side): string => `overflow-card-${side}`,
  burn: (side: Side): string => `burn-notice-${side}`,
  burnCard: (side: Side): string => `burn-card-${side}`,
  /** R1639000: an empty deck's resting fatigue badge (Board.tsx's Seat), apart from R318's notice. */
  fatigue: (side: Side): string => `pile-fatigue-${side}`,
} as const;

function regionOf(view: PlayerView, event: GameEvent): { side: Side; region: string } | null {
  if (event.type === "fatigue" || event.type === "libraryOverflow" || event.type === "drawLimited") {
    const side = sideOf(view, event.player);
    return { side, region: animTestid.library(side) };
  }
  if (event.type === "burned") {
    const side = sideOf(view, event.owner);
    return { side, region: animTestid.hand(side) };
  }
  return null;
}

export function noticesFrom(
  view: PlayerView,
  animating: AnimatingMap | undefined,
  animated?: readonly AnimationFrames[],
): OverflowNotices {
  const sources: readonly AnimationFrames[] =
    animated ?? (animating === undefined ? [] : [{ frames: animating, events: view.events }]);
  if (sources.length === 0) return NO_NOTICES;
  const pile = new Map<Side, PileNoticeModel>();
  const burn = new Map<Side, BurnNoticeModel>();
  const last = sources.length - 1;
  sources.forEach((source, index) => {
    const wanted = new Map([...source.frames].filter(([, type]) => NOTICE_EVENTS.includes(type)));
    // One walk per entry, newest first: the runner animates in order.
    for (let i = source.events.length - 1; i >= 0 && wanted.size > 0; i -= 1) {
      const event = source.events[i];
      if (event === undefined) continue;
      const at = regionOf(view, event);
      if (at === null || wanted.get(at.region) !== event.type) continue;
      wanted.delete(at.region);
      const playing =
        animating !== undefined && (source.frames === animating || (index === last && animating.get(at.region) === event.type));
      const entry = index;
      if (event.type === "fatigue") pile.set(at.side, { kind: "fatigue", count: event.count, playing, entry });
      if (event.type === "drawLimited") pile.set(at.side, { kind: "drawLimit", playing, entry });
      if (event.type === "libraryOverflow") {
        pile.set(at.side, {
          kind: "libraryFull",
          card: { instanceId: event.instanceId, defId: event.defId, ...(event.radiant === true ? { radiant: true } : {}) },
          outcome: event.outcome,
          playing,
          entry,
        });
      }
      // R5355000: a burned Radiant card shows the face it burned with, as a refused one does (R316).
      if (event.type === "burned") {
        burn.set(at.side, {
          card: { instanceId: event.instanceId, defId: event.defId, ...(event.radiant === true ? { radiant: true } : {}) },
          playing,
          entry,
        });
      }
    }
  });
  return pile.size === 0 && burn.size === 0 ? NO_NOTICES : { pile, burn };
}

/**
 * R97: render a back for the hidden-card sentinel. R318 (§10.10): a readable card opens its
 * rules in a sheet through the log's trigger, keyed by notice kind, side and entry.
 */
function NoticeCardFace({
  card,
  view,
  className,
  testId,
  outcome,
  as: Tag = "span",
  kind,
  side,
  entry,
}: {
  card: NoticeCard;
  view: PlayerView;
  className: string;
  testId: string;
  outcome?: LibraryOverflowOutcome;
  as?: "span" | "div";
  kind: "libraryFull" | "burn";
  side: Side;
  entry: number;
}): ReactElement {
  const lookup = useContext(CatalogContext);
  // A language change rebuilds the faces, as CardFace's labels redraw (R711000).
  const locale = useLocale();
  // #8678: the row's face memoized on what it draws: a re-render with the same view builds no face.
  const face = useMemo(
    () =>
      card.defId === HIDDEN_CARD
        ? null
        : namedFace(
            lookup,
            view,
            {
              defId: card.defId,
              radiant: card.radiant === true,
              ...(card.instanceId === HIDDEN_CARD ? {} : { instanceId: card.instanceId }),
            },
            locale,
          ),
    [lookup, view, card.defId, card.radiant, card.instanceId, locale],
  );
  // The sheet carries the definition's face, as a log line's does: the refused or burned card
  // may sit in a graveyard the view still lists, and its live face is not what the sheet opens.
  // Memoized on its own; where the row's face already is that printed face (no listed card, or a
  // listed card of another definition), it is shared instead of crossed twice.
  const subject = useMemo(() => {
    if (card.defId === HIDDEN_CARD) return null;
    const listed = card.instanceId === HIDDEN_CARD ? null : cardInView(view, card.instanceId);
    if ((listed === null || listed.defId !== card.defId) && face !== null) return face;
    return namedFace(lookup, view, { defId: card.defId, radiant: card.radiant === true }, locale);
  }, [lookup, view, card.defId, card.radiant, card.instanceId, face, locale]);
  // Hooks run before the sentinel's return, as the log's line does.
  const inspect = useInspectTrigger(
    subject === null ? null : { key: `overflow-${kind}-${side}-${String(entry)}`, face: subject },
    { showLoc: false },
  );
  if (face === null) {
    return (
      <Tag className={className} data-testid={testId} data-face="back" data-outcome={outcome}>
        <CardBack />
      </Tag>
    );
  }
  // A button: Enter and Space open the sheet free, as the log's line does.
  const open = (event: MouseEvent<HTMLElement>): void => {
    inspect.openSheet(event.currentTarget);
  };
  return (
    <>
      <button
        {...inspect.handlers}
        type="button"
        className={className}
        data-testid={testId}
        data-face="face"
        data-outcome={outcome}
        data-inspectable="true"
        aria-haspopup="dialog"
        onClick={open}
      >
        <CardFace face={face} layout="compact" eagerArt />
      </button>
      {inspect.overlay}
    </>
  );
}

/** R373: deck-pile notice. */
export function PileNotice({
  notice,
  side,
  view,
}: {
  notice: PileNoticeModel | undefined;
  side: Side;
  view: PlayerView;
}): ReactElement | null {
  if (notice === undefined) return null;
  const playing = notice.playing ? "true" : undefined;
  if (notice.kind === "fatigue") {
    return (
      <span className="pile-notice" data-testid={noticeTestid.pile(side)} data-kind="fatigue" data-side={side} data-playing={playing}>
        <span className="pile-notice-tag">{t("Fatigue {count}", { count: formatNumber(notice.count) })}</span>
      </span>
    );
  }
  if (notice.kind === "drawLimit") {
    return (
      <span className="pile-notice" data-testid={noticeTestid.pile(side)} data-kind="drawLimit" data-side={side} data-playing={playing}>
        <span className="pile-notice-tag">{t("Draw limit")}</span>
      </span>
    );
  }
  return (
    <span
      className="pile-notice"
      data-testid={noticeTestid.pile(side)}
      data-kind="libraryFull"
      data-side={side}
      data-outcome={notice.outcome}
      data-playing={playing}
    >
      <span className="pile-notice-tag">{notice.outcome === "ceased" ? t("Ceased to exist") : t("Deck full")}</span>
      <NoticeCardFace
        card={notice.card}
        view={view}
        className="overflow-card"
        testId={noticeTestid.overflowCard(side)}
        outcome={notice.outcome}
        kind="libraryFull"
        side={side}
        entry={notice.entry}
      />
    </span>
  );
}

export function BurnNotice({
  notice,
  side,
  view,
}: {
  notice: BurnNoticeModel | undefined;
  side: Side;
  view: PlayerView;
}): ReactElement | null {
  if (notice === undefined) return null;
  return (
    <div className="burn-notice" data-testid={noticeTestid.burn(side)} data-side={side} data-playing={notice.playing ? "true" : undefined}>
      <span className="burn-tag">{t("Hand full")}</span>
      <NoticeCardFace
        card={notice.card}
        view={view}
        className="burn-card"
        testId={noticeTestid.burnCard(side)}
        as="div"
        kind="burn"
        side={side}
        entry={notice.entry}
      />
    </div>
  );
}
