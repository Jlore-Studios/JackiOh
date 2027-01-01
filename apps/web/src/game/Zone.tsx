// Field zone view (SPEC §3; BUILD M5-T1). Play legality comes from the engine's `legalActions`.
// DragLayer hit-tests zones by testid; no drag handler belongs here.

import { Suspense, memo, useContext, useMemo, type ReactElement } from "react";

import type { PlayerView, Row } from "@jackioh/shared";

/** Missing flags from old fixtures or servers read as "not set", not a board crash. */
function flagAt(flags: { units: boolean[]; backrow: boolean[] } | undefined, row: Row, lane: number): boolean {
  if (flags === undefined) return false;
  const i = laneIndex(lane);
  return (row === "units" ? flags.units[i] : flags.backrow[i]) === true;
}

import Backrow from "./Backrow.tsx";
import { BadgeBubble } from "./badgeBubble.tsx";
import { sameAnimatingAt, sameButFor, sameCardsAt, sameMembers } from "./boardSlices.ts";
import Card, { isLegal, isSelected, sameData, type Pops } from "./Card.tsx";
import { sameHighlightAt } from "./cardHighlight.ts";
import { CatalogContext, type CardLookup } from "./catalog.ts";
import {
  NO_HIGHLIGHT,
  laneIndex,
  sideView,
  testid,
  type AnimatingMap,
  type ClickTarget,
  type Highlight,
  type Side,
} from "./contract.ts";
import { FlaggedName } from "../cards/FlaggedName.tsx";
import { listedFace } from "./faces.ts";
import { chainLinkOf, chainMarkOf } from "./geometry.ts";
import { gigaCellOf, wideCellOf } from "./giga.ts";
import { countedTestids, glowAttr } from "./glow.ts";
import { useHoveredHandCard } from "./hoveredHandCard.tsx";
import LockIcon from "./LockIcon.tsx";
import { TileAura } from "../fx/aura/TileAura.tsx";
import { PanelErrorBoundary } from "../failed/PanelErrorBoundary.tsx";
import { premoveMarksChunk } from "../jlards/jlardsChunks.ts";
import { MarksRetry } from "../jlards/slots.tsx";
import { usePremoveBoard } from "../jlards/usePremoves.ts";
import { getLocale, t, useLocale, type Locale } from "../i18n/i18n.ts";
import { zonePlace } from "./placeWords.ts";
import { rearsOf, setInZone } from "./twoMan.ts";
import { ZoneFrame } from "./ZoneFrame.tsx";

/** The queued moves' marks over one zone, fetched only where a queue board could mark them. */
function ZoneMarks({ at }: { at: string }): ReactElement | null {
  const board = usePremoveBoard();
  if (board === null) return null;
  return (
    <PanelErrorBoundary load={premoveMarksChunk.load} fallback={(failure) => <MarksRetry failure={failure} />}>
      <Suspense fallback={null}>
        <premoveMarksChunk.Screen at={at} />
      </Suspense>
    </PanelErrorBoundary>
  );
}

export type ZoneProps = {
  view: PlayerView;
  side: Side;
  row: Row;
  lane: number;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
  pops?: ReadonlyMap<string, Pops>;
};

/** The zone's accessible name, the same place words the pickers use (#8028). */
function zoneLabel(side: Side, row: Row, lane: number): string {
  return zonePlace(side, row, lane);
}

/**
 * What a held zone's icon says it waits for. B3.1 rule 6, R383: a backrow zone is held for the animated
 * card on its side that goes back to it (`UnitView.animated.home`), named as its face names it (it
 * stands on the field, so its name is public, CLAUDE.md rule 7); any other hold is R64's, for Reborn.
 */
function heldFor(
  lookup: CardLookup | null,
  view: PlayerView,
  side: Side,
  row: Row,
  lane: number,
  /** The reader's language (R711000); the ambient one when the caller leaves it out. */
  locale: Locale = getLocale(),
): { text: string; flaggedName: string | null } {
  const returning = row === "backrow" ? (sideView(view, side).units.find((unit) => unit?.animated?.home === lane) ?? null) : null;
  const face = returning === null ? null : listedFace(lookup, view, returning, locale);
  if (face === null) return { text: t("Held for a Reborn Unit"), flaggedName: null };
  return { text: t("Held for {name} to return", { name: face.name }), flaggedName: face.chinese === true ? face.name : null };
}

function Zone(props: ZoneProps): ReactElement {
  const lookup = useContext(CatalogContext);
  const { view, side, row, lane } = props;
  const seat = sideView(view, side);
  // #3478, #991, R583: the hovered hand card's preview rings this zone's cards. The hover state
  // lives in the board's context (hoveredHandCard.tsx), so a hover re-renders the zones and nothing
  // else; the counted set is added here, where it is drawn, not in `Board.tsx`.
  const hovered = useHoveredHandCard();
  const zoneHighlight = useMemo(() => {
    const base = props.highlight ?? NO_HIGHLIGHT;
    const counted = countedTestids(view, base, hovered);
    return counted.size === 0 ? props.highlight : { ...base, counted };
  }, [view, props.highlight, hovered]);
  const locked = flagAt(seat.locks, row, lane);
  // R64: a zone held for a dying Reborn unit takes no summon either, so it is drawn as held —
  // but it is not Locked, and only a lock gets `data-locked` (BUILD M5-T4 `locked`).
  const reserved = flagAt(seat.reserved, row, lane);
  // A language change rebuilds the hold's words, which `t` reads (R711000).
  const locale = useLocale();
  // #8678: the hold's words computed once per render and memoized on what they read: the bubble
  // draws them twice (its note and its title), and a hover re-render with the same view crosses no
  // face for either. The reserve/lock check is re-derived from the view inside, so the keys stay the
  // view's own inputs (react-hooks/preserve-manual-memoization keeps no derived value as a key).
  const held = useMemo(() => {
    const zone = sideView(view, side);
    if (!flagAt(zone.reserved, row, lane) || flagAt(zone.locks, row, lane)) return null;
    return heldFor(lookup, view, side, row, lane, locale);
  }, [lookup, view, side, row, lane, locale]);
  // R7770008: a tripwire stretched across this zone's row, public; a play into it Locks it.
  const wired = seat.tripwires?.includes(row) ?? false;
  // R7770010: a lane sigil on this zone's lane, either seat's, public.
  const sigil = [view.you, view.opponent].some((each) => each.laneSigils?.some((thrown) => thrown.lane === lane) ?? false);
  // R7770011, R8846000: a bulwark covering this zone, either seat's.
  const bulwark = [view.you, view.opponent].some(
    (each) =>
      each.bulwarks?.some((raised) => raised.zones.some((zone) => zone.player === seat.player && zone.row === row && zone.lane === lane)) ?? false,
  );

  const testId = testid.zone(side, row, lane);
  const legal = isLegal(props.highlight, testId);
  const selected = isSelected(props.highlight, testId);
  const target: ClickTarget = { on: "zone", side, row, lane };

  // Lanes are 1-based (`contract.ts`, matching the engine); the view's arrays are 0-based.
  const unit = row === "units" ? (seat.units[laneIndex(lane)] ?? null) : null;
  const backrow = row === "backrow" ? (seat.backrow[laneIndex(lane)] ?? null) : null;
  const rears = rearsOf(unit ?? backrow);
  // R10742012: a Trap set on a unit zone, or beside a Unit, lies there as a back to the other seat.
  const set = setInZone(seat, row, lane);
  const setFaces = set.map(({ card, behind }, at) => ({
    behind: behind === true,
    face: (
      <Backrow
        key={`set-${String(at)}`}
        entry={card}
        side={side}
        seat={seat.player}
        lane={lane}
        highlight={zoneHighlight}
        animating={props.animating}
        onClick={props.onClick}
        pops={props.pops}
      />
    ),
  }));
  const faces: ReactElement[] = setFaces.filter(({ behind }) => !behind).map(({ face }) => face);
  if (backrow !== null) {
    faces.push(
      <Backrow
        key="backrow"
        entry={backrow}
        side={side}
        seat={seat.player}
        lane={lane}
        highlight={zoneHighlight}
        animating={props.animating}
        onClick={props.onClick}
        pops={props.pops}
      />,
    );
  }
  // R3340000: a replacement in this lane is a new face with a new motion age, even when no empty view renders between them.
  for (const standing of unit === null ? rears : [unit, ...rears]) {
    faces.push(
      <Card
        key={standing.instanceId}
        testId={testid.card(standing.instanceId)}
        card={standing}
        unit={standing}
        switchTarget
        onField
        className={row === "backrow" ? "card-backrow" : undefined}
        target={{ on: "unit", instanceId: standing.instanceId, side, lane }}
        highlight={zoneHighlight}
        animating={props.animating}
        onClick={props.onClick}
        pops={props.pops?.get(testid.card(standing.instanceId))}
      />,
    );
  }
  faces.push(...setFaces.filter(({ behind }) => behind).map(({ face }) => face));
  const paired = faces.length > 1;
  return (
    <ZoneFrame
      testId={testId}
      side={side}
      row={row}
      lane={lane}
      label={zoneLabel(side, row, lane)}
      locked={locked}
      reserved={reserved}
      legal={legal}
      occupied={faces.length > 0}
      selected={selected}
      data={{
        "data-tripwire": wired ? "true" : undefined,
        "data-sigil": sigil ? "true" : undefined,
        "data-bulwark": bulwark ? "true" : undefined,
        "data-giga": gigaCellOf(view, side, row, lane) ?? undefined,
        "data-wide": wideCellOf(view, side, row, lane) ?? undefined,
        "data-chain": chainMarkOf(view, side, row, lane) ?? undefined,
        "data-pair": paired ? String(faces.length) : undefined,
        "data-glow": glowAttr(props.highlight, testId),
        "data-animating": props.animating?.get(testId),
      }}
      onPick={() => {
        props.onClick?.(target);
      }}
    >
      <TileAura view={view} side={side} row={row} lane={lane} highlight={zoneHighlight} animating={props.animating} />
      {locked && <LockIcon />}
      {wired && !locked && <span className="tripwire" title={t("Tripwire: a card played here Locks this zone")} aria-hidden="true" />}
      {sigil && <span className="lane-sigil" title={t("Sigil: hurts enemies and heals allies in this lane at each turn's end")} aria-hidden="true" />}
      {/* R8389010: a link drawn back to the Unit in the zone before it, in the same chain. */}
      {chainLinkOf(view, side, row, lane) && <span className="chain-link" data-testid={testid.chainLink(side, row, lane)} aria-hidden="true" />}
      {bulwark && <span className="bulwark" title={t("Bulwark: Units here are Vanilla until it fades")} aria-hidden="true" />}
      {held !== null && (
        <BadgeBubble
          note={<FlaggedName text={held.text} name={held.flaggedName} />}
          className="lock-icon reserved-icon"
          aria-label={t("Reserved zone")}
          title={held.text}
        />
      )}
      {/* R10343025: each card of a Two-Man pair stands in a seat of its own, a zone's box within the zone. */}
      {!paired
        ? faces
        : faces.map((face) => (
            <div key={face.key} className="zone pair-seat" data-side={side} data-row={row}>
              {face}
            </div>
          ))}
      {side === "you" && view.jlards !== undefined ? [testId, ...cardsIn(props).map(testid.card)].map((at) => <ZoneMarks key={at} at={at} />) : null}
    </ZoneFrame>
  );
}

/** The cards standing in the zone, each a `card-<id>` on the board: a unit, or a face-up card and the unit it is. */
function cardsIn({ view, side, row, lane }: ZoneProps): string[] {
  const seat = sideView(view, side);
  const set = setInZone(seat, row, lane).flatMap(({ card }) => (card === null || card.faceDown ? [] : [card.instanceId]));
  if (row === "units") {
    const unit = seat.units[laneIndex(lane)] ?? null;
    return [...(unit === null ? [] : [unit, ...rearsOf(unit)].map((standing) => standing.instanceId)), ...set];
  }
  const entry = seat.backrow[laneIndex(lane)] ?? null;
  if (entry === null || entry.faceDown) return set;
  const standing = entry.type === "Unit" ? (entry.unit ?? null) : null;
  return [...[entry, ...(standing === null ? [] : [standing]), ...rearsOf(entry)].map((card) => card.instanceId), ...set];
}

const ZONE_SLICED: ReadonlySet<string> = new Set(["highlight", "animating", "pops"] satisfies (keyof ZoneProps)[]);

/**
 * #8852: whether a zone would draw what it drew: the runner, the highlight and the pops count only at its own testid and at
 * its cards'. A selection counts whole, since a selected hand card's preview rings cards in any zone (`countedTestids`).
 */
export function sameZoneProps(prev: Readonly<ZoneProps>, next: Readonly<ZoneProps>): boolean {
  if (!sameButFor(prev, next, ZONE_SLICED)) return false;
  const zone = testid.zone(next.side, next.row, next.lane);
  const cards = cardsIn(next);
  return (
    sameMembers((prev.highlight ?? NO_HIGHLIGHT).selected, (next.highlight ?? NO_HIGHLIGHT).selected) &&
    sameAnimatingAt(prev.animating, next.animating, [zone]) &&
    sameHighlightAt(prev.highlight, next.highlight, { testId: zone, instanceId: undefined }) &&
    sameCardsAt(prev, next, cards, testid.card) &&
    cards.every((id) => sameData(prev.pops?.get(testid.card(id)), next.pops?.get(testid.card(id))))
  );
}

export default memo(Zone, sameZoneProps);
