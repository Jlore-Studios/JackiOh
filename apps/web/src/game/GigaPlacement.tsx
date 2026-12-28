// #4995: a playable GIGA card in hand lights all four zones of each offered placement, not
// only its anchor (SPEC §3.2). One green rounded oblong per offered anchor, measured from those
// zones' boxes exactly as `LanePick.tsx` measures its lanes, so it follows the layout and the
// second seat's flipped board. The oblong takes no hit (gigaPlacement.css).
// #8058: the oblongs and pads follow the board through the shared `useBoxes` follower
// (`cardBar.ts`, SPEC §10.10), so a shake moves them with the bars and the lane oblongs.
// #6904: the placement's target is a pad at the midpoint of the four zones, not the anchor's
// corner cell. The pad is the one hit target of its placement: hover, click, keyboard focus and
// the drop land on it and play the card at its anchor (`targets.ts` maps its testid back to the
// anchor's zone), and `Board.tsx` takes the anchors' own zones out of the highlight while a GIGA
// card is selected. Client only (CLAUDE.md rule 7): the anchors come from `Highlight.glow`,
// never from re-deciding legality.

import { Fragment, useContext, useEffect, useState, type CSSProperties, type ReactElement } from "react";

import { GIGA_LANES } from "@jackioh/engine/config";
import type { PlayerView, Row } from "@jackioh/shared";

import { CatalogContext } from "./catalog.ts";
import { type Highlight } from "./contract.ts";
import type { ClickTarget } from "./contract.ts";
import { anchorOfTargetTestid, gigaAnchorsOf, gigaFootprintTestids, gigaTargetTestid, type GigaAnchor } from "./giga.ts";
import { useBoxes } from "./cardBar.ts";
import { LANE_PICK_OUTSET_PX, listenZoneHover, type Box } from "./LanePick.tsx";
import "./gigaPlacement.css";

const TARGET_PAD = '[data-testid^="giga-target-"]';

/** #6904: the gap a target pad leaves inside its anchor zone's smaller side, so adjacent pads (a lane apart) never touch. */
export const GIGA_PAD_GAP_PX = 12;

/**
 * #7074: the least a pad's hit area spans each way on phone and coarse-pointer layouts, R2122000's
 * `--hit-min` as a number for the midpoint math below (the sheet names the same value).
 */
export const GIGA_HIT_MIN_PX = 44;

/** #7074: how far a pad's hit slop reaches past each of its sides, in CSS px, never negative. */
export type GigaSlop = { top: number; right: number; bottom: number; left: number };

/** #7074: how far two own boxes may overlap and still count as neighbours, `hitAreaProblems`' own slack (`e2e/support/hitAreas.ts`). */
const HIT_SLACK_PX = 0.5;

/**
 * #7074: each pad's hit slop toward a 44px box round its center (R2122000), clipped at the midpoint
 * to each neighbouring pad's own box ("two hit areas meet halfway"). The neighbour test and the
 * clip match `hitAreaProblems` exactly, so the slop and the probe agree by construction: slops never
 * overlap and never cover a neighbour's shown box. Pads whose own boxes overlap in both axes are no
 * neighbours (as the probe reads them), so coincident midpoints — `(units, L)` and `(backrow, L)`
 * footprints cover the same four zones — keep their full reach and the stable anchor order puts one
 * on top; one card's build offers one row (SPEC §3.2), so the board never shows both at once.
 */
export function hitSlopsOf(pads: ReadonlyMap<string, Box>): Map<string, GigaSlop> {
  const half = GIGA_HIT_MIN_PX / 2;
  const out = new Map<string, GigaSlop>();
  for (const [key, box] of pads) {
    const cx = box.left + box.width / 2;
    const cy = box.top + box.height / 2;
    let left = cx - half;
    let top = cy - half;
    let right = cx + half;
    let bottom = cy + half;
    for (const [otherKey, other] of pads) {
      if (otherKey === key) continue;
      const own = { left: box.left, top: box.top, right: box.left + box.width, bottom: box.top + box.height };
      const next = { left: other.left, top: other.top, right: other.left + other.width, bottom: other.top + other.height };
      const overX = Math.min(own.right, next.right) - Math.max(own.left, next.left);
      const overY = Math.min(own.bottom, next.bottom) - Math.max(own.top, next.top);
      if (overX > HIT_SLACK_PX && overY > HIT_SLACK_PX) continue;
      if (overY > 0 && next.right <= own.left + HIT_SLACK_PX) left = Math.max(left, (next.right + own.left) / 2);
      if (overY > 0 && next.left >= own.right - HIT_SLACK_PX) right = Math.min(right, (next.left + own.right) / 2);
      if (overX > 0 && next.bottom <= own.top + HIT_SLACK_PX) top = Math.max(top, (next.bottom + own.top) / 2);
      if (overX > 0 && next.top >= own.bottom - HIT_SLACK_PX) bottom = Math.min(bottom, (next.top + own.bottom) / 2);
    }
    out.set(key, {
      top: Math.max(0, box.top - top),
      right: Math.max(0, right - box.left - box.width),
      bottom: Math.max(0, bottom - box.top - box.height),
      left: Math.max(0, box.left - left),
    });
  }
  return out;
}

/** The oblong over the block a GIGA played at this anchor would take. */
export function gigaOblongTestid(row: Row, lane: number): string {
  return `giga-placement-${row}-${lane}`;
}

export { gigaTargetTestid };

function placementLabel({ row, lane, lanes = GIGA_LANES }: GigaAnchor): string {
  return `GIGA placement: ${row} lanes ${lane} ${lanes === GIGA_LANES ? "and" : "to"} ${lane + lanes - 1}`;
}

function keyOf(anchor: GigaAnchor): string {
  return `${anchor.row}:${anchor.lane}`;
}

/** What one anchor's zones measure: the oblong's box and the pad's. */
type Placed = { oblong: Box; pad: Box };

/**
 * The union box of the anchor's zones, pushed out by the oblong's outset, and the pad centered
 * on the union's midpoint (the outset is symmetric, so the midpoint is the zones' own). The pad is
 * a square a gap smaller than the zones' smaller side, so two pads a lane apart never touch.
 * Pure over the zone boxes `useBoxes` measured: an anchor with a zone missing from the page has
 * no placement yet.
 */
function placeOfAnchor(ids: readonly string[], zones: ReadonlyMap<string, Box>): Placed | null {
  const rects: Box[] = [];
  for (const id of ids) {
    const rect = zones.get(id);
    if (rect === undefined) return null;
    rects.push(rect);
  }
  const left = Math.min(...rects.map((rect) => rect.left)) - LANE_PICK_OUTSET_PX;
  const top = Math.min(...rects.map((rect) => rect.top)) - LANE_PICK_OUTSET_PX;
  const right = Math.max(...rects.map((rect) => rect.left + rect.width)) + LANE_PICK_OUTSET_PX;
  const bottom = Math.max(...rects.map((rect) => rect.top + rect.height)) + LANE_PICK_OUTSET_PX;
  const smallest = Math.min(...rects.map((rect) => Math.min(rect.width, rect.height)));
  const side = Math.max(0, smallest - GIGA_PAD_GAP_PX);
  const x = (left + right) / 2;
  const y = (top + bottom) / 2;
  return {
    oblong: { left, top, width: right - left, height: bottom - top },
    pad: { left: x - side / 2, top: y - side / 2, width: side, height: side },
  };
}

/** The oblongs and pads over every anchor whose zones are all on the page. */
function boxesOf(anchors: readonly GigaAnchor[], zones: ReadonlyMap<string, Box>): ReadonlyMap<string, Placed> {
  const out = new Map<string, Placed>();
  for (const anchor of anchors) {
    const placed = placeOfAnchor(gigaFootprintTestids("you", anchor), zones);
    if (placed !== null) out.set(keyOf(anchor), placed);
  }
  return out;
}

export default function GigaPlacement(props: {
  view: PlayerView;
  highlight?: Highlight;
  onClick?: (target: ClickTarget) => void;
}): ReactElement | null {
  const { view, highlight, onClick } = props;
  const lookup = useContext(CatalogContext);

  // Graveyard "Play" selections (`pile-play-<id>`) get no oblongs: only a card picked up from the hand does.
  const anchors = gigaAnchorsOf(view, lookup, highlight);
  const anchorsKey = anchors.map(keyOf).join(",");

  const [hovered, setHovered] = useState<string | null>(null);
  const [focused, setFocused] = useState<string | null>(null);

  // #8058: the pads and oblongs are `position: fixed`, so the zones are read in the viewport's
  // space, the `LanePick.tsx` shape (`useBoxes(document.body, idsKey, "viewport")`). The board
  // can move under them without this component rendering, and the shared follower re-measures
  // on every trigger (a commit, `resize`, `orientationchange`, a capture-phase `scroll`,
  // `BOARD_MOVED_EVENT`, motion start/end, `ResizeObserver`). The geometry derives from that
  // state during render, so no effect and no private listener remains.
  const zoneIdsKey = [...new Set(anchors.flatMap((anchor) => gigaFootprintTestids("you", anchor)))].join("|");
  const zones = useBoxes(document.body, zoneIdsKey, "viewport");
  const placed = boxesOf(anchors, zones);
  // #7074: the slop each pad's `::before` draws, re-split from the pads' own boxes whenever
  // the shared follower re-measures them.
  const slops = hitSlopsOf(new Map([...placed].map(([key, place]) => [key, place.pad] as const)));

  // Hover and focus are read off the pads, as `LanePick.tsx` reads its page's zones. Only the
  // anchor whose pad is under the pointer or focus lights its block alone; the rest dim beside it.
  useEffect(() => {
    if (anchorsKey === "") return undefined;
    const lit = new Set(anchorsKey.split(","));
    const anchorAt = (target: EventTarget | null): string | null => {
      if (!(target instanceof Element)) return null;
      const pad = target.closest(TARGET_PAD);
      if (pad === null) return null;
      const anchor = anchorOfTargetTestid(pad.getAttribute("data-testid") ?? "");
      if (anchor === null) return null;
      const key = keyOf(anchor);
      return lit.has(key) ? key : null;
    };
    return listenZoneHover(anchorAt, setHovered, setFocused);
  }, [anchorsKey]);

  if (anchors.length === 0) return null;
  const active = hovered ?? focused;
  return (
    <div className="giga-placement" data-testid="giga-placement">
      {anchors.map((anchor) => {
        const key = keyOf(anchor);
        const target: ClickTarget = { on: "zone", side: "you", row: anchor.row, lane: anchor.lane };
        const place = placed.get(key);
        if (place === undefined) return null;
        const slop = slops.get(key);
        return (
          <Fragment key={key}>
            <div
              className="giga-placement-oblong"
              data-testid={gigaOblongTestid(anchor.row, anchor.lane)}
              data-active={active === key ? "true" : undefined}
              data-dim={active !== null && active !== key ? "true" : undefined}
              aria-hidden="true"
              style={{
                translate: `${place.oblong.left}px ${place.oblong.top}px`,
                width: place.oblong.width,
                height: place.oblong.height,
              }}
            />
            <button
              type="button"
              className="giga-placement-pad"
              data-testid={gigaTargetTestid(anchor.row, anchor.lane)}
              data-active={active === key ? "true" : undefined}
              aria-label={placementLabel(anchor)}
              onClick={() => onClick?.(target)}
              style={{
                translate: `${place.pad.left}px ${place.pad.top}px`,
                width: place.pad.width,
                height: place.pad.height,
                "--giga-slop-top": `${slop?.top ?? 0}px`,
                "--giga-slop-right": `${slop?.right ?? 0}px`,
                "--giga-slop-bottom": `${slop?.bottom ?? 0}px`,
                "--giga-slop-left": `${slop?.left ?? 0}px`,
              } as CSSProperties}
            />
          </Fragment>
        );
      })}
    </div>
  );
}
