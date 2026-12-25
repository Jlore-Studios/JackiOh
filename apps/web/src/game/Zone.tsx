// Field zone view (SPEC §3; BUILD M5-T1). Play legality comes from the engine's `legalActions`.
// DragLayer hit-tests zones by testid; no drag handler belongs here.

import { memo, useContext, useMemo, type ReactElement } from "react";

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
import Card, { cx, isLegal, isSelected, legalAttr, sameData, type Pops } from "./Card.tsx";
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
import { listedFace } from "./faces.ts";
import { chainLinkOf, chainMarkOf } from "./geometry.ts";
import { gigaCellOf, wideCellOf } from "./giga.ts";
import { countedTestids, glowAttr } from "./glow.ts";
import { useHoveredHandCard } from "./hoveredHandCard.tsx";
import LockIcon from "./LockIcon.tsx";
import { TileAura } from "../fx/aura/TileAura.tsx";
import { getLocale, t, useLocale, type Locale } from "../i18n/i18n.ts";
import { zonePlace } from "./placeWords.ts";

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
): string {
  const returning = row === "backrow" ? (sideView(view, side).units.find((unit) => unit?.animated?.home === lane) ?? null) : null;
  const face = returning === null ? null : listedFace(lookup, view, returning, locale);
  return face === null ? t("Held for a Reborn unit") : t("Held for {name} to return", { name: face.name });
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
  // WCAG 4.1.2 (#757): a zone the player may pick is a button, unless a card in it takes focus of
  // its own, which a button may not hold; otherwise it is a named group of what it holds.
  const role = legal && unit === null && backrow === null ? "button" : "group";

  return (
    <div
      className={cx("zone", `zone-${row}`, locked && "zone-locked", reserved && "zone-reserved")}
      data-testid={testId}
      data-side={side}
      data-row={row}
      data-lane={lane}
      data-locked={locked ? "true" : undefined}
      data-reserved={reserved ? "true" : undefined}
      data-tripwire={wired ? "true" : undefined}
      data-sigil={sigil ? "true" : undefined}
      data-bulwark={bulwark ? "true" : undefined}
      data-giga={gigaCellOf(view, side, row, lane) ?? undefined}
      data-wide={wideCellOf(view, side, row, lane) ?? undefined}
      data-chain={chainMarkOf(view, side, row, lane) ?? undefined}
      data-legal={legalAttr(legal)}
      data-glow={glowAttr(props.highlight, testId)}
      data-selected={selected ? "true" : undefined}
      data-animating={props.animating?.get(testId)}
      role={role}
      aria-disabled={legal ? undefined : "true"}
      aria-label={zoneLabel(side, row, lane)}
      tabIndex={legal ? 0 : undefined}
      onClick={() => {
        if (!legal) return;
        props.onClick?.(target);
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        // A key on a button inside the zone (a unit's "+n" fold, #6896) is that button's: `preventDefault` would cancel its click,
        // and a pick would target through it. The card's own root is a div, so its keys still fall through (R3821000).
        if (event.target instanceof HTMLButtonElement) return;
        event.preventDefault();
        if (!legal) return;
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
      {held !== null && <BadgeBubble note={held} className="lock-icon reserved-icon" aria-label={t("Reserved zone")} title={held} />}
      {/* R3340000: a replacement in this lane is a new face with a new motion age, even when no empty view renders between them. */}
      {unit !== null && (
        <Card
          key={unit.instanceId}
          testId={testid.card(unit.instanceId)}
          card={unit}
          unit={unit}
          switchTarget
          onField
          target={{ on: "unit", instanceId: unit.instanceId, side, lane }}
          highlight={zoneHighlight}
          animating={props.animating}
          onClick={props.onClick}
          pops={props.pops?.get(testid.card(unit.instanceId))}
        />
      )}
      {row === "backrow" && (
        <Backrow
          entry={backrow}
          side={side}
          seat={seat.player}
          lane={lane}
          highlight={zoneHighlight}
          animating={props.animating}
          onClick={props.onClick}
          pops={props.pops}
        />
      )}
    </div>
  );
}

/** The cards standing in the zone, each a `card-<id>` on the board: a unit, or a face-up card and the unit it is. */
function cardsIn({ view, side, row, lane }: ZoneProps): string[] {
  const seat = sideView(view, side);
  if (row === "units") {
    const unit = seat.units[laneIndex(lane)] ?? null;
    return unit === null ? [] : [unit.instanceId];
  }
  const entry = seat.backrow[laneIndex(lane)] ?? null;
  if (entry === null || entry.faceDown) return [];
  const standing = entry.type === "Unit" ? (entry.unit ?? null) : null;
  return standing === null ? [entry.instanceId] : [entry.instanceId, standing.instanceId];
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
