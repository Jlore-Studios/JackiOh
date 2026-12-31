// The board (BUILD M5-T1): five lanes, two seats, two hands, the control bar and the log, all drawn from one `PlayerView`
// (CLAUDE.md rule 7, SPEC §10.8), oriented by `viewFor`. Nothing here decides anything: every clickable element takes
// `data-legal` from `props.highlight.legal` (`actions.ts`, from `legalActions`) and fires `props.onClick` only when true (or,
// R979000, to show why a hand card cannot be played, sending nothing). `data-glow` (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S6, S11) is a subset
// of `legal`; `dragToPlay` becomes `data-drag`; `confirmEndTurn` makes End turn ask twice while something is playable. board.css's
// grid keeps the children in this order. #2645: on a phone (`usePhoneBar`) the bar keeps to one row; Offer draw, Concede and Friends
// are ⋯'s menu rows (`MatchMenu.tsx`). A hovered or selected hand card rings the cards its preview names (#991, SPEC §10.10).
// R1297000: the viewer's half wears the wearer's playmat and backdrop. R1834004: an online board's other half wears its seat's frozen loadout (`loadouts`, game/wearer.ts).

import { Suspense, memo, useCallback, useContext, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent, type ReactElement, type ReactNode } from "react";

import type { ActionBody, CardView, CreditView, GameEvent, GameEventType, LibraryView, PlayerId, PlayerView, Row } from "@jackioh/shared";

import { animTestid } from "./animations.ts";
import { changedAnimating, changedHighlight, sameButFor } from "./boardSlices.ts";
import Card, { cx, isLegal, isSelected, legalAttr, sameData, type Pops } from "./Card.tsx";
import { blackHoleCount, laneMarkOf } from "./geometry.ts";
import { CatalogContext, MatchCardsProvider, type CardLookup } from "./catalog.ts";
import { pileCountWord, pileLabelWord } from "./countWords.ts";
import { exilePlace, graveyardPlace } from "./placeWords.ts";
import { RIFFLE_LEAVES } from "./config.ts";
import {
  LANES,
  NO_HIGHLIGHT,
  playerOf,
  sideOf,
  sideView,
  testid,
  type AnimatingMap,
  type AnimationFrames,
  type BoardControl,
  type BoardProps,
  type Highlight,
  type Side,
} from "./contract.ts";
import Hand from "./Hand.tsx";
import Hero from "./Hero.tsx";
import Log from "./Log.tsx";
import Marketplace from "./Marketplace.tsx";
import MatchMenu from "./MatchMenu.tsx";
import { usePhoneBar, usePhonePortrait, useTurnPlate } from "./phoneBar.ts";
import { offerDrawControlText } from "./DrawOffer.tsx";
import CornerProps from "./arena/CornerProps.tsx";
import SandSurface from "./SandSurface.tsx";
import StarscapeMap from "./StarscapeMap.tsx";
import { BurnNotice, PileNotice, noticesFrom, noticeTestid, type OverflowNotices } from "./OverflowNotices.tsx";
import Zone from "./Zone.tsx";
import { PanelErrorBoundary, type PanelFailure } from "../failed/PanelErrorBoundary.tsx";
import { dockedShopChunk, premoveMarksChunk, premoveStripChunk, purseChunk, shopSheetChunk } from "../jlards/jlardsChunks.ts";
import { jlardsTestid } from "../jlards/testids.ts";
import { usePremoveBoard } from "../jlards/usePremoves.ts";
import { useShopDocked } from "../jlards/useShopDocked.ts";
import { hasFace, listedFace, namedFace } from "./faces.ts";
import { gigaAnchorsOf, withoutGigaAnchors } from "./giga.ts";
import GigaPlacement from "./GigaPlacement.tsx";
import { glowAttr, hasMovesLeft, type GlowAttr } from "./glow.ts";
import { HoveredHandCardProvider } from "./hoveredHandCard.tsx";
import { revealedOpponentHand } from "./reveal.ts";
import { CardListPreview, CardListSheet, useInspectTrigger, type CardListDescriptor, type CardListEntry, type CardListSource, type FaceModel, type InspectOverlayState } from "../cards/index.ts";
import { SettingsButton, useSetting } from "../settings/index.ts";
import AudioToggle from "../audio/AudioToggle.tsx";
import { getAudioEngine } from "../audio/engine.ts";
import { FriendsButton } from "../together/FriendsButton.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { turnWords } from "./turnWords.ts";
import { formatClock } from "./Clock.tsx";
import { BadgeBubble } from "./badgeBubble.tsx";
import { EventTag } from "./EventTag.tsx";
import { FOCUS_HOME } from "./focusKeeper.ts";
import { ActingProvider } from "./spent.ts";
import { KeywordLossProvider, keywordLossesFrom } from "./keywordLoss.ts";
import { AwakeningProvider, awakeningsFrom } from "./awakening.ts";
import { WearerProvider, seatDeckCosmetics, useSeatDeckCosmetics, type Wear } from "./wearer.ts";
import Backdrop from "./Backdrop.tsx";
import { listSeparator } from "../cards/chinese.ts";
import { DEFAULT_CARD_COSMETICS, useCosmetics, useLoopMotion, useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { REST_LOOP_RANK } from "../cards/motionSlots.ts";
import { hinderedCrystals } from "../fx/manaMarks.ts";
import { useCardSettings } from "../cards/settings.ts";

// Order matters: highlights.css paints the glow over board.css's borders (S7); table.css restyles
// both halves of board.css's field and so comes after it (R1297000, R1834004).
import "./board.css";
import "./twoMan.css";
import "./table.css";
import "./highlights.css";
import "./inspectable.css";
import "./arena/arena.css";

const NOTHING: readonly ActionBody[] = [];
const doNothing = (): void => undefined;

/** Top to bottom in every lane column (BUILD M5-T1). */
const FIELD_ROWS: readonly { side: Side; row: Row }[] = [
  { side: "opponent", row: "backrow" },
  { side: "opponent", row: "units" },
  { side: "you", row: "units" },
  { side: "you", row: "backrow" },
];

/**
 * ASSUMPTION, recorded because `contract.ts` has no entry for them: the per-side pile, hand and
 * mana counters use the ids `e2e/support/testids.ts` already assumes, so the specs and the board agree.
 */
function countId(pile: "library" | "graveyard" | "exile", side: Side): string {
  return `${pile}-count-${side}`;
}

/** R1639000: the fatigue an empty deck has dealt so far, which it shows at rest; null while it holds cards or has dealt none. */
function restingFatigue(count: number, fatigue: number | undefined): number | null {
  return count === 0 && fatigue !== undefined && fatigue > 0 ? fatigue : null;
}

// Animation hooks: `.damage-pop`, `.heal-pop` and `.loss-pop` take their text from the event the
// runner is currently animating on that element (BUILD M5-T4). The board does not time anything.

const POP_EVENTS: readonly GameEventType[] = ["damage", "healed", "healthLost"];

function heroTargetId(view: PlayerView, testId: string): PlayerId | null {
  if (testId === testid.hero("you")) return playerOf(view, "you");
  if (testId === testid.hero("opponent")) return playerOf(view, "opponent");
  return null;
}

/** The amount a pop prints, and (R5865550) whether it was a critical strike's hit. */
type PopAmount = { amount: number; crit: boolean };

function amountFor(
  view: PlayerView,
  events: readonly GameEvent[],
  testId: string,
  type: GameEventType,
): PopAmount | undefined {
  const player = heroTargetId(view, testId);
  const instanceId = testId.startsWith("card-") ? testId.slice("card-".length) : null;
  // The last matching event wins: the runner animates them in order.
  for (let index = events.length - 1; index >= 0; index -= 1) {
    const event = events[index];
    if (event === undefined || event.type !== type) continue;
    if (event.type === "healthLost") {
      if (player !== null && event.player === player) return { amount: event.amount, crit: false };
      continue;
    }
    if (event.type === "damage" || event.type === "healed") {
      const crit = event.type === "damage" && event.crit === true;
      if (instanceId !== null && event.targetId === instanceId) return { amount: event.amount, crit };
      if (player !== null && event.targetId === `hero-${player}`) return { amount: event.amount, crit };
    }
  }
  return undefined;
}

/**
 * The numbers to pop come from the burst's events, not `view`: the runner is still HOLDING BACK that
 * view (BUILD M5-T4), so it lacks the event being animated. No burst: what animates against the shown view.
 */
export function popsFrom(
  view: PlayerView,
  animating: AnimatingMap | undefined,
  animated?: readonly AnimationFrames[],
): ReadonlyMap<string, Pops> {
  const pops = new Map<string, Pops>();
  const sources: readonly AnimationFrames[] =
    animated ?? (animating === undefined ? [] : [{ frames: animating, events: view.events }]);
  for (const source of sources) {
    for (const [testId, type] of source.frames) {
      if (!POP_EVENTS.includes(type)) continue;
      const found = amountFor(view, source.events, testId, type);
      if (found === undefined) continue;
      const { amount, crit } = found;
      const current = pops.get(testId) ?? {};
      pops.set(
        testId,
        type === "damage"
          ? { ...current, damage: amount, ...(crit ? { crit: true as const } : {}) }
          : type === "healed"
            ? { ...current, heal: amount }
            : { ...current, loss: amount },
      );
    }
  }
  return pops;
}

function ManaTray({
  side,
  mana,
  credit,
  animating,
  infinite,
  hindered,
}: {
  side: Side;
  mana: { current: number; max: number };
  credit?: CreditView;
  animating?: AnimatingMap;
  infinite?: boolean;
  /** R5389000: the crystals the view says the next refresh will not fill, each a glint (fx/manaMarks.ts). */
  hindered: number;
}): ReactElement {
  const testId = `mana-${side}`;
  const crystals = Math.max(mana.max, mana.current);
  // R1224: the instalment the last refresh took locks that many of the tray's top crystals.
  const locked = credit?.locked ?? 0;
  // R5389000: the hindered crystals' glints make one claim on the shared loop budget; with none claimed they hold still
  // (fx.css), so a mark the effects layer lays before the view reaches the tray waits for it.
  const glinting = useLoopMotion(hindered > 0, REST_LOOP_RANK, hindered, `hindered:${String(hindered)}`);
  // R1224, R5389000: the tray's own label names the locked instalment count and the hindered
  // count after the base, joined as a phrase list in the reader's language (#6937, reader's digits).
  // #10171: the same parts are printed in text beside the count, so a touch player with no hover
  // reads them too; the title and the print share one list and can never disagree.
  // R3548004: infinite mana reads one state — the base alone, with no crystal row beside it, so it
  // names no counts even where the view still lists a rider or an instalment.
  const marks: readonly string[] =
    infinite === true
      ? []
      : [
          ...(locked > 0 ? [t("{count} locked", { count: formatNumber(locked) })] : []),
          ...(hindered > 0 ? [t("{count} hindered", { count: formatNumber(hindered) })] : []),
        ];
  const title =
    infinite === true
      ? t("Mana: infinite")
      : [t("Mana {current}/{max}", { current: formatNumber(mana.current), max: formatNumber(mana.max) }), ...marks].join(
          listSeparator(),
        );
  return (
    <span
      className="mana"
      data-testid={testId}
      data-loop-motion={hindered > 0 ? (glinting ? "on" : "held") : undefined}
      data-current={mana.current}
      data-max={mana.max}
      data-animating={animating?.get(testId)}
      // R3548004: infinite mana reads infinity, at no number.
      data-infinite={infinite === true ? "true" : undefined}
      title={title}
    >
      {infinite !== true && (
      <span className="crystals">
        {Array.from({ length: crystals }, (_unused, index) => (
          // `.mana-crystal` is the class the M5-T4 acceptance row and e2e read; `.crystal` is the
          // shorter alias the animation table's prose uses. Both sit on every crystal.
          <span
            key={index}
            className="mana-crystal crystal"
            data-filled={index < mana.current ? "true" : "false"}
            data-locked={index >= mana.current && index >= crystals - locked ? "true" : undefined}
          />
        ))}
      </span>
      )}
      <span className="mana-text">
        {infinite === true ? "∞" : `${formatNumber(mana.current)}/${formatNumber(mana.max)}`}
      </span>
      {marks.length > 0 && <span className="mana-marks">{marks.join(listSeparator())}</span>}
      {credit !== undefined && (
        <span
          className="mana-credit"
          data-testid={`credit-${side}`}
          data-available={credit.available === undefined ? "none" : String(credit.available)}
          data-used={credit.used === undefined ? "none" : String(credit.used)}
        >
          {credit.available !== undefined && (
            <span>
              +{formatNumber(credit.available)} {t("credit")}
            </span>
          )}
          {(credit.owed?.length ?? 0) > 0 && (
            <span>
              {t("owed")} {(credit.owed ?? []).map((owed) => formatNumber(owed)).join("·")}
            </span>
          )}
          {credit.used !== undefined && <span>{credit.used ? t("used") : t("unused")}</span>}
        </span>
      )}
    </span>
  );
}

/**
 * A pile: `regionId` is what the M5-T4 animation table moves, `testId` what e2e reads (`e2e/support/testids.ts`). Graveyards and
 * exiles are public (§10.8), as is the viewer's own library (R313, `SideView.ownLibrary` R310; R311 faces, R312 backs): `browse`. The opponent's is
 * a count outside a puzzle (CLAUDE.md rule 7).
 */
type PileBrowse =
  | { kind: "pile"; title: string; cards: readonly CardView[]; view: PlayerView; order?: string }
  | { kind: "library"; title: string; library: LibraryView; view: PlayerView; back?: string };

/** R313: what the library's list says of its order. */
const LIBRARY_ORDER = "Order hidden";
/** R9689003: and of a puzzle's, which shows its order (R8352003). */
const DRAW_ORDER = "Next draw first";

/**
 * B5 E11: what the viewer's graveyard pile needs to offer "Play": the highlight (`pile-play-<id>` is
 * in `legal` exactly when `legalActions` lists a play for it) and the board's click.
 */
type PilePlays = { highlight: Highlight; onClick?: BoardProps["onClick"] };

/** The entry's "Play", when the highlight lists one for this card (CLAUDE.md rule 7). */
function playFor(plays: PilePlays | undefined, instanceId: string): CardListEntry["play"] {
  if (plays === undefined) return undefined;
  const testId = testid.pilePlay(instanceId);
  if (!isLegal(plays.highlight, testId)) return undefined;
  return {
    testId,
    glow: glowAttr(plays.highlight, testId) !== undefined,
    onPlay: () => plays.onClick?.({ on: "graveyard", instanceId }),
  };
}

/** A browsable pile's accessible name: "Your graveyard: 2 cards. Show them". */
function pileLabel(title: string, count: number, order: string | undefined): string {
  return pileLabelWord(title, count, order);
}

/**
 * #5136: whether `browseSource` lists anything, decided without building a face. A long game's piles
 * hold dozens of cards and each face is a call into the face model, so the list itself is built only
 * when it is drawn (the preview or the sheet), never on each render of the board.
 */
function listsAny(browse: PileBrowse): boolean {
  if (browse.kind === "library") {
    return browse.library.unknown > 0 || browse.library.cards.some((entry) => hasFace(entry.defId));
  }
  return browse.cards.some((card) => hasFace(card.defId));
}

/** R313: what a pile's list says of its order: only a library's has a note. */
function orderOf(browse: PileBrowse): string | undefined {
  return browse.kind === "library" ? t(LIBRARY_ORDER) : browse.order;
}

/** What a Deck lists: in a puzzle either side's cards in draw order (R9689003), else the viewer's own by name (R310, R313); the
 * opponent's is a count. */
function deckBrowse(view: PlayerView, side: Side, back: string | undefined): { browse?: PileBrowse } {
  const seat = sideView(view, side);
  const title = side === "you" ? t("Your deck") : t("Enemy deck");
  // The list draws a pile's last card first.
  if (seat.library !== undefined) return { browse: { kind: "pile", title, cards: [...seat.library].reverse(), view, order: t(DRAW_ORDER) } };
  if (side !== "you" || seat.ownLibrary === undefined) return {};
  return { browse: { kind: "library", title, library: seat.ownLibrary, view, ...(back === undefined ? {} : { back }) } };
}

/**
 * #8626: the pile's lazy list as drawn: faceless descriptors for the whole pile plus a face
 * builder over them. `listsAny` says, without building a face, whether it holds an entry;
 * the preview builds faces for at most its capped rows and the sheet for its mounted rows.
 */
function browseSource(lookup: CardLookup | null, browse: PileBrowse, plays?: PilePlays): CardListSource {
  if (browse.kind === "library") {
    const descriptors: CardListDescriptor[] = [];
    const faced: ({ defId: string; radiant: boolean; created: boolean } | null)[] = [];
    for (const entry of browse.library.cards) {
      if (!hasFace(entry.defId)) continue;
      const created = entry.created === true;
      descriptors.push({
        key: `${entry.defId}:${entry.radiant ? "radiant" : "base"}${created ? ":created" : ""}`,
        count: entry.count,
      });
      faced.push({ defId: entry.defId, radiant: entry.radiant, created });
    }
    if (browse.library.unknown > 0) {
      descriptors.push({ key: "unknown", count: browse.library.unknown, ...(browse.back === undefined ? {} : { back: browse.back }) });
      faced.push(null);
    }
    const faceAt = (at: number): FaceModel | null => {
      const args = faced[at];
      if (args === undefined || args === null) return null;
      const face = namedFace(lookup, browse.view, { defId: args.defId, radiant: args.radiant });
      if (face !== null && args.created) face.created = true;
      return face;
    };
    return { descriptors, faceAt, view: browse.view, lookup };
  }
  // Newest first: a pile grows at its end (the engine appends each card that lands in it).
  const descriptors: CardListDescriptor[] = [];
  const faced: CardView[] = [];
  for (let at = browse.cards.length - 1; at >= 0; at -= 1) {
    const card = browse.cards[at];
    if (card === undefined || !hasFace(card.defId)) continue;
    const play = playFor(plays, card.instanceId);
    descriptors.push(play === undefined ? { key: card.instanceId } : { key: card.instanceId, play });
    faced.push(card);
  }
  const faceAt = (at: number): FaceModel | null => {
    const card = faced[at];
    return card === undefined ? null : listedFace(lookup, browse.view, card);
  };
  return { descriptors, faceAt, view: browse.view, lookup };
}

function Pile({
  label,
  regionId,
  testId,
  count,
  fatigue,
  animating,
  browse,
  plays,
  back,
  children,
  riffle = false,
  glow,
  drop,
}: {
  label: string;
  regionId: string;
  testId: string;
  count: number;
  fatigue?: number;
  animating?: AnimatingMap;
  browse?: PileBrowse;
  /** B5 E11: the viewer's graveyard offers "Play" on the cards `legalActions` lists, and glows then. */
  plays?: PilePlays;
  /** R1297000: the viewer's card back on their own deck pile; absent where it wears the default. */
  back?: string;
  /** R318: the pile's overflow notice (OverflowNotices.tsx), drawn inside it. */
  children?: ReactNode;
  /** #3347: a Deck pile draws the leaves its riffle plays with; board.css shows them only while the game marks it. */
  riffle?: boolean;
  /** R5705000: the Deck's glow while a Tradable hand card is dragged. */
  glow?: GlowAttr | undefined;
  /** R8750000: while the pile takes a drop, the word of what a drop there does; it draws the drop area. */
  drop?: string | undefined;
}): ReactElement {
  const lookup = useContext(CatalogContext);
  const hoverPreviews = useSetting("hoverPreviews");
  // #5136: the list is built inside `render`, which runs only while the preview or the sheet is open.
  const listing = browse !== undefined && listsAny(browse) ? browse : undefined;
  const order = listing === undefined ? undefined : orderOf(listing);
  const title = browse?.title ?? label;
  const browsable = listing !== undefined;
  const orderNote = order === undefined ? {} : { order };
  // R1639000: an empty deck that has dealt fatigue says how much in its label as well as its badge.
  const fatigued = restingFatigue(count, fatigue);
  const named = fatigued === null ? label : t("{label}, Fatigue {count}", { label, count: formatNumber(fatigued) });
  // #7414: the tap bubble's words for a pile no tap can open: its name, its count and its Fatigue
  // line, from the keys the list titles and the badge already use (no new i18n key, so zh-CN.json
  // needs no entry), joined as a phrase list in the reader's language. Every number is in the
  // reader's digits (#6937). `title` is the pile's name: the browse title where the view lists one,
  // else the label (CLAUDE.md rule 7: the opponent's deck is a count, so no browse is read for it).
  const counted = pileCountWord(title, count);
  const note = fatigued === null ? counted : `${counted}${listSeparator()}${t("Fatigue {count}", { count: formatNumber(fatigued) })}`;
  const inspect = useInspectTrigger(
    listing === undefined
      ? null
      : {
          key: `pile-${regionId}`,
          render: ({ mode, anchor, close }: InspectOverlayState) => {
            const source = browseSource(lookup, listing, plays);
            return mode === "hover" ? (
              <CardListPreview title={title} source={source} anchor={anchor} {...orderNote} />
            ) : (
              <CardListSheet title={title} source={source} onClose={close} {...orderNote} />
            );
          },
        },
  );

  const open = (event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>): void => {
    inspect.openSheet(event.currentTarget);
  };

  const pileInner = (
    <>
      {/* WCAG 2.5.3 (#757): the shown words read "Deck 17", not "Deck17", so the name holds them;
          a flex box draws no space between its items, so the layout is unchanged. */}
      <span className="pile-label">{label}</span>{" "}
      <span className="pile-n" data-testid={testId}>
        {formatNumber(count)}
      </span>
      {riffle ? (
        <span className="pile-riffle" aria-hidden="true">
          {Array.from({ length: RIFFLE_LEAVES }, (_unused, k) => (
            <i key={k} className="pile-riffle-leaf" style={{ "--k": k } as CSSProperties} />
          ))}
        </span>
      ) : null}
      {children}
      {/* R8750000: the drop area, a child of the pile so a drop on it is a drop on the pile (targets.ts);
          drag.css sizes it to a finger. Hidden from the accessible name, which stays the pile's. */}
      {drop === undefined ? null : (
        <span className="pile-drop" aria-hidden="true">
          {drop}
        </span>
      )}
      <EventTag host={regionId} animating={animating?.get(regionId)} />
    </>
  );

  // #7414: a pile no tap can open (the opponent's deck, an empty pile) keeps its words in a tap
  // bubble (BadgeBubble, #6988): the same name, count and Fatigue line the hover title holds, and
  // no entry is listed or revealed. A browsable pile keeps its button, its key handler and its
  // sheet, with no tab stop or dialog promise added here.
  if (!browsable) {
    return (
      <BadgeBubble
        note={note}
        className="pile"
        data-card-back={back}
        // The preview replaces the native tooltip; with previews off, the label comes back.
        title={named}
        data-testid={regionId}
        data-fatigue={fatigue}
        data-animating={animating?.get(regionId)}
        data-glow={plays === undefined ? glow : glowAttr(plays.highlight, regionId)}
      >
        {pileInner}
      </BadgeBubble>
    );
  }

  return (
    <>
      <span
        {...(browsable ? inspect.handlers : {})}
        className={cx("pile", browsable && "pile--browsable")}
        data-card-back={back}
        // The preview replaces the native tooltip; with previews off, the label comes back.
        title={browsable && hoverPreviews ? undefined : named}
        data-testid={regionId}
        data-fatigue={fatigue}
        data-animating={animating?.get(regionId)}
        data-glow={plays === undefined ? glow : glowAttr(plays.highlight, regionId)}
        data-browsable={browsable ? "true" : undefined}
        role={browsable ? "button" : undefined}
        tabIndex={browsable ? 0 : undefined}
        aria-haspopup={browsable ? "dialog" : undefined}
        aria-label={browsable ? pileLabel(title, count, order) : undefined}
        onClick={browsable ? open : undefined}
        onKeyDown={
          browsable
            ? (event) => {
                if (event.key !== "Enter" && event.key !== " ") return;
                event.preventDefault();
                open(event);
              }
            : undefined
        }
      >
        {pileInner}
      </span>
      {inspect.overlay}
    </>
  );
}

type SeatProps = {
  view: PlayerView;
  side: Side;
  highlight: Highlight;
  animating?: AnimatingMap;
  onClick?: BoardProps["onClick"];
  onControl?: BoardProps["onControl"];
  pops: ReadonlyMap<string, Pops>;
  notices: OverflowNotices;
  emotes?: BoardProps["emotes"];
  /** R3976000: each seat's portrait where no emote surface gives one (a replay's board). */
  portraits?: BoardProps["portraits"];
  /** The route's chrome beside this seat's hero (`HeroAside`), drawn outside the hero's own clicks. */
  aside?: ReactNode;
  /** The hero's seat label, over the default `You` or `Opponent` (a practice game's `AI · Easy`). */
  heroLabel?: string;
  /** R10040002: how long the opening deal runs, while it does. */
  entranceMs?: number | undefined;
};

function SeatPlate({
  view,
  side,
  highlight,
  animating,
  onClick,
  onControl,
  pops,
  notices,
  emotes,
  portraits,
  aside,
  heroLabel,
  entranceMs,
}: SeatProps): ReactElement {
  // A seat keeps what it drew over another region's change (`sameSeatProps`), so it listens for the language itself (R711000).
  useLocale();
  const seat = sideView(view, side);
  // R1297000: the viewer's deck wears their card back; R1834004: the other seat's its loadout's, else
  // the default. A default back adds no attribute, so a board wearing nothing is the board it was before.
  const { cardBack } = useSeatDeckCosmetics(seat.player);
  const back = cardBack === DEFAULT_CARD_COSMETICS.cardBack ? undefined : cardBack;
  // R1639000: the empty deck's resting badge, from the view alone; it stands down while R318's notice
  // is on the pile (the board then shows the view from before the burst, whose count is a draw behind).
  const restingCount = notices.pile.get(side) === undefined ? restingFatigue(seat.libraryCount, seat.fatigueCount) : null;
  return (
    <div className={cx("seat", `seat-${side}`)} data-side={side} data-player={seat.player}>
      <Hero
        view={view}
        side={side}
        highlight={highlight}
        animating={animating}
        onClick={onClick}
        onControl={onControl}
        pops={pops.get(testid.hero(side))}
        emotes={emotes?.(side)}
        portrait={portraits?.[seat.player]}
        entranceMs={entranceMs}
        {...(heroLabel === undefined ? {} : { seatLabel: heroLabel })}
      />
      {aside === undefined || aside === null ? null : (
        <div className="hero-aside" data-side={side}>
          {aside}
        </div>
      )}
      {view.jlards === undefined ? (
        <ManaTray side={side} mana={seat.mana} credit={seat.credit} animating={animating} infinite={seat.infiniteMana === true} hindered={hinderedCrystals(seat)} />
      ) : (
        <PanelErrorBoundary load={purseChunk.load} fallback={(failure) => <SlotRetry failure={failure} className="mana jl-purse" testId={`mana-${side}`} />}>
          <Suspense fallback={<PurseFallback side={side} />}>
            <purseChunk.Screen view={view} jlards={view.jlards} side={side} animating={animating} />
          </Suspense>
        </PanelErrorBoundary>
      )}
      {/* R1847000: the seat's starscape map, both seats' once its player has first traveled. */}
      {seat.starscape !== undefined && <StarscapeMap side={side} starscape={seat.starscape} />}
      <span className="piles">
        {/* R373: the rules' library is shown to players as the Deck. */}
        <Pile
          label={t("Deck")}
          regionId={animTestid.library(side)}
          testId={countId("library", side)}
          // R5705000: lit while a hand card with a listed Trade is dragged (only ever the viewer's own).
          glow={glowAttr(highlight, animTestid.library(side))}
          drop={highlight.dropPiles?.has(animTestid.library(side)) === true ? t("Trade") : undefined}
          count={seat.libraryCount}
          fatigue={seat.fatigueCount}
          animating={animating}
          {...deckBrowse(view, side, back)}
          back={back}
          riffle
        >
          <PileNotice key={notices.pile.get(side)?.entry} notice={notices.pile.get(side)} side={side} view={view} />
          {restingCount !== null && (
            <span className="pile-fatigue" data-testid={noticeTestid.fatigue(side)}>
              {t("Fatigue {count}", { count: formatNumber(restingCount) })}
            </span>
          )}
        </Pile>
        <Pile
          label={t("Graveyard")}
          regionId={animTestid.graveyard(side)}
          testId={countId("graveyard", side)}
          count={seat.graveyard.length}
          drop={highlight.dropPiles?.has(animTestid.graveyard(side)) === true ? t("Disenchant") : undefined}
          animating={animating}
          browse={{ kind: "pile", title: graveyardPlace(side), cards: seat.graveyard, view }}
          {...(side === "you" ? { plays: { highlight, onClick } } : {})}
        />
        <Pile
          label={t("Exile")}
          regionId={animTestid.exile(side)}
          testId={countId("exile", side)}
          count={seat.exile.length}
          animating={animating}
          browse={{ kind: "pile", title: exilePlace(side), cards: seat.exile, view }}
        />
      </span>
      {/* R98: a card mid-resolution is public and still itself, so it is shown rather than
          vanishing between its play and its graveyard. It is not a click target — `ClickTarget`
          has no member for the resolving zone, and nothing in `legalActions` points at one. */}
      {(seat.resolving ?? []).length > 0 && (
        <span className="resolving" data-testid={`resolving-${side}`}>
          {(seat.resolving ?? []).map((card) => (
            <Card
              key={card.instanceId}
              testId={testid.card(card.instanceId)}
              card={card}
              className="card-resolving"
              highlight={highlight}
              animating={animating}
            />
          ))}
        </span>
      )}
    </div>
  );
}

const SEAT_SLICED: ReadonlySet<string> = new Set(["highlight", "animating", "pops", "notices"] satisfies (keyof SeatProps)[]);

const CARD_PREFIX = testid.card("");
/** What the testids of the other regions start with: the zones, the cards' own controls, the hand cards and the control bar. */
const OTHER_REGIONS: readonly string[] = [
  "zone-",
  testid.switchPosition(""),
  testid.activate(""),
  testid.handCard(""),
  testid.endTurn,
  testid.offerDraw,
  testid.concede,
];

/**
 * #8852: whether a seat would draw what it drew. It draws its hero, tray, mana and piles, and any card resolving over it, so a
 * change counts unless it is only at elements known to be another region's (`OTHER_REGIONS`), or at a card on the field that
 * is neither this seat's resolving card nor its Heroic Power (whose button flashes with its card).
 */
export function sameSeatProps(prev: Readonly<SeatProps>, next: Readonly<SeatProps>): boolean {
  if (!sameButFor(prev, next, SEAT_SLICED)) return false;
  const { view, side } = next;
  if (!sameData(prev.pops.get(testid.hero(side)), next.pops.get(testid.hero(side)))) return false;
  if (!sameData(prev.notices.pile.get(side), next.notices.pile.get(side))) return false;
  const lit = changedHighlight(prev.highlight, next.highlight);
  if (lit === null) return false;
  const changed = [...changedAnimating(prev.animating, next.animating), ...lit];
  if (changed.length === 0) return true;
  const seat = sideView(view, side);
  const { power, powers = [] } = seat.hero;
  const own = new Set([...(seat.resolving ?? []), ...powers, ...(power === null ? [] : [power])].map((card) => testid.card(card.instanceId)));
  return changed.every((id) => (id.startsWith(CARD_PREFIX) ? !own.has(id) : OTHER_REGIONS.some((prefix) => id.startsWith(prefix))));
}

const Seat = memo(SeatPlate, sameSeatProps);

/**
 * #10510: the Jlards entries paint behind sized fallbacks while their chunks load: the same slot, the
 * same classes and testids, `aria-hidden` and content-free, so opening one moves no other row. A
 * chunk-load rejection shows the slot's retry UI instead, never a blank board.
 */

/** A seat's purse slot while its chunk loads. */
function PurseFallback({ side }: { side: Side }): ReactElement {
  return <span className="mana jl-purse" data-testid={`mana-${side}`} aria-hidden="true" />;
}

/** The shop's slot while its chunk loads: the dock beside the board, or the sheet's toggle in the bar. */
function ShopFallback({ docked }: { docked: boolean }): ReactElement {
  // The toggle's height is the stylesheet's own minimum (shop.css), inlined so the bar holds its row
  // before the chunk's CSS arrives; the dock's column is sized by board.css's grid either way.
  return docked ? (
    <div className="jl-dock" aria-hidden="true" />
  ) : (
    <button type="button" className="jl-shop-toggle" data-testid={jlardsTestid.toggle} aria-hidden="true" disabled style={{ minHeight: 44 }} />
  );
}

/** The premove strip's slot while its chunk loads: absolute over the field, so it holds no grid row. */
function StripFallback(): ReactElement {
  return <div className="jl-premoves" data-testid={jlardsTestid.premoves} aria-hidden="true" />;
}

/** A chunk-load rejection's retry in the slot the entry would have taken. */
function SlotRetry({ failure, className, testId }: { failure: PanelFailure; className: string; testId?: string }): ReactElement {
  return (
    <div className={className} role="alert" {...(testId === undefined ? {} : { "data-testid": testId })}>
      <button type="button" className="button-secondary" disabled={failure.busy} onClick={failure.retry}>
        {t("Try again")}
      </button>
    </div>
  );
}

/** A marks chunk's rejection retry, over the element the marks would have stood on. */
function MarksRetry({ failure }: { failure: PanelFailure }): ReactElement {
  return (
    <span className="jl-marks" role="alert">
      <button type="button" className="jl-mark" aria-label={t("Queued moves didn't load. Try again")} disabled={failure.busy} onClick={failure.retry} />
    </span>
  );
}

function ControlButton({
  control,
  testId,
  label,
  highlight,
  animating,
  confirm,
  turnState,
  pressed = false,
  title,
  onPress,
}: {
  control: BoardControl;
  testId: string;
  label: string;
  highlight: Highlight;
  animating?: AnimatingMap;
  /** `"armed"` while End turn is waiting for its confirming second click (B25). */
  confirm?: "armed";
  /** End-turn's physical housing state; this is presentation over engine-provided legality. */
  turnState?: "ready" | "waiting" | "queue" | "enemy" | "locked" | "over" | "mulligan";
  /** A dispatched turn-end stays visibly depressed until the next rendered view takes over. */
  pressed?: boolean;
  /** A tooltip, where the label is a short form of it (Offer draw while R36 blocks it). */
  title?: string;
  onPress: () => void;
}): ReactElement {
  const legal = isLegal(highlight, testId);
  return (
    <button
      type="button"
      className={cx("control", `control-${control}`, control === "end-turn" && "button-primary", control === "concede" && "button-danger")}
      data-testid={testId}
      title={title}
      data-legal={legalAttr(legal)}
      data-glow={glowAttr(highlight, testId)}
      data-confirm={confirm}
      data-turn-state={turnState}
      data-pressed={pressed ? "true" : undefined}
      data-selected={isSelected(highlight, testId) ? "true" : undefined}
      data-animating={animating?.get(testId)}
      aria-disabled={legal ? undefined : "true"}
      // BUILD M5-T4 `turnEnded` asserts the end-turn button is disabled, so the real attribute
      // goes on alongside `aria-disabled`. Either way an illegal control fires nothing.
      disabled={!legal}
      onClick={() => {
        if (!legal) return;
        onPress();
      }}
    >
      {label}
    </button>
  );
}

export default function Board({
  view,
  highlight = NO_HIGHLIGHT,
  movesLeft,
  enemyLabel,
  entranceMs,
  ownLabel,
  controlExtras,
  animating,
  animated,
  turnClock,
  endTurnLabel,
  matchStatus,
  matchStatusStays = false,
  turnNote,
  chipHostRef,
  boardRail,
  transportBelow = false,
  heroAside,
  boardNotices,
  market,
  showOfferDraw = true,
  sandDisabled = false,
  draining = false,
  onClick,
  onControl,
  emotes,
  portraits = null,
  wearCosmetics = false,
  deckCosmetics = null,
  loadouts = null,
}: BoardProps): ReactElement {
  const pops = popsFrom(view, animating, animated);
  // #6904: a selected GIGA card's placement target is the pad GigaPlacement draws at its four zones' midpoint, so the
  // field's zones read the highlight without the anchors' own zones (no ready glow, no click, no focus stop for it).
  const catalog = useContext(CatalogContext);
  const fieldHighlight = withoutGigaAnchors(highlight, gigaAnchorsOf(view, catalog, highlight));
  // #1598: the cards losing a keyword, read off the burst as the pops are (keywordLoss.ts).
  const keywordLosses = keywordLossesFrom(view, animating, animated);
  // #2435: the cards the burst has awakened, their Dormant seal broken (awakening.ts).
  const awakenings = awakeningsFrom(view, animating, animated);
  // R318: fatigue and a full library on a library pile, a full hand over a hand, as the pops are.
  const notices = noticesFrom(view, animating, animated);
  // Absent with nothing burned, so a step that burns nothing leaves the hand's props as they were (Hand.tsx, `sameHandProps`).
  const burnNotice = (side: Side): ReactElement | undefined => {
    const notice = notices.burn.get(side);
    return notice === undefined ? undefined : <BurnNotice key={notice.entry} notice={notice} side={side} view={view} />;
  };
  const yourHand: CardView[] | { count: number } = view.you.hand;
  const dragToPlay = useSetting("dragToPlay");
  const confirmEndTurn = useSetting("confirmEndTurn");
  const field = useRef<HTMLDivElement>(null);
  // "Turn 3": split around the number, so English keeps the two text nodes it always had.
  const [turnBefore = "", turnAfter = ""] = t("Turn {n}").split("{n}");

  // B25: the confirm is armed FOR a view. Any new view (the engine moved, the turn changed, an
  // animation caught up) is a different object, so it disarms without an effect.
  const [armedFor, setArmedFor] = useState<PlayerView | null>(null);
  const [pressedFor, setPressedFor] = useState<PlayerView | null>(null);
  const [logOpen, setLogOpen] = useState(false);
  // #5230: the turn's moves when `Game` says them; else the highlight's (a selection in flight lights only its zones or targets).
  const actionsRemain = movesLeft ?? hasMovesLeft(highlight);
  // Jlore Jlards (JJ9): on the other player's turn End turn may be queued, and a queued move can be taken back, so it asks nothing.
  const premoves = usePremoveBoard();
  const queuing = premoves?.queuing === true;
  const needsConfirm = confirmEndTurn && actionsRemain && !queuing;
  const armed = needsConfirm && armedFor === view;
  const pressed = pressedFor === view;
  const endTurnLegal = isLegal(highlight, testid.endTurn);
  const ownTurn = view.result === null && view.active === view.viewer;
  // R4734000: a finished game's End turn is its own state, so it never reads Enemy turn after a game.
  // R5770000: nobody's turn has started in the mulligan, so End turn is its own state for both seats.
  const endTurnState = view.result !== null ? "over" : view.phase === "mulligan" ? "mulligan" : !ownTurn ? (queuing && endTurnLegal ? "queue" : "enemy") : !endTurnLegal ? "locked" : actionsRemain ? "ready" : "waiting";
  // The plate's words, and End turn's housing's name (R7363002).
  const whose = turnWords(view);
  // R7329001: beside the turn plate End turn names no turn; upright on a phone it does (R4734000, R5770000).
  const plate = useTurnPlate();
  const endTurnWords = endTurnLabel ?? t("End turn");
  const sunk = endTurnState === "over" || endTurnState === "mulligan" || endTurnState === "enemy";
  // On the other player's turn: queued already, or yours to queue.
  const queueWords = premoves?.marks.has(testid.endTurn) === true ? t("End turn queued") : endTurnState === "queue" ? t("Queue end turn") : null;
  const endTurnText =
    queueWords ??
    (!sunk
      ? armed
        ? t("Confirm end turn")
        : endTurnWords
      : plate
        ? endTurnWords
        : turnWords(view));
  const offerDrawText = offerDrawControlText(view);
  // #2645: on a phone Friends is a row of ⋯'s menu (MatchMenu.tsx).
  const phoneBar = usePhoneBar();
  // #7906: upright on a phone the status line and the turn note float over the opponent's hand (`.board-float`).
  const upright = usePhonePortrait();
  // #7906: `null`: a status that comes and goes, not there now; the row is kept, empty.
  const statusLine =
    matchStatus === undefined ? null : (
      <div className="board-status" data-empty={matchStatus === null ? "true" : undefined}>
        {matchStatus}
      </div>
    );
  const turnLine = turnNote === undefined ? null : <span className="turn-plate-note">{turnNote}</span>;
  const statusFloats = upright && !matchStatusStays;
  // The menu is the seat's that opened it (a hotseat hand-over closes it); it and the shop are never open together.
  const [menuFor, setMenuFor] = useState<PlayerId | null>(null);
  const [marketOpen, setMarketOpen] = useState(false);
  const [shopOpen, setShopOpen] = useState(false);
  const menuOpen = menuFor === view.viewer;
  const openMenu = useCallback(
    (open: boolean): void => {
      setMenuFor(open ? view.viewer : null);
      if (open) {
        setMarketOpen(false);
        setShopOpen(false);
      }
    },
    [view.viewer],
  );
  const openMarket = useCallback((open: boolean): void => {
    setMarketOpen(open);
    if (open) {
      setMenuFor(null);
      setShopOpen(false);
    }
  }, []);
  // Jlore Jlards' shop: beside the board where there is a sidebar, else a sheet a button of the bar opens. A replay
  // reads it too, with nothing in `legal` to buy.
  const shopDocked = useShopDocked();
  const openShop = useCallback((open: boolean): void => {
    setShopOpen(open);
    if (open) {
      setMenuFor(null);
      setMarketOpen(false);
    }
  }, []);
  const shop = view.jlards === undefined ? null : { view, jlards: view.jlards, legal: market?.legal ?? NOTHING, onAction: market?.onAction ?? doNothing };
  // R1297000: the playmat and backdrop the viewer's half wears; R1834004: and the other half, from its
  // seat's loadout. A default adds no attribute and no element. R1833000: an unowned pick of the
  // viewer's own draws as the default.
  const wear: Wear = { seat: wearCosmetics ? view.viewer : null, deck: deckCosmetics, loadouts, viewer: view.viewer };
  const account = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const { opponentCosmetics } = useCardSettings();
  const slots = seatDeckCosmetics(view.you.player, wear, account, opponentCosmetics, owns);
  const theirSlots = seatDeckCosmetics(view.opponent.player, wear, account, opponentCosmetics, owns);
  const backdrop = slots.field === DEFAULT_CARD_COSMETICS.field ? undefined : slots.field;
  const table = slots.table === DEFAULT_CARD_COSMETICS.table ? undefined : slots.table;
  const theirBackdrop = theirSlots.field === DEFAULT_CARD_COSMETICS.field ? undefined : theirSlots.field;
  const theirTable = theirSlots.table === DEFAULT_CARD_COSMETICS.table ? undefined : theirSlots.table;

  // §9.9, R188: a board against the practice AI, which declines every draw offer at once, draws no Offer
  // draw (`showOfferDraw`), in the bar or ⋯'s menu. It only hides the control: the action stays legal.
  const offerDrawButton = (
    <ControlButton
      control="offer-draw"
      testId={testid.offerDraw}
      label={offerDrawText.label}
      title={offerDrawText.title}
      highlight={highlight}
      animating={animating}
      onPress={() => onControl?.("offer-draw")}
    />
  );
  // R36: while a declined offer blocks it, the control is dark, so a tap on it fires nothing and its hover
  // `title` is no use to a finger. The wrapper takes the tap (board.css lets it through the dead button on
  // a touch screen) and opens the title's own words in a bubble (BadgeBubble, #6988); the button, its
  // label, its `title` and its disabled press are as they were.
  const offerDraw = !showOfferDraw ? null : offerDrawText.title === undefined ? (
    offerDrawButton
  ) : (
    <BadgeBubble note={offerDrawText.title} className="control-tap" data-testid="offer-draw-tap">
      {offerDrawButton}
    </BadgeBubble>
  );
  const concede = (
    <ControlButton
      control="concede"
      testId={testid.concede}
      label={t("Concede")}
      highlight={highlight}
      animating={animating}
      onPress={() => onControl?.("concede")}
    />
  );

  function pressEndTurn(): void {
    if (needsConfirm && !armed) {
      setArmedFor(view);
      return;
    }
    setArmedFor(null);
    if (queuing) {
      onControl?.("end-turn");
      return;
    }
    setPressedFor(view);
    getAudioEngine().playSfx("endTurn");
    onControl?.("end-turn");
  }

  // R1200: while a Mayor acts every target is drawn at random, so the board says so.
  const randomTargets =
    view.randomTargets === true ? (
      <div className="random-targets" data-testid="random-targets" role="status">
        {t("Targets are random")}
      </div>
    ) : null;

  // R9625000: with the transport below the board, this is the board's first row, and first in the DOM, so Tab
  // order follows the screen; otherwise its last.
  const controlBar = (
    <div
      className="control-bar"
      aria-label={t("Controls")}
      // R7363002: with no End turn, the keyboard's focus waits on the bar itself.
      {...(transportBelow ? { role: "group", tabIndex: -1, [FOCUS_HOME]: "turn" } : {})}
    >
      {boardRail === undefined ? null : <div className="board-rail">{boardRail}</div>}
      {/* R9625000: an upright phone's replay has no turn to end, so none of the turn's controls are drawn. */}
      {transportBelow ? null : (
        <>
          {/* Whose turn, above End turn wherever the controls have a column of their own (board.css
              hides it on a phone held upright, where the shell's banner says it). The banner is the
              live region, so the turn's words stay out of the accessibility tree. R7329000: the
              route's note (practice's "The AI is thinking…", its own live region) is the plate's last
              line, and on a phone held upright it floats over the opponent's hand (`.board-float`, #7906). */}
          <div
            className="turn-plate"
            data-side={view.result !== null ? "over" : view.phase === "mulligan" ? "mulligan" : sideOf(view, view.active)}
          >
            <span className="turn-plate-number" aria-hidden="true">
              {turnBefore}
              {formatNumber(view.turn)}
              {turnAfter}
            </span>
            <span className="turn-plate-whose" aria-hidden="true">
              {whose}
            </span>
            {/* #7906: `null`: no note now; the line is kept, empty. */}
            {upright ? null : turnLine}
            {/* #7906: the result chip's place where the plate shows (Result.tsx): out of flow, over the plate. */}
            {plate ? <div className="turn-over" ref={chipHostRef} /> : null}
          </div>
          {statusFloats ? null : statusLine}
          {randomTargets}
          {/* R7363002: the keyboard's focus waits here while End turn is disabled. */}
          <div className="turn-mechanism" data-turn-state={endTurnState} role="group" aria-label={whose} tabIndex={-1} {...{ [FOCUS_HOME]: "turn" }}>
            <ControlButton
              control="end-turn"
              testId={testid.endTurn}
              label={endTurnText}
              highlight={highlight}
              animating={animating}
              confirm={armed ? "armed" : undefined}
              turnState={endTurnState}
              pressed={pressed}
              onPress={pressEndTurn}
            />
            {view.jlards === undefined || premoves === null ? null : (
              <PanelErrorBoundary load={premoveMarksChunk.load} fallback={(failure) => <MarksRetry failure={failure} />}>
                <Suspense fallback={null}>
                  <premoveMarksChunk.Screen at={testid.endTurn} />
                </Suspense>
              </PanelErrorBoundary>
            )}
            {/* `false` leaves the slot empty; null or undefined draws the view's snapshot. */}
            {turnClock ?? (view.clockMs !== null && <span className="clock turn-mechanism-clock">{formatClock(view.clockMs)}</span>)}
            {/* #7906: a phone's result chip's place (Result.tsx): out of flow, over End turn. */}
            {plate ? null : <div className="turn-over" ref={chipHostRef} />}
          </div>
          {market === undefined ? null : (
            <Marketplace view={view} legal={market.legal} onAction={market.onAction} open={marketOpen} onOpenChange={openMarket} />
          )}
        </>
      )}
      {shop === null || shopDocked ? null : (
        <PanelErrorBoundary load={shopSheetChunk.load} fallback={(failure) => <SlotRetry failure={failure} className="jl-shop-toggle" testId={jlardsTestid.toggle} />}>
          <Suspense fallback={<ShopFallback docked={false} />}>
            <shopSheetChunk.Screen {...shop} open={shopOpen} onOpenChange={openShop} />
          </Suspense>
        </PanelErrorBoundary>
      )}
      {/* Phones only (board.css): the log's own place on the board is hidden there. */}
      <button
        type="button"
        className="log-toggle"
        data-testid="log-toggle"
        aria-expanded={logOpen}
        aria-label={logOpen ? t("Hide the game log") : t("Show the game log")}
        title={t("Game log")}
        onClick={() => setLogOpen((open) => !open)}
      >
        <span className="log-toggle-icon" aria-hidden="true" />
      </button>
      {/* R7329000: nothing that ends the game sits beside End turn: those are ⋯'s rows, Concede last.
          The language is the settings' (R1916000). */}
      <MatchMenu
        open={menuOpen}
        onOpenChange={openMenu}
        dot={offerDraw !== null && offerDrawText.title !== undefined}
        glow={(offerDraw === null ? undefined : glowAttr(highlight, testid.offerDraw)) ?? glowAttr(highlight, testid.concede)}
        animating={(offerDraw === null ? undefined : animating?.get(testid.offerDraw)) ?? animating?.get(testid.concede)}
      >
        {offerDraw}
        {controlExtras}
        {phoneBar ? <FriendsButton placement="menu" /> : null}
        {concede}
      </MatchMenu>
      {phoneBar ? null : (
        <>
          {/* Task 2's mute, beside the gear that holds the rest of its controls: a fixed corner button
              sat on the practice HUD's Menu and the match bar's clock (integration). */}
          <AudioToggle className="audio-toggle--bar" />
          {/* #1831: friends, and chat with one, from the board, beside the gear. */}
          <FriendsButton placement="game" />
        </>
      )}
      <SettingsButton placement="game" />
    </div>
  );

  // For every card drawn below: R243's match-made definitions and field powers, #258's acting seat,
  // R1295000's wearer, R1297000's deck picks, R1834004's loadouts, #1598's keyword losses and #2435's
  // awakenings.
  return (
    <MatchCardsProvider view={view}>
      <ActingProvider view={view}>
      <WearerProvider seat={wear.seat} deck={deckCosmetics} loadouts={loadouts} viewer={view.viewer}>
      <KeywordLossProvider lost={keywordLosses}>
      <AwakeningProvider awake={awakenings}>
      <div
        className="board"
        data-testid={testid.board}
        data-phase={view.phase}
        data-turn={view.turn}
        data-active={sideOf(view, view.active)}
        data-viewer={view.viewer}
        data-backdrop={backdrop}
        data-their-backdrop={theirBackdrop}
        data-drag={dragToPlay ? "on" : "off"}
        data-log={logOpen ? "open" : undefined}
        data-shop={shop === null ? undefined : shopDocked ? "docked" : "sheet"}
        data-random-targets={view.randomTargets === true ? "" : undefined}
        data-premoves={premoves === null ? undefined : queuing ? "queuing" : "running"}
      >
        {backdrop === undefined ? null : <Backdrop field={backdrop} />}
        {theirBackdrop === undefined ? null : <Backdrop field={theirBackdrop} half="theirs" />}
        {transportBelow ? controlBar : null}
        <Seat
          view={view}
          side="opponent"
          highlight={highlight}
          animating={animating}
          onClick={onClick}
          onControl={onControl}
          pops={pops}
          notices={notices}
          emotes={emotes}
          portraits={portraits}
          entranceMs={entranceMs}
          aside={heroAside?.enemy}
          {...(enemyLabel === undefined ? {} : { heroLabel: enemyLabel })}
        />
        {/* R434: at the game's end the view shows the opponent's hand, and the row turns it face up. */}
        <Hand side="opponent" seat={view.opponent.player} hand={revealedOpponentHand(view) ?? view.opponent.hand} cap={view.opponent.handCap} marked={view.opponent.handMarked} seen={view.opponent.revealedHand} highlight={highlight} animating={animating} onClick={onClick} notice={burnNotice("opponent")} />

        {/* #3478: the hovered hand card's state lives in this provider, so a hover re-renders the
            field's zones and nothing else. The viewer's `Seat` sits between the field and the hand in
            `board.css`'s grid order, so it stands inside the provider too; it consumes no hover state
            and keeps today's rendering, exactly as if it stood outside. */}
        <HoveredHandCardProvider>
          <div className="field" aria-label={t("Field")} data-table={table} data-their-table={theirTable} ref={field}>
            {theirTable === undefined ? null : <span className="field-their-mat" aria-hidden="true" />}
            <SandSurface field={field} disabled={sandDisabled} table={table} theirTable={theirTable} />
            {/* R3348001: each half's playmat props, from its seat's raw slot (the default mat has props too). The viewer's own answer taps, quietly while the queue drains; the opponent's are still. */}
            <CornerProps mat={slots.table} half="yours" draining={draining} />
            <CornerProps mat={theirSlots.table} half="theirs" />
            {LANES.map((lane) => (
              <div className="lane" key={lane} data-lane={lane} data-lane-mark={laneMarkOf(view, lane) ?? undefined}>
                {laneMarkOf(view, lane) === "blackHole" && (
                  <span className="black-hole-count" data-testid={testid.blackHoleCount}>
                    {blackHoleCount(view)}
                  </span>
                )}
                {FIELD_ROWS.map((slot) => (
                  <Zone
                    key={`${slot.side}-${slot.row}`}
                    view={view}
                    side={slot.side}
                    row={slot.row}
                    lane={lane}
                    highlight={fieldHighlight}
                    animating={animating}
                    onClick={onClick}
                    pops={pops}
                  />
                ))}
              </div>
            ))}
            {/* #4995: a selected GIGA hand card's offered placements, over the zones they would take. */}
            <GigaPlacement view={view} highlight={highlight} onClick={onClick} />
            {view.jlards === undefined || premoves === null ? null : (
              <PanelErrorBoundary load={premoveStripChunk.load} fallback={(failure) => <SlotRetry failure={failure} className="jl-premoves" testId={jlardsTestid.premoves} />}>
                <Suspense fallback={<StripFallback />}>
                  <premoveStripChunk.Screen />
                </Suspense>
              </PanelErrorBoundary>
            )}
            {/* A group, so its name is allowed on a div that may hold no notice (axe aria-prohibited-attr, spec 38). */}
            <div className="board-notices" role="group" aria-label={t("Notices")}>
              {boardNotices}
              {transportBelow ? randomTargets : null}
            </div>
            {/* R9625000: the result chip's place with no End turn to draw it over: out of flow, at the field's foot. */}
            {transportBelow ? <div className="turn-over turn-over--field" ref={chipHostRef} /> : null}
          </div>

          <Seat view={view} side="you" highlight={highlight} animating={animating} onClick={onClick} onControl={onControl} pops={pops} notices={notices} emotes={emotes} portraits={portraits} entranceMs={entranceMs} aside={heroAside?.own} {...(ownLabel === undefined ? {} : { heroLabel: ownLabel })} />
          <Hand side="you" seat={view.you.player} hand={yourHand} cap={view.you.handCap} view={view} highlight={highlight} animating={animating} onClick={onClick} notice={burnNotice("you")} />
        </HoveredHandCardProvider>

        {upright && ((statusFloats && statusLine !== null) || turnLine !== null) ? (
          <div className="board-float">
            {statusFloats ? statusLine : null}
            {turnLine}
          </div>
        ) : null}

        {transportBelow ? null : controlBar}
        {shop !== null && shopDocked ? (
          <PanelErrorBoundary load={dockedShopChunk.load} fallback={(failure) => <SlotRetry failure={failure} className="jl-dock" />}>
            <Suspense fallback={<ShopFallback docked />}>
              <dockedShopChunk.Screen {...shop} />
            </Suspense>
          </PanelErrorBoundary>
        ) : null}

        <Log view={view} revealed={logOpen} />
      </div>
      </AwakeningProvider>
      </KeywordLossProvider>
      </WearerProvider>
      </ActingProvider>
    </MatchCardsProvider>
  );
}
