// A GIGA permanent drawn across its four zones (SPEC §3.2, R3546004), or its whole side when it is
// wide too (R9762003). The engine marks only the anchor's view with `giga: true` and leaves the
// covered zones empty, so this module reads the mark off the view like the yellow glow:
// `gigaCellOf` names which of its cells a zone is — the anchor, a covered cell, or none — and
// `Zone.tsx` stamps it as `data-giga` for `board.css` to paint (CLAUDE.md rule 7).

import { GIGA_LANES, UNIT_ZONES, WIDE_LANES } from "@jackioh/engine/config";
import type { PlayerView, Row } from "@jackioh/shared";

import { hasKeyword } from "../wire/catalog.ts";
import { withMatchDefs, type CardLookup } from "./catalog.ts";
import { laneIndex, sideView, testid, type Highlight, type Side } from "./contract.ts";

export type GigaCell = "anchor" | "covered";

/** R3546000, R9762000: the lanes a GIGA card fills, every one of its side's when it is wide too. */
function gigaLanes(card: { wide?: true }): number {
  return card.wide === true ? UNIT_ZONES : GIGA_LANES;
}

/** The lanes the unit or backrow entry in this zone fills in both rows if it is GIGA, else none. */
function lanesFrom(view: PlayerView, side: Side, row: Row, lane: number): number {
  if (lane < 1) return 0;
  const seat = sideView(view, side);
  const entry = row === "units" ? seat.units[laneIndex(lane)] : seat.backrow[laneIndex(lane)];
  return entry?.giga === true ? gigaLanes(entry) : 0;
}

/** #4995: one offered placement of a GIGA card: the anchor lane L of its row, and the lanes it takes from there. */
export type GigaAnchor = { row: Row; lane: number; lanes?: number };

/**
 * #4995: the zones a GIGA played at `anchor` will take (SPEC §3.2), lane by lane: the anchor, the
 * other row's same lane, and both rows' next lanes, up to its `lanes`.
 */
export function gigaFootprint(anchor: GigaAnchor): GigaAnchor[] {
  const other: Row = anchor.row === "units" ? "backrow" : "units";
  return Array.from({ length: anchor.lanes ?? GIGA_LANES }, (_, at) => anchor.lane + at).flatMap((lane) => [
    { row: anchor.row, lane },
    { row: other, lane },
  ]);
}

/** #4995: the viewer-relative testids of the zones a GIGA played at `anchor` will take. */
export function gigaFootprintTestids(side: Side, anchor: GigaAnchor): string[] {
  return gigaFootprint(anchor).map((cell) => testid.zone(side, cell.row, cell.lane));
}

const ANCHOR_TESTID = /^zone-you-(units|backrow)-(\d+)$/;

/**
 * #4995: the offered GIGA anchor an offered zone testid names, or null. Plays land on the
 * viewer's own side, and `highlightFor` already scopes the offered anchors there, so only
 * `zone-you-…` testids answer.
 */
export function anchorOfTestid(id: string): GigaAnchor | null {
  const match = ANCHOR_TESTID.exec(id);
  if (match === null) return null;
  const row = match[1] as Row;
  const lane = Number(match[2]);
  if (!Number.isInteger(lane) || lane < 1) return null;
  return { row, lane };
}

/**
 * #4995: the lanes the hand card `instanceId` takes as the GIGA it is now, or null if it is none.
 * `CardView.keywords` is override-only (B5 E38): when it is set it answers alone, covering
 * hand-granted GIGA; otherwise the printed face answers, covering printed GIGA with no live override.
 */
export function gigaHandLanes(view: PlayerView, lookup: CardLookup | null, instanceId: string): number | null {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) return null;
  const found = hand.find((entry) => entry.instanceId === instanceId);
  if (found === undefined) return null;
  const printed = withMatchDefs(lookup, view.defs)?.(found.defId, found.radiant)?.def;
  const keywords = found.keywords ?? (found.radiant ? printed?.radiant : printed?.base)?.keywords;
  return keywords !== undefined && hasKeyword(keywords, "GIGA") ? gigaLanes(found) : null;
}

export function gigaCellOf(view: PlayerView, side: Side, row: Row, lane: number): GigaCell | null {
  if (lanesFrom(view, side, row, lane) > 0) return "anchor";
  for (let back = 0; back < lane; back += 1) {
    if (Math.max(lanesFrom(view, side, "units", lane - back), lanesFrom(view, side, "backrow", lane - back)) > back) return "covered";
  }
  return null;
}

/** #6904: the hit target pad at the midpoint of the zones a GIGA played at this anchor takes. */
export function gigaTargetTestid(row: Row, lane: number): string {
  return `giga-target-${row}-${lane}`;
}

const TARGET_TESTID = /^giga-target-(units|backrow)-(\d+)$/;

/** #6904: the anchor a target pad's testid names, or null. The pad maps back to that anchor's zone. */
export function anchorOfTargetTestid(id: string): GigaAnchor | null {
  const match = TARGET_TESTID.exec(id);
  if (match === null) return null;
  const lane = Number(match[2]);
  if (!Number.isInteger(lane) || lane < 1) return null;
  return { row: match[1] as Row, lane };
}

const HAND_CARD_PREFIX = "hand-card-";

/**
 * #6904: the anchors of the selected GIGA hand card's offered placements, read off `Highlight.glow`
 * (CLAUDE.md rule 7: never re-deciding legality); empty unless a GIGA card of the hand is selected.
 * A graveyard "Play" selection (`pile-play-<id>`) draws none: only a card picked up from the hand does.
 */
export function gigaAnchorsOf(view: PlayerView, lookup: CardLookup | null, highlight: Highlight | undefined): GigaAnchor[] {
  const lanes = [...(highlight?.selected ?? [])]
    .filter((id) => id.startsWith(HAND_CARD_PREFIX))
    .map((id) => gigaHandLanes(view, lookup, id.slice(HAND_CARD_PREFIX.length)))
    .find((taken) => taken !== null);
  if (lanes === undefined) return [];
  return [...(highlight?.glow ?? [])].flatMap((id) => {
    const anchor = anchorOfTestid(id);
    return anchor === null ? [] : [{ ...anchor, lanes }];
  });
}

/**
 * #6904: the highlight the field's zones read while a GIGA card is selected: the anchors' zones
 * are no longer targets (the pad at the block's midpoint is), so they leave `glow` and `legal`.
 * Any other highlight comes back as it is.
 */
export function withoutGigaAnchors(highlight: Highlight, anchors: readonly GigaAnchor[]): Highlight {
  if (anchors.length === 0) return highlight;
  const ids = new Set(anchors.map((anchor) => testid.zone("you", anchor.row, anchor.lane)));
  const keep = (set: ReadonlySet<string>): Set<string> => new Set([...set].filter((id) => !ids.has(id)));
  return {
    ...highlight,
    legal: keep(highlight.legal),
    ...(highlight.glow === undefined ? {} : { glow: keep(highlight.glow) }),
  };
}

/** R8389009, R9762003: which cell of a wide Unit's WIDE_LANES zones a unit zone is, as `gigaCellOf` names a GIGA's; a wide GIGA's anchor in the backrow is one too. */
export function wideCellOf(view: PlayerView, side: Side, row: Row, lane: number): GigaCell | null {
  if (lane < 1) return null;
  const { units, backrow } = sideView(view, side);
  if (row === "backrow") {
    const entry = backrow[laneIndex(lane)];
    return entry?.giga === true && entry.wide === true ? "anchor" : null;
  }
  const wideAt = (at: number): boolean => at >= 1 && units[laneIndex(at)]?.wide === true;
  if (wideAt(lane)) return "anchor";
  for (let back = 1; back < WIDE_LANES; back += 1) {
    if (wideAt(lane - back)) return "covered";
  }
  return null;
}
