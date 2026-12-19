// A GIGA permanent drawn across its four zones (SPEC §3.2, R3546004). The engine marks only the
// anchor's view with `giga: true` and leaves the three covered zones empty, so this module reads
// the mark off the view like the yellow glow: `gigaCellOf` names which of the four cells a zone
// is — the anchor, a covered cell, or none — and `Zone.tsx` stamps it as `data-giga` for
// `board.css` to paint (CLAUDE.md rule 7).

import { WIDE_LANES } from "@jackioh/engine/config";
import type { PlayerView, Row } from "@jackioh/shared";

import { hasKeyword } from "../wire/catalog.ts";
import { withMatchDefs, type CardLookup } from "./catalog.ts";
import { laneIndex, sideView, testid, type Highlight, type Side } from "./contract.ts";

export type GigaCell = "anchor" | "covered";

/** Whether the unit or backrow entry in this zone carries the GIGA mark. */
function marked(view: PlayerView, side: Side, row: Row, lane: number): boolean {
  if (lane < 1) return false;
  const seat = sideView(view, side);
  const entry = row === "units" ? seat.units[laneIndex(lane)] : seat.backrow[laneIndex(lane)];
  return entry !== null && entry !== undefined && entry.giga === true;
}

/** #4995: one offered placement of a GIGA card: the anchor lane L of its row. */
export type GigaAnchor = { row: Row; lane: number };

/**
 * #4995: the four zones a GIGA played at `anchor` will take (SPEC §3.2): the anchor, the other
 * row's same lane, and both rows' lane L+1.
 */
export function gigaFootprint(anchor: GigaAnchor): GigaAnchor[] {
  const other: Row = anchor.row === "units" ? "backrow" : "units";
  return [anchor, { row: other, lane: anchor.lane }, { row: anchor.row, lane: anchor.lane + 1 }, { row: other, lane: anchor.lane + 1 }];
}

/** #4995: the viewer-relative testids of the four zones a GIGA played at `anchor` will take. */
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
 * #4995: whether the hand card `instanceId` is a GIGA now. `CardView.keywords` is override-only
 * (B5 E38): when it is set it answers alone, covering hand-granted GIGA; otherwise the printed
 * face answers, covering printed GIGA with no live override.
 */
export function isGigaHandCard(view: PlayerView, lookup: CardLookup | null, instanceId: string): boolean {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) return false;
  const found = hand.find((entry) => entry.instanceId === instanceId);
  if (found === undefined) return false;
  if (found.keywords !== undefined) return hasKeyword(found.keywords, "GIGA");
  const printed = withMatchDefs(lookup, view.defs)?.(found.defId, found.radiant)?.def;
  if (printed === undefined) return false;
  const face = found.radiant ? printed.radiant : printed.base;
  return hasKeyword(face.keywords, "GIGA");
}

export function gigaCellOf(view: PlayerView, side: Side, row: Row, lane: number): GigaCell | null {
  if (marked(view, side, row, lane)) return "anchor";
  const other: Row = row === "units" ? "backrow" : "units";
  if (marked(view, side, other, lane) || marked(view, side, "units", lane - 1) || marked(view, side, "backrow", lane - 1)) {
    return "covered";
  }
  return null;
}

/** #6904: the hit target pad at the midpoint of the four zones a GIGA played at this anchor takes. */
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
  const selected = [...(highlight?.selected ?? [])].filter((id) => id.startsWith(HAND_CARD_PREFIX));
  if (!selected.some((id) => isGigaHandCard(view, lookup, id.slice(HAND_CARD_PREFIX.length)))) return [];
  return [...(highlight?.glow ?? [])].map((id) => anchorOfTestid(id)).filter((anchor): anchor is GigaAnchor => anchor !== null);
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

/**
 * R8389009: a wide Unit drawn across its unit zones (R5865215). The engine marks only the anchor's view
 * `wide: true`, standing it in WIDE_LANES zones from there and leaving the others empty; `wideCellOf`
 * names which a unit zone is, as `gigaCellOf` does for a GIGA, for `Zone.tsx` to stamp as `data-wide`.
 */
export function wideCellOf(view: PlayerView, side: Side, row: Row, lane: number): GigaCell | null {
  if (row !== "units" || lane < 1) return null;
  const units = sideView(view, side).units;
  const wideAt = (at: number): boolean => at >= 1 && units[laneIndex(at)]?.wide === true;
  if (wideAt(lane)) return "anchor";
  for (let back = 1; back < WIDE_LANES; back += 1) {
    if (wideAt(lane - back)) return "covered";
  }
  return null;
}
