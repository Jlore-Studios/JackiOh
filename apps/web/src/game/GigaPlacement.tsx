// #4995: a playable GIGA card in hand lights all four zones of each offered placement, not
// only its anchor (SPEC §3.2). One green rounded oblong per offered anchor, measured from those
// zones' boxes exactly as `LanePick.tsx` measures its lanes, so it follows the layout and the
// second seat's flipped board. The oblong takes no hit (gigaPlacement.css).
// #6904: the placement's target is a pad at the midpoint of the four zones, not the anchor's
// corner cell. The pad is the one hit target of its placement: hover, click, keyboard focus and
// the drop land on it and play the card at its anchor (`targets.ts` maps its testid back to the
// anchor's zone), and `Board.tsx` takes the anchors' own zones out of the highlight while a GIGA
// card is selected. Client only (CLAUDE.md rule 7): the anchors come from `Highlight.glow`,
// never from re-deciding legality.

import { Fragment, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import type { PlayerView, Row } from "@jackioh/shared";

import { CatalogContext } from "./catalog.ts";
import { type Highlight } from "./contract.ts";
import type { ClickTarget } from "./contract.ts";
import { anchorOfTargetTestid, gigaAnchorsOf, gigaFootprintTestids, gigaTargetTestid, type GigaAnchor } from "./giga.ts";
import { LANE_PICK_OUTSET_PX, listenZoneHover, measureBoxes, type Box } from "./LanePick.tsx";
import "./gigaPlacement.css";

const TARGET_PAD = '[data-testid^="giga-target-"]';

/** #6904: the gap a target pad leaves inside its anchor zone's smaller side, so adjacent pads (a lane apart) never touch. */
export const GIGA_PAD_GAP_PX = 12;

/** The oblong over the 2×2 block a GIGA played at this anchor would take. */
export function gigaOblongTestid(row: Row, lane: number): string {
  return `giga-placement-${row}-${lane}`;
}

export { gigaTargetTestid };

function keyOf(anchor: GigaAnchor): string {
  return `${anchor.row}:${anchor.lane}`;
}

/** What one anchor's four zones measure: the oblong's box and the pad's. */
type Placed = { oblong: Box; pad: Box };

/** The oblongs and pads over every anchor whose four zones are all on the page. */
function boxesOf(anchors: readonly GigaAnchor[]): ReadonlyMap<string, Placed> {
  const out = new Map<string, Placed>();
  for (const anchor of anchors) {
    const placed = placeOfAnchor(gigaFootprintTestids("you", anchor));
    if (placed !== null) out.set(keyOf(anchor), placed);
  }
  return out;
}

/**
 * The union box of the anchor's four zones, pushed out by the oblong's outset, and the pad centred
 * on the union's midpoint (the outset is symmetric, so the midpoint is the zones' own). The pad is
 * a square a gap smaller than the zones' smaller side, so two pads a lane apart never touch.
 */
function placeOfAnchor(ids: readonly string[]): Placed | null {
  const boxes = measureBoxes(ids);
  if (boxes.size < ids.length) return null;
  const rects = [...boxes.values()];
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

function writeBox(node: HTMLElement, box: Box): void {
  node.style.left = `${box.left}px`;
  node.style.top = `${box.top}px`;
  node.style.width = `${box.width}px`;
  node.style.height = `${box.height}px`;
}

/** Measure every anchor's 2×2 block and write it onto its oblong and pad; hide anchors with no box yet. */
function positionPlacements(
  oblongs: ReadonlyMap<string, HTMLDivElement>,
  pads: ReadonlyMap<string, HTMLDivElement>,
  anchors: readonly GigaAnchor[],
): void {
  const boxes = boxesOf(anchors);
  for (const anchor of anchors) {
    const key = keyOf(anchor);
    const placed = boxes.get(key);
    for (const [node, box] of [
      [oblongs.get(key), placed?.oblong],
      [pads.get(key), placed?.pad],
    ] as const) {
      if (node === undefined) continue;
      if (box === undefined) {
        node.style.display = "none";
        continue;
      }
      node.style.display = "";
      writeBox(node, box);
    }
  }
}

/** The anchors `anchorsKey` names, so event listeners re-derive them without new dependencies. */
function anchorsOfKey(anchorsKey: string): GigaAnchor[] {
  if (anchorsKey === "") return [];
  const out: GigaAnchor[] = [];
  for (const key of anchorsKey.split(",")) {
    const [row, lane] = key.split(":");
    if ((row === "units" || row === "backrow") && lane !== undefined) {
      const laneNumber = Number(lane);
      if (Number.isInteger(laneNumber) && laneNumber >= 1) out.push({ row, lane: laneNumber });
    }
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
  const oblongs = useRef(new Map<string, HTMLDivElement>());
  const pads = useRef(new Map<string, HTMLDivElement>());

  // The boxes are measured after the commit and written straight onto the oblongs and pads, as
  // `LanePick.tsx` measures after its own commit: the zones stand in the committed DOM, so the
  // boxes are current on the paint that draws them. The write is imperative rather than state
  // because a sync setState here trips `react-hooks/set-state-in-effect` on new code, and new
  // entries in `eslint-suppressions.json` are banned (CLAUDE.md rule 15): `LanePick.tsx` passes
  // only through its grandfathered entry. The board can move under them without this
  // component rendering (a resize, an orientation change, a scroll), so those events
  // re-position too.
  useLayoutEffect(() => {
    positionPlacements(oblongs.current, pads.current, anchors);
  });
  useEffect(() => {
    const update = (): void => positionPlacements(oblongs.current, pads.current, anchorsOfKey(anchorsKey));
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    return () => {
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
    };
  }, [anchorsKey]);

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
        return (
          <Fragment key={key}>
            <div
              ref={(node) => {
                if (node === null) oblongs.current.delete(key);
                else oblongs.current.set(key, node);
              }}
              className="giga-placement-oblong"
              data-testid={gigaOblongTestid(anchor.row, anchor.lane)}
              data-active={active === key ? "true" : undefined}
              data-dim={active !== null && active !== key ? "true" : undefined}
              aria-hidden="true"
            />
            <div
              ref={(node) => {
                if (node === null) pads.current.delete(key);
                else pads.current.set(key, node);
              }}
              className="giga-placement-pad"
              data-testid={gigaTargetTestid(anchor.row, anchor.lane)}
              data-active={active === key ? "true" : undefined}
              role="button"
              tabIndex={0}
              aria-label={`GIGA placement: ${anchor.row} lanes ${anchor.lane} and ${anchor.lane + 1}`}
              onClick={() => onClick?.(target)}
              onKeyDown={(event) => {
                if (event.key !== "Enter" && event.key !== " ") return;
                event.preventDefault();
                onClick?.(target);
              }}
            />
          </Fragment>
        );
      })}
    </div>
  );
}
