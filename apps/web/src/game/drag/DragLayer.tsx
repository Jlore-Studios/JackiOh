// Pointer drag and targeting (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S9, B36-B39; R384, R510, R658).
// A press below the threshold stays a click; a drag lifts its interaction and releases through the
// usual target path. Window capture always sees pointer press/release, while bubble keys and menus
// let dialogs handle them. Nothing here decides a rule (CLAUDE.md rule 7) or sends until release.
// `drag-landing` keeps a played card out of the fan until a newer view arrives, so animation delay
// does not look like a refusal.

import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";

import type { ActionBody, CardView, PlayerView } from "@jackioh/shared";

import { getFxSettings, normalizeSpeed } from "../../fx/settings.ts";
import { readSettings } from "../../settings/index.ts";
import { IDLE, boardKeyOf, isBuilding, type Interaction } from "../actions.ts";
import { arrowCurve } from "../arrowCurve.ts";
import { currentCardMotion } from "../cardMotion.ts";
import { costDigits } from "../../cards/CardFace.tsx";
import { flaggedLang } from "../../cards/model.ts";
import { CatalogContext, MatchCardsProvider, useCardInfo, useCopiedDef, type CardLookup } from "../catalog.ts";
import { byTestid, sideOf, testid, type ClickTarget } from "../contract.ts";
import { useLiveFace } from "../faces.ts";
import { anchorOfTargetTestid, anchorOfTestid, gigaFootprintTestids, gigaHandLanes, gigaTargetTestid } from "../giga.ts";
import BlockedMark, { type Blocked } from "./BlockedMark.tsx";
import { dragCue } from "./cues.ts";
import { LANDING_CARD_TESTID, LANDING_TESTID, setLanding } from "./landing.ts";
import { stackUnder } from "./hitStack.ts";
import {
  DISENCHANT_DROP_TESTID,
  DRAG_THRESHOLD_PX,
  TRADE_DROP_TESTID,
  ghostTranslate,
  planDrag,
  resolveDrop,
  type DragPlan,
  type DropSpot,
} from "./model.ts";
import OptionDrag from "./OptionDrag.tsx";
import { lockedZoneAt, pickDropSpot, targetFromElement } from "./targets.ts";
import { DRAG_RETURN_MS, DRAG_TILT_SETTLE_MS, createTiltTracker, type TiltTracker } from "./tilt.ts";
import "./drag.css";

export type DragLayerProps = {
  view: PlayerView;
  legal: readonly ActionBody[];
  interaction: Interaction;
  onInteraction: (next: Interaction) => void;
  onAction: (body: ActionBody) => void;
  /**
   * R655: a press has just become a drag, once per lift. `Game` plays a lifted attacker's `attack`
   * hook from it; the drop, a cancel and the attack itself report nothing.
   */
  onLift?: (plan: DragPlan) => void;
  /** R5705000: a Trade dropped on the Deck that the engine refuses, with its reason; nothing is sent (R3768000). */
  onRefused?: (reason: string) => void;
  /** Jlore Jlards (JJ9): a play dropped now is queued, so its card stays in the hand and lands nowhere yet. */
  queuing?: boolean;
};

type Point = { x: number; y: number };
type Box = { x: number; y: number; size: number; width: number; height: number };
type ReticleShape = "ring" | "frame" | "pad";
type ArrowStop = { shape: "circle" | "box"; halfWidth: number; halfHeight: number };

type Press = { pointerId: number; start: Point; source: ClickTarget; testid: string; element: Element };

type Flight = {
  pointerId: number;
  plan: DragPlan;
  element: Element;
  pointer: Point;
  from: Point;
  touch: boolean;
  spot: DropSpot;
  reticle: Box | null;
  /** #3347: how far the ghost leans, in degrees: by how fast the pointer moves, flat once it rests. */
  tilt: number;
  /** #2924: `boardKeyOf` the board it was lifted on; `Game` drops the build once the board moves on. */
  liftedOn: string;
  /** Where the press that lifted it began. */
  pressedAt: Point;
  /** R8750000: the piles whose drop area holds the press, until the pointer leaves it; null until an area is drawn. */
  held: ReadonlySet<PileSpot> | null;
};

type PileSpot = Extract<DropSpot, { at: "deck" | "graveyard" }>["at"];

/** `released` is where the dragged card was when the pointer let go: the stand-in's flight starts there (#3347). */
type Landed = { instanceId: string; card: CardView | null; at: Point; released: Point; view: PlayerView };

/** #3347: a card let go over nothing, springing from where it was back to its place in the hand (`at`). */
type Returning = { instanceId: string; card: CardView | null; at: Point; dx: number; dy: number; ms: number; view: PlayerView };

const BOARD = '[data-testid="board"]';
/**
 * The longest a landed card waits for the board to catch up. A drop only ever sends an action the
 * engine listed, so the view always moves on; this only covers a refusal the client cannot see coming.
 */
const LANDING_TIMEOUT_MS = 4_000;
const RETICLE_MIN_PX = 44;
/** A hero ring hugs its health gem to avoid covering the nearby name and pile count. */
const HERO_GEM = ".hero-health";
const RETICLE_GEM_MARGIN_PX = 10;
const RETICLE_GEM_MIN_PX = 36;
const RETICLE_FRAME_OUTSET_PX = 6;
const ARROW_HEAD_PX = 30;
const ARROW_HEAD_HALF_WIDTH_PX = 19;
const ARROW_HEAD_NOTCH_PX = 9;
const ARROW_BEND_SHARE = 0.22;
const ARROW_BEND_MAX_PX = 90;
const ARROW_GLOW_BLUR_PX = 4;
/** The marching dots are this many copies of the shaft, each one quarter of a dash period on and shown for a quarter of the loop (drag.css; R3608000): a path moves by transform nowhere, so the march is steps of opacity. */
const PULSE_PHASES = [0, 1, 2, 3] as const;
const ARROW_GLOW_MARGIN_PX = 40;

function round(n: number): number {
  return Math.round(n * 10) / 10;
}

function centerOf(element: Element): Point | null {
  if (!element.isConnected) return null;
  const rect = element.getBoundingClientRect();
  return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
}

/** Heroes are ringed at their health gem; other targets are ringed at center. */
function reticleFor(spot: DropSpot, footprint: readonly string[] | null): Box | null {
  if (spot.at !== "target") return null;
  const element = byTestid(spot.testid);
  if (element === null) return null;
  const rect = element.getBoundingClientRect();
  if (footprint === null) {
    const gem = spot.testid.startsWith("hero-") ? element.querySelector(HERO_GEM) : null;
    const aim = gem === null ? rect : gem.getBoundingClientRect();
    const size =
      gem === null
        ? Math.max(RETICLE_MIN_PX, Math.min(rect.width, rect.height))
        : Math.max(RETICLE_GEM_MIN_PX, Math.max(aim.width, aim.height) + RETICLE_GEM_MARGIN_PX);
    return {
      x: aim.left + aim.width / 2,
      y: aim.top + aim.height / 2,
      size,
      width: rect.width,
      height: rect.height,
    };
  }
  // #4995: a dragged GIGA hand card's pad spans the hovered anchor's whole block.
  const rects: DOMRect[] = [];
  for (const id of footprint) {
    const zone = byTestid(id);
    if (zone === null) return null;
    rects.push(zone.getBoundingClientRect());
  }
  // `gigaFootprintTestids` always names a zone, so `rects` is never empty here.
  const left = Math.min(...rects.map((zone) => zone.left));
  const top = Math.min(...rects.map((zone) => zone.top));
  const right = Math.max(...rects.map((zone) => zone.right));
  const bottom = Math.max(...rects.map((zone) => zone.bottom));
  const width = right - left;
  const height = bottom - top;
  return {
    x: left + width / 2,
    y: top + height / 2,
    // Stryker disable next-line MethodExpression: a footprint is only ever drawn as a pad (a GIGA placement lifts a card ghost, never an arrow), which reads its width and height and never its size, and size follows width and height here, so the gate (`sameBox`) sees no other change either
    size: Math.max(RETICLE_MIN_PX, Math.min(width, height)),
    width,
    height,
  };
}

/**
 * #6904: a dragged GIGA hand card is dropped on its placement's target pad (the midpoint of the
 * four zones), not on the anchor's own zone. The plan's offered anchors (`zone-you-<row>-<lane>`,
 * read off `Highlight.glow`: CLAUDE.md rule 7) are swapped for their pads' testids, so
 * `pickDropSpot` and `resolveDrop` see the pad, which `targetFromElement` resolves to the same
 * anchor zone target, and the anchor's own cell takes no drop. Every other plan comes back as is.
 */
function withGigaPads(view: PlayerView, lookup: CardLookup | null, plan: DragPlan): DragPlan {
  // Stryker disable next-line ConditionalExpression,LogicalOperator: a play is always lifted from the hand (`planPlay`, `planContinue`) and every other plan from the field or a control, so either of the first two tests alone (or both with &&) answers the same, and no field or control id is a hand card's (`gigaHandLanes`); the tests hold the whole condition through its operators
  if (plan.kind !== "play" || plan.source.on !== "hand" || gigaHandLanes(view, lookup, plan.source.instanceId) === null) return plan;
  const dropTestids = new Set<string>();
  for (const id of plan.dropTestids) {
    const anchor = anchorOfTestid(id);
    dropTestids.add(anchor === null ? id : gigaTargetTestid(anchor.row, anchor.lane));
  }
  return { ...plan, dropTestids };
}

/**
 * #4995: the footprint a dragged GIGA hand card's pad spans over this spot, or null for
 * every other drag (CLAUDE.md rule 7: the anchors come from the offered drop set, never from
 * re-deciding legality — the spot is already one the plan offers). #6904: the spot is the
 * anchor's target pad now.
 */
function gigaPadFor(view: PlayerView, lookup: CardLookup | null, plan: DragPlan, spot: DropSpot): readonly string[] | null {
  // Stryker disable next-line ConditionalExpression,LogicalOperator: a play is always lifted from the hand (`planPlay`, `planContinue`) and every other plan from the field or a control, so either of the first two tests alone answers the same; a spot off any target has no testid, which names no pad (`anchorOfTargetTestid`), and no field plan's target is a pad; the tests hold the whole condition through its operators
  if (plan.kind !== "play" || plan.source.on !== "hand" || spot.at !== "target") return null;
  const anchor = anchorOfTargetTestid(spot.testid);
  if (anchor === null) return null;
  const lanes = gigaHandLanes(view, lookup, plan.source.instanceId);
  return lanes === null ? null : gigaFootprintTestids("you", { ...anchor, lanes });
}

const PILE_TESTIDS: Readonly<Record<PileSpot, string>> = { deck: TRADE_DROP_TESTID, graveyard: DISENCHANT_DROP_TESTID };

/** The pile's drawn drop area (Board.tsx). A replay board beside this one (Duos) lights none, so there is one. */
function dropArea(pile: PileSpot): Element | null {
  return document.querySelector(`[data-testid="${PILE_TESTIDS[pile]}"] > .pile-drop`);
}

function within(area: Element | null, point: Point): boolean {
  if (area === null) return false;
  const rect = area.getBoundingClientRect();
  return point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom;
}

/**
 * R8750000: a drop area reaches into the hand's top strip on a phone, so a press that began inside one
 * takes no drop there until the pointer has left it once: else a short drag of the card under it would
 * Disenchant that card, which cannot be undone.
 */
function heldPiles(flight: Flight, pointer: Point): Flight["held"] {
  // Once nothing holds the press, nothing does again: no more measuring on this drag's moves.
  if (flight.held !== null && flight.held.size === 0) return flight.held;
  const drawn = (["deck", "graveyard"] as const).filter((pile) => dropArea(pile) !== null);
  if (drawn.length === 0) return flight.held;
  const before = flight.held ?? new Set(drawn.filter((pile) => within(dropArea(pile), flight.pressedAt)));
  return new Set([...before].filter((pile) => within(dropArea(pile), pointer)));
}

function isValidSpot(plan: DragPlan, spot: DropSpot): boolean {
  if (spot.at === "target") return true;
  // R5705000: the Deck takes a listed Trade; a refused one reports its reason and is not a landing.
  if (spot.at === "deck") return plan.trade !== undefined && "action" in plan.trade;
  // R7760023: the Graveyard takes a listed Disenchant, as the Deck a Trade.
  if (spot.at === "graveyard") return plan.disenchant !== undefined && "action" in plan.disenchant;
  return spot.at === "board" && plan.freeDrop;
}

/** #7125: the spot as a render sees it: validity follows the spot and the plan, both fixed here. */
function sameSpot(a: DropSpot, b: DropSpot): boolean {
  if (a.at !== b.at) return false;
  // Stryker disable next-line ConditionalExpression,LogicalOperator: past the line above both spots are at the same place, so either test alone (or both with ||) answers the same, and two spots off any target both have no testid (undefined === undefined); the tests narrow the two for the type checker
  if (a.at === "target" && b.at === "target") {
    return a.testid === b.testid;
  }
  return true;
}

function sameBox(a: Box | null, b: Box | null): boolean {
  if (a === null || b === null) return a === b;
  return a.x === b.x && a.y === b.y && a.size === b.size && a.width === b.width && a.height === b.height;
}

/**
 * #7125: whether a flight renders exactly what is already drawn, so a move that only moves the
 * pointer skips `setDrawn` and the frame tick writes its position instead. Tilt and origin are
 * compared as the DOM sees them (`round`, as their render does): a finer difference paints no
 * differently, so it must not cost a render.
 */
function sameDrawn(a: Flight, b: Flight): boolean {
  return (
    sameSpot(a.spot, b.spot) &&
    sameBox(a.reticle, b.reticle) &&
    round(a.tilt) === round(b.tilt) &&
    // Stryker disable next-line ConditionalExpression: the frame tick writes every attribute the origin moves (`writeFlightPosition` recomputes `arrowGeometry` from the flight's own `from`) and a ghost draws no origin, so a move that only moves the origin paints the same with or without a render
    round(a.from.x) === round(b.from.x) &&
    // Stryker disable next-line ConditionalExpression: as the line above, for the origin's y
    round(a.from.y) === round(b.from.y)
  );
}

/** A card dropped on a Locked zone is refused with a mark where it landed (BlockedMark.tsx). */
export default function DragLayer(props: DragLayerProps): ReactElement {
  const [blocked, setBlocked] = useState<Blocked | null>(null);
  const clearBlocked = useCallback(() => setBlocked(null), []);
  return (
    <>
      <PlayDrag {...props} onBlocked={setBlocked} />
      <BlockedMark blocked={blocked} onDone={clearBlocked} />
      <OptionDrag />
    </>
  );
}

let blockedKey = 0;

function PlayDrag(props: DragLayerProps & { onBlocked: (blocked: Blocked) => void }): ReactElement | null {
  // Listeners read this ref so a mid-drag render does not drop the drag.
  const latest = useRef(props);
  useLayoutEffect(() => {
    latest.current = props;
  });
  // #4995: the catalog for the dragged card's printed GIGA keyword. The listeners below read
  // it off this ref, synced after every render (a commit always lands before the next event).
  const lookup = useContext(CatalogContext);
  const lookupRef = useRef(lookup);
  useEffect(() => {
    lookupRef.current = lookup;
  });

  const [drawn, setDrawn] = useState<Flight | null>(null);
  const [dropped, setDropped] = useState<Landed | null>(null);
  // A landed card leaves on a newer view or timeout, never after this layer.
  const landed = dropped !== null && dropped.view === props.view ? dropped : null;
  const [returning, setReturning] = useState<Returning | null>(null);

  // #3347: the spring home plays once, then is gone.
  useEffect(() => {
    if (returning === null) return undefined;
    const timer = setTimeout(() => setReturning(null), returning.ms);
    return () => clearTimeout(timer);
  }, [returning]);

  useEffect(() => {
    if (landed === null) return undefined;
    const timer = setTimeout(() => setDropped(null), LANDING_TIMEOUT_MS);
    return () => clearTimeout(timer);
  }, [landed]);

  // Keep the card out of the fan in the landing frame.
  useLayoutEffect(() => {
    setLanding(landed === null ? null : landed.instanceId, landed?.released);
  }, [landed]);

  useEffect(() => () => setLanding(null), []);

  useEffect(() => {
    const root = document.documentElement;
    let press: Press | null = null;
    let flight: Flight | null = null;
    let swallowClick = false;
    let tracker: TiltTracker | null = null;
    let tiltTimer: ReturnType<typeof setTimeout> | null = null;
    /** #7125: the flight the last render drew; the gate compares the next flight against this one, not the last event. */
    let shown: Flight | null = null;
    /** #7125: the latest pointer waiting for its frame write; stale moves are dropped. */
    let pendingPointer: Point | null = null;
    let raf: number | null = null;

    function clearTiltTimer(): void {
      // Stryker disable next-line ConditionalExpression: clearing no timer is a no-op (`clearTimeout` of nothing), and the timer is null either way after; the test narrows it for `clearTimeout`'s type
      if (tiltTimer === null) return;
      clearTimeout(tiltTimer);
      tiltTimer = null;
    }

    /**
     * #7125: one frame's position write for the flight in progress: the ghost's `translate`
     * exactly as its render sets it (`ghostTranslate`, unrounded; #7502: never `left`/`top`, which cost a layout per write), or every coordinate the arrow
     * paints, recomputed with the render's own `arrowGeometry`. Only nodes already drawn are
     * touched; a render that changes the shape re-syncs them itself.
     */
    function writeFlightPosition(ending: Flight, pointer: Point): void {
      if (ending.plan.arrow) {
        const svg = document.querySelector('[data-testid="drag-arrow"]');
        if (svg === null) return;
        const locked = ending.spot.at === "target" ? ending.reticle : null;
        const to = locked === null ? pointer : { x: locked.x, y: locked.y };
        const stop = locked === null ? null : arrowStop(locked, reticleShape(ending.spot, ending.plan.arrow));
        const geo = arrowGeometry(ending.from, to, stop);
        for (const path of svg.querySelectorAll("path")) path.setAttribute("d", geo.shaft);
        const head = svg.querySelector("polygon");
        if (head !== null && geo.tip !== null) head.setAttribute("points", geo.tip);
        // Stryker disable OptionalChaining: `DragArrow` always draws its gradient, glow and origin with the svg, and the tick only writes into an svg a render drew (the line above returns before one), so none of the three is ever missing; the `?.` is there for `querySelector`'s type
        const grad = svg.querySelector("linearGradient");
        grad?.setAttribute("x1", String(geo.grad.x1));
        grad?.setAttribute("y1", String(geo.grad.y1));
        grad?.setAttribute("x2", String(geo.grad.x2));
        grad?.setAttribute("y2", String(geo.grad.y2));
        const glow = svg.querySelector("filter");
        glow?.setAttribute("x", String(geo.glow.x));
        glow?.setAttribute("y", String(geo.glow.y));
        glow?.setAttribute("width", String(geo.glow.width));
        glow?.setAttribute("height", String(geo.glow.height));
        const origin = svg.querySelector("circle");
        origin?.setAttribute("cx", String(geo.origin.x));
        origin?.setAttribute("cy", String(geo.origin.y));
        // Stryker restore OptionalChaining
        return;
      }
      const ghost = document.querySelector('[data-testid="drag-ghost"]');
      if (ghost instanceof HTMLElement) {
        ghost.style.translate = ghostTranslate(pointer);
      }
    }

    /** #7125: the frame tick: the latest move wins, stale moves are dropped. */
    function flushPointer(): void {
      raf = null;
      const ending = flight;
      const pointer = pendingPointer;
      pendingPointer = null;
      // Stryker disable next-line ConditionalExpression,LogicalOperator: a frame is only ever scheduled with its pointer, and both the frame and the pointer are dropped (`cancelPointer`) wherever the flight ends, so neither is null when a frame runs; the tests narrow the two for the type checker
      if (ending === null || pointer === null) return;
      writeFlightPosition(ending, pointer);
    }

    /** #7125: one scheduled frame at a time; a render re-syncs the nodes and the tick continues. */
    function schedulePointer(): void {
      if (raf !== null) return;
      if (typeof window.requestAnimationFrame !== "function") {
        // A harness without a frame clock: write the latest pointer at once, still with no render.
        flushPointer();
        return;
      }
      raf = window.requestAnimationFrame(flushPointer);
    }

    function cancelPointer(): void {
      if (raf === null) return;
      window.cancelAnimationFrame(raf);
      raf = null;
      pendingPointer = null;
    }

    /** The ghost's centre on screen now, which rides above a finger, so it is not always where the pointer is. */
    function ghostCenter(): Point | null {
      const ghost = document.querySelector('[data-testid="drag-ghost"]');
      if (ghost === null) return null;
      const rect = ghost.getBoundingClientRect();
      // Not laid out (jsdom): no better place than the pointer's.
      // Stryker disable next-line LogicalOperator: a ghost is either laid out, both sides above zero (drag.css sizes it), or not at all, both zero, so either side alone answers the same
      return rect.width === 0 && rect.height === 0 ? null : centerOf(ghost);
    }

    /** jsdom lacks `elementsFromPoint`, so tests stub it on `document`. #6128: one hit test per event (`stackUnder`). */
    function hits(event: PointerEvent): readonly Element[] {
      // R2095000: a replay board (the Duos teammate's, beside this one) is no drop target of this
      // board's drag: its test ids repeat this board's own, so a card dropped on it does nothing.
      return stackUnder(event).filter((element) => element.closest('[data-replay="true"]') === null);
    }

    function spotAt(plan: DragPlan, event: PointerEvent, held: Flight["held"]): DropSpot {
      const spot = pickDropSpot(hits(event), plan.dropTestids);
      // R8750000: a held pile takes nothing, and nor does the board behind it, so the release sends nothing.
      return (spot.at === "deck" || spot.at === "graveyard") && held?.has(spot.at) === true ? { at: "outside" } : spot;
    }

    /**
     * #3347: a hand card let go over nothing springs back to its place in the fan. The sound plays at
     * any motion level; the spring only at "full" (reduced motion snaps it home, fx intensity off drops the flourish).
     */
    function sendHome(ending: Flight, from: Point): void {
      const { plan } = ending;
      // Stryker disable next-line ConditionalExpression,LogicalOperator: a play is always lifted from the hand (`planPlay`, `planContinue`) and every other plan from the field or a control, so either test alone (or both with &&) answers the same; the tests hold the whole condition through its operators
      if (plan.kind !== "play" || plan.source.on !== "hand") return;
      dragCue("returnToHand");
      if (currentCardMotion() !== "full") return;
      const slot = byTestid(plan.sourceTestid);
      const home = slot === null ? null : centerOf(slot);
      if (home === null) return;
      const { view } = latest.current;
      setReturning({
        instanceId: plan.source.instanceId,
        card: handCard(view, plan.source.instanceId),
        at: home,
        dx: round(from.x - home.x),
        dy: round(from.y - home.y),
        // R201: the viewer's effects speed divides it, as every other motion's.
        ms: Math.round(DRAG_RETURN_MS / normalizeSpeed(getFxSettings().speed)),
        view,
      });
    }

    /**
     * `consumed`: the release played, built on or refused the card; else it goes back where it came from.
     * `ending` is the flight in progress: only a flight is ever stopped, so it is never null here.
     */
    function stopDragging(ending: Flight, consumed: boolean): void {
      const left = ghostCenter() ?? ending.pointer;
      flight = null;
      press = null;
      tracker = null;
      shown = null;
      cancelPointer();
      clearTiltTimer();
      root.removeAttribute("data-dragging");
      try {
        if (ending.element.hasPointerCapture(ending.pointerId)) ending.element.releasePointerCapture(ending.pointerId);
      } catch {
        // jsdom has no pointer capture.
      }
      swallowClick = true;
      if (!consumed) sendHome(ending, left);
      setDrawn(null);
    }

    /** #2924: the board shows another turn, seat or viewer than the one the flight was lifted on. */
    function movedOn(ending: Flight): boolean {
      return boardKeyOf(latest.current.view) !== ending.liftedOn;
    }

    /**
     * Back to idle with nothing sent, or (R658) to the build a drag lifted again from its picks. A
     * press that never became a drag is simply forgotten.
     */
    function cancel(): void {
      if (flight === null) {
        press = null;
        return;
      }
      if (movedOn(flight)) {
        // R658, #2924: as a release would, it restores no build of a board Game has moved on from.
        stopDragging(flight, false);
        return;
      }
      const missed = flight.plan.missed ?? IDLE;
      stopDragging(flight, missed !== IDLE);
      latest.current.onInteraction(missed);
    }

    function onPointerDown(event: PointerEvent): void {
      if (flight !== null) {
        // A repeated pointer means its release was lost, so drop the stale drag.
        if (event.pointerId !== flight.pointerId) return;
        cancel();
      }
      swallowClick = false;
      if (press !== null && press.pointerId !== event.pointerId) return;
      press = null;

      if (event.button !== 0) return;
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (target.closest(BOARD) === null) return;
      const hit = targetFromElement(target);
      if (hit === null) return;
      const source = hit.target;
      const yours = (source.on === "unit" || source.on === "backrow") && source.side === "you";
      const building = isBuilding(latest.current.interaction);
      if (source.on !== "hand" && source.on !== "activate" && !yours && !building) return;
      if (!readSettings().dragToPlay) return;

      const element = target.closest(`[data-testid="${hit.testid.replace(/["\\]/g, "\\$&")}"]`) ?? target;
      press = {
        pointerId: event.pointerId,
        start: { x: event.clientX, y: event.clientY },
        source,
        testid: hit.testid,
        element,
      };
    }

    function onPointerMove(event: PointerEvent): void {
      if (flight !== null) {
        if (event.pointerId !== flight.pointerId) return;
        if (event.button === 2) {
          cancel();
          return;
        }
        const pointer = { x: event.clientX, y: event.clientY };
        const held = heldPiles(flight, pointer);
        const spot = spotAt(flight.plan, event, held);
        // #3347: only a card ghost leans, and only at "full": the tilt rides the pointer's speed.
        // Stryker disable next-line OptionalChaining: the tracker is set with the flight on its lift and cleared with it, so a flight in progress always has one
        const tilt = flight.plan.kind === "play" && currentCardMotion() === "full" ? (tracker?.move(pointer.x) ?? 0) : 0;
        flight = {
          ...flight,
          pointer,
          held,
          from: centerOf(flight.element) ?? flight.from,
          spot,
          reticle: reticleFor(spot, gigaPadFor(latest.current.view, lookupRef.current, flight.plan, spot)),
          tilt,
        };
        // Stryker disable next-line ConditionalExpression: the lift sets `shown` with the flight and only the drag's end clears it, so a flight in progress always has it; the test narrows it for `sameDrawn`'s type (the tests hold the gate through `sameDrawn`)
        if (shown !== null && sameDrawn(shown, flight)) {
          // #7125: only the pointer moved: the frame tick writes it, with no render.
          pendingPointer = pointer;
          schedulePointer();
        } else {
          // A render re-syncs the nodes, so a tick holding an older pointer is dropped.
          cancelPointer();
          shown = flight;
          setDrawn(flight);
        }
        clearTiltTimer();
        if (tilt !== 0) {
          // A pointer that stops sends no more moves, so a timer sets the ghost flat again.
          tiltTimer = setTimeout(() => {
            tiltTimer = null;
            if (flight === null) return;
            cancelPointer();
            flight = { ...flight, tilt: 0 };
            shown = flight;
            setDrawn(flight);
          }, DRAG_TILT_SETTLE_MS);
        }
        return;
      }

      if (press === null || event.pointerId !== press.pointerId) return;
      const traveled = Math.hypot(event.clientX - press.start.x, event.clientY - press.start.y);
      if (traveled < DRAG_THRESHOLD_PX) return;

      const { view, legal, interaction, onInteraction, onLift } = latest.current;
      const planned = planDrag(view, legal, interaction, press.source, press.testid);
      const plan = planned === null ? null : withGigaPads(view, lookupRef.current, planned);
      const element = press.element;
      const start = press.start;
      press = null;
      if (plan === null) return;

      onInteraction(plan.lifted);
      onLift?.(plan);
      if (plan.kind === "play") dragCue("pickUp");
      root.setAttribute("data-dragging", plan.kind);
      try {
        element.setPointerCapture(event.pointerId);
      } catch {
        // jsdom lacks pointer capture; an already-gone pointer cannot be captured.
      }

      const pointer = { x: event.clientX, y: event.clientY };
      // The drop areas are drawn by the render this lift asks for, so none holds the pointer yet.
      const spot = spotAt(plan, event, null);
      flight = {
        pointerId: event.pointerId,
        plan,
        element,
        pointer,
        from: centerOf(element) ?? start,
        touch: event.pointerType === "touch",
        spot,
        reticle: reticleFor(spot, gigaPadFor(view, lookupRef.current, plan, spot)),
        tilt: 0,
        liftedOn: boardKeyOf(view),
        pressedAt: start,
        held: null,
      };
      tracker = createTiltTracker(() => performance.now());
      tracker.move(pointer.x);
      setReturning(null);
      shown = flight;
      setDrawn(flight);
    }

    function onPointerUp(event: PointerEvent): void {
      if (flight !== null) {
        if (event.pointerId !== flight.pointerId) return;
        if (movedOn(flight)) {
          // R658, #2924: the board moved on and Game dropped the build, so this release sends and
          // restores nothing, as a click on the board it shows now sends nothing.
          stopDragging(flight, false);
          return;
        }
        const { view, legal, onInteraction, onAction, onBlocked, onRefused, queuing } = latest.current;
        const spot = spotAt(flight.plan, event, heldPiles(flight, { x: event.clientX, y: event.clientY }));
        const result = resolveDrop(view, legal, flight.plan, spot);
        const refused = result.action === undefined ? lockedZoneAt(hits(event), flight.plan) : null;
        const { plan } = flight;
        const reticle = reticleFor(spot, gigaPadFor(view, lookupRef.current, plan, spot));
        const at = reticle === null ? { x: event.clientX, y: event.clientY } : { x: reticle.x, y: reticle.y };
        const released = ghostCenter() ?? { x: event.clientX, y: event.clientY };
        // Played, or built on (a target still to pick), or refused: a card let go over nothing goes home.
        const placed = result.action !== undefined || (result.interaction !== IDLE && result.interaction !== plan.missed);
        stopDragging(flight, result.action !== undefined || result.interaction !== IDLE);
        onInteraction(result.interaction);
        // R5705000, R7760023: a drop notes only a refused Trade's or Disenchant's reason.
        if (result.notice !== undefined) onRefused?.(result.notice);
        if (refused !== null) {
          const rect = refused.zone.getBoundingClientRect();
          blockedKey += 1;
          onBlocked({
            key: blockedKey,
            testid: refused.testid,
            x: round(rect.left + rect.width / 2),
            y: round(rect.top + rect.height / 2),
            size: round(Math.min(rect.width, rect.height)),
          });
        }
        if (placed && plan.kind === "play") dragCue("drop");
        if (result.action !== undefined) {
          const card = plan.kind === "play" && plan.source.on === "hand" && queuing !== true ? handCard(view, plan.source.instanceId) : null;
          if (card !== null) {
            // R658: a play lifted again from its zone lands in that zone, not on the Cry's target.
            const zone = plan.missed?.stage === "playing" ? plan.missed.picked.zone : undefined;
            // R5238002: a zone of the other side (FvH #42) is that side's.
            const zoneBox = zone === undefined ? null : byTestid(testid.zone(zone.player === undefined ? "you" : sideOf(view, zone.player), zone.row, zone.lane));
            const settled = zoneBox === null ? null : centerOf(zoneBox);
            // #3347: where the effects layer flies a stand-in from, so the card the player let go of is
            // the one that flies on; the ghost keeps that place meanwhile (and goes to the tile only
            // when no flight will carry it: reduced motion, effects off).
            const flies = currentCardMotion() === "full";
            setDropped({ instanceId: card.instanceId, card, at: settled ?? (flies ? released : at), released, view });
          }
          onAction(result.action);
        }
        return;
      }
      if (press !== null && event.pointerId === press.pointerId) press = null;
    }

    function onPointerCancel(event: PointerEvent): void {
      if (flight !== null && event.pointerId === flight.pointerId) {
        cancel();
        return;
      }
      if (press !== null && event.pointerId === press.pointerId) press = null;
    }

    function onBlur(): void {
      cancel();
    }

    function onKeyDown(event: KeyboardEvent): void {
      swallowClick = false;
      if (event.key !== "Escape") return;
      if (flight !== null) {
        cancel();
        return;
      }
      press = null;
      if (latest.current.interaction.stage !== "idle") latest.current.onInteraction(IDLE);
    }

    function onContextMenu(event: MouseEvent): void {
      if (flight !== null) {
        event.preventDefault();
        cancel();
        return;
      }
      const target = event.target;
      if (!(target instanceof Element) || target.closest(BOARD) === null) return;
      // R2617000: a long press is the touch screen's hover. It cancels nothing, and its press stays,
      // so the finger can still move on into a drag.
      if ("pointerType" in event && event.pointerType === "touch") {
        event.preventDefault();
        return;
      }
      // The browser's menu can swallow the release (a Mac's Ctrl+click), so the press ends here.
      press = null;
      if (latest.current.interaction.stage === "idle") return;
      event.preventDefault();
      latest.current.onInteraction(IDLE);
    }

    function onClickCapture(event: MouseEvent): void {
      if (!swallowClick) return;
      swallowClick = false;
      event.stopPropagation();
      event.preventDefault();
    }

    /** Native HTML5 drag cancels pointer drag, so block it while tracking one. */
    function onDragStart(event: DragEvent): void {
      if (press === null && flight === null) return;
      const target = event.target;
      if (!(target instanceof Element) || target.closest(BOARD) === null) return;
      event.preventDefault();
    }

    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("pointermove", onPointerMove, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("pointercancel", onPointerCancel, true);
    window.addEventListener("click", onClickCapture, true);
    window.addEventListener("dragstart", onDragStart, true);
    window.addEventListener("blur", onBlur);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("contextmenu", onContextMenu);

    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("pointermove", onPointerMove, true);
      window.removeEventListener("pointerup", onPointerUp, true);
      window.removeEventListener("pointercancel", onPointerCancel, true);
      window.removeEventListener("click", onClickCapture, true);
      window.removeEventListener("dragstart", onDragStart, true);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("contextmenu", onContextMenu);
      if (flight !== null) {
        try {
          if (flight.element.hasPointerCapture(flight.pointerId)) flight.element.releasePointerCapture(flight.pointerId);
        } catch {
          // jsdom has no pointer capture.
        }
      }
      flight = null;
      press = null;
      tracker = null;
      shown = null;
      cancelPointer();
      clearTiltTimer();
      root.removeAttribute("data-dragging");
    };
  }, []);

  // #3347: the tile under a card ghost lifts to meet it, and one soft tick sounds as each is entered.
  const hovered =
    drawn !== null && drawn.plan.kind === "play" && !drawn.plan.arrow && drawn.spot.at === "target" ? drawn.spot.testid : null;
  useEffect(() => {
    if (hovered === null) return undefined;
    const tile = byTestid(hovered);
    tile?.setAttribute("data-drag-over", "true");
    dragCue("dragOver");
    return () => tile?.removeAttribute("data-drag-over");
  }, [hovered]);

  // R10184000: the landed card stays mounted while the next one is lifted: the effects layer marks it as its Spell burns
  // away, and a new node would come back unmarked.
  const landing =
    landed === null ? null : (
      <div key="landing" className="drag-layer drag-landing" data-testid={LANDING_TESTID} aria-hidden="true" style={{ pointerEvents: "none" }}>
        <MatchCardsProvider view={props.view}>
          <DragGhost
            testId={LANDING_CARD_TESTID}
            card={landed.card}
            instanceId={landed.instanceId}
            at={landed.at}
            touch={false}
            valid
            landing
          />
        </MatchCardsProvider>
      </div>
    );

  if (drawn === null) {
    if (landing !== null) return landing;
    if (returning === null) return null;
    return (
      <div className="drag-layer drag-returning" data-testid="drag-returning" aria-hidden="true" style={{ pointerEvents: "none" }}>
        <MatchCardsProvider view={returning.view}>
          <DragGhost
            testId="drag-returning-card"
            card={returning.card}
            instanceId={returning.instanceId}
            at={returning.at}
            touch={false}
            valid={false}
            returning={{ dx: returning.dx, dy: returning.dy, ms: returning.ms }}
          />
        </MatchCardsProvider>
      </div>
    );
  }

  const { plan, spot } = drawn;
  const valid = isValidSpot(plan, spot);
  const locked = spot.at === "target" ? drawn.reticle : null;
  const shape = reticleShape(spot, plan.arrow);

  return (
    <>
      {landing}
      <div
        className="drag-layer"
        data-testid="drag-layer"
        data-kind={plan.kind}
        aria-hidden="true"
        style={{ pointerEvents: "none" }}
      >
        {plan.arrow ? (
          <DragArrow
            from={drawn.from}
            to={locked === null ? drawn.pointer : { x: locked.x, y: locked.y }}
            sourceTestid={plan.sourceTestid}
            valid={valid}
            stop={locked === null ? null : arrowStop(locked, shape)}
          />
        ) : (
          <MatchCardsProvider view={props.view}>
            <DragGhost
              card={sourceCard(props.view, plan.source.instanceId)}
              instanceId={plan.source.instanceId}
              at={drawn.pointer}
              touch={drawn.touch}
              valid={valid}
              tilt={drawn.tilt}
            />
          </MatchCardsProvider>
        )}
        {spot.at === "target" ? (
          <Reticle testid={spot.testid} box={drawn.reticle} shape={shape} />
        ) : null}
      </div>
    </>
  );
}

/** A frame keeps a targeted card's name and stats readable; a pad marks a placement zone. */
function reticleShape(spot: DropSpot, arrow: boolean): ReticleShape {
  return spot.at !== "target" || !arrow ? "pad" : spot.testid.startsWith("card-") ? "frame" : "ring";
}

function arrowStop(box: Box, shape: ReticleShape): ArrowStop {
  return shape === "frame"
    ? {
        shape: "box",
        halfWidth: box.width / 2 + RETICLE_FRAME_OUTSET_PX,
        halfHeight: box.height / 2 + RETICLE_FRAME_OUTSET_PX,
      }
    : { shape: "circle", halfWidth: box.size / 2, halfHeight: box.size / 2 };
}

function handCard(view: PlayerView, instanceId: string): CardView | null {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) return null;
  return hand.find((card) => card.instanceId === instanceId) ?? null;
}

function sourceCard(view: PlayerView, instanceId: string): CardView | null {
  const inHand = handCard(view, instanceId);
  if (inHand !== null) return inHand;
  for (const entry of view.you.backrow) {
    if (entry !== null && !entry.faceDown && entry.instanceId === instanceId) return entry;
  }
  return null;
}

/** The ghost has no card testid, so it cannot be mistaken for the card it represents. */
function DragGhost(props: {
  card: CardView | null;
  instanceId: string;
  at: Point;
  touch: boolean;
  valid: boolean;
  landing?: boolean;
  testId?: string;
  /** #3347: degrees the ghost leans by its speed (0, flat, when it rests). */
  tilt?: number;
  /** #3347: the ghost springs from this offset, in pixels from `at`, to `at` (a card going back to its place in the hand). */
  returning?: { dx: number; dy: number; ms: number };
}): ReactElement {
  const info = useCardInfo(props.card?.defId ?? "", props.card?.radiant ?? false);
  const copied = useCopiedDef(props.card);
  // #3609: the face memoized on the card's object, so a pointer move, which draws the ghost anew, crosses
  // into the engine for none (faces.ts, `useLiveFace`).
  const model = useLiveFace(info, props.card, copied === undefined ? {} : { copied });
  const face = props.card === null ? null : model;
  const text = face === null ? info.text : face.text.full;
  const lang = flaggedLang(face?.chinese);
  const stats = face === null ? (info.attack === undefined || info.health === undefined ? null : { attack: info.attack, health: info.health }) : face.stats;
  // #7502: the position rides the standalone `translate` (compositor-only), apart from `transform`'s centering and tilt.
  // The spring-home ghost keeps `left`/`top`: its `drag-return` keyframes own `translate`.
  const style: CSSProperties & Record<`--${string}`, string> =
    props.returning === undefined ? { translate: ghostTranslate(props.at) } : { left: props.at.x, top: props.at.y };
  if (props.tilt !== undefined) style["--drag-tilt"] = `${round(props.tilt)}deg`;
  if (props.returning !== undefined) {
    style["--return-dx"] = `${props.returning.dx}px`;
    style["--return-dy"] = `${props.returning.dy}px`;
    style["--drag-return-ms"] = `${props.returning.ms}ms`;
  }
  return (
    <div
      className="drag-ghost"
      data-testid={props.testId ?? "drag-ghost"}
      data-returning={props.returning === undefined ? undefined : "true"}
      data-instance-id={props.instanceId}
      data-pointer={props.touch ? "touch" : "mouse"}
      data-valid={props.valid ? "true" : "false"}
      data-landing={props.landing === true ? "true" : undefined}
      data-radiant={props.card?.radiant === true ? "true" : undefined}
      style={style}
    >
      {props.card === null ? null : (
        <span className="drag-ghost-cost" data-tone={face?.cost.tone} data-digits={face === null ? undefined : costDigits(face.cost.text)}>
          {face === null ? props.card.cost : face.cost.text}
        </span>
      )}
      <span className="drag-ghost-name" lang={lang}>
        {face?.name ?? info.name}
      </span>
      {text === "" ? null : (
        <span className="drag-ghost-text" lang={lang}>
          {text}
        </span>
      )}
      {stats === null ? null : (
        <span className="drag-ghost-stats" aria-hidden="true">
          <span className="drag-ghost-attack" data-tone={face?.stats?.attackTone}>
            {stats.attack}
          </span>
          <span className="drag-ghost-health" data-tone={face?.stats?.healthTone}>
            {stats.health}
          </span>
        </span>
      )}
    </div>
  );
}

/**
 * #7125: every coordinate the arrow paints, so its render and its frame tick (which writes the
 * same attributes imperatively between renders) cannot drift apart: both read this one function.
 */
type ArrowGeometry = {
  shaft: string;
  /** Null when the arrow stops at a reticle (`stop`), so no head is painted. */
  tip: string | null;
  grad: { x1: number; y1: number; x2: number; y2: number };
  glow: { x: number; y: number; width: number; height: number };
  origin: { x: number; y: number };
};

function arrowGeometry(from: Point, to: Point, stop: ArrowStop | null): ArrowGeometry {
  const { length, cx, cy, ux, uy } = arrowCurve(from, to, ARROW_BEND_SHARE, ARROW_BEND_MAX_PX);

  const head = Math.min(ARROW_HEAD_PX, length);
  const cut = stop === null ? head - ARROW_HEAD_NOTCH_PX : Math.min(stopDistance(stop, ux, uy), length * 0.6);
  const endX = to.x - ux * cut;
  const endY = to.y - uy * cut;

  const baseX = to.x - ux * head;
  const baseY = to.y - uy * head;
  const notchX = to.x - ux * (head - ARROW_HEAD_NOTCH_PX);
  const notchY = to.y - uy * (head - ARROW_HEAD_NOTCH_PX);
  const leftX = baseX - uy * ARROW_HEAD_HALF_WIDTH_PX;
  const leftY = baseY + ux * ARROW_HEAD_HALF_WIDTH_PX;
  const rightX = baseX + uy * ARROW_HEAD_HALF_WIDTH_PX;
  const rightY = baseY - ux * ARROW_HEAD_HALF_WIDTH_PX;

  const shaft = `M ${round(from.x)} ${round(from.y)} Q ${round(cx)} ${round(cy)} ${round(endX)} ${round(endY)}`;
  const tip =
    stop === null
      ? [
          `${round(to.x)},${round(to.y)}`,
          `${round(leftX)},${round(leftY)}`,
          `${round(notchX)},${round(notchY)}`,
          `${round(rightX)},${round(rightY)}`,
        ].join(" ")
      : null;

  // Use screen space: an arrow-sized region collapses for straight arrows.
  const glowX = Math.min(from.x, to.x, cx) - ARROW_GLOW_MARGIN_PX;
  const glowY = Math.min(from.y, to.y, cy) - ARROW_GLOW_MARGIN_PX;
  const glowW = Math.max(from.x, to.x, cx) + ARROW_GLOW_MARGIN_PX - glowX;
  const glowH = Math.max(from.y, to.y, cy) + ARROW_GLOW_MARGIN_PX - glowY;

  return {
    shaft,
    tip,
    grad: { x1: round(from.x), y1: round(from.y), x2: round(to.x), y2: round(to.y) },
    glow: { x: round(glowX), y: round(glowY), width: round(glowW), height: round(glowH) },
    origin: { x: round(from.x), y: round(from.y) },
  };
}

function DragArrow(props: {
  from: Point;
  to: Point;
  sourceTestid: string;
  valid: boolean;
  stop: ArrowStop | null;
}): ReactElement {
  const geo = arrowGeometry(props.from, props.to, props.stop);

  return (
    <svg
      className="drag-arrow"
      data-testid="drag-arrow"
      data-from={props.sourceTestid}
      data-valid={props.valid ? "true" : "false"}
      width="100%"
      height="100%"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        {/* Along the arrow in screen space: dim at the source, full at the tip. */}
        <linearGradient
          id="drag-arrow-fade"
          gradientUnits="userSpaceOnUse"
          x1={geo.grad.x1}
          y1={geo.grad.y1}
          x2={geo.grad.x2}
          y2={geo.grad.y2}
        >
          <stop offset="0" className="drag-arrow-stop-tail" />
          <stop offset="1" className="drag-arrow-stop-tip" />
        </linearGradient>
        <filter
          id="drag-arrow-glow"
          filterUnits="userSpaceOnUse"
          x={geo.glow.x}
          y={geo.glow.y}
          width={geo.glow.width}
          height={geo.glow.height}
        >
          <feGaussianBlur in="SourceGraphic" stdDeviation={ARROW_GLOW_BLUR_PX} result="glow" />
          <feMerge>
            <feMergeNode in="glow" />
            <feMergeNode in="SourceGraphic" />
          </feMerge>
        </filter>
      </defs>
      <path className="drag-arrow-shadow" d={geo.shaft} />
      <g className="drag-arrow-lit" filter="url(#drag-arrow-glow)">
        <path className="drag-arrow-shaft" d={geo.shaft} />
        <path className="drag-arrow-core" d={geo.shaft} />
        {PULSE_PHASES.map((phase) => (
          <path key={phase} className="drag-arrow-pulse" data-phase={phase} d={geo.shaft} />
        ))}
        {geo.tip === null ? null : <polygon className="drag-arrow-head" points={geo.tip} />}
      </g>
      <circle className="drag-arrow-origin" cx={geo.origin.x} cy={geo.origin.y} r={7} />
    </svg>
  );
}

function stopDistance(stop: ArrowStop, ux: number, uy: number): number {
  if (stop.shape === "circle") return stop.halfWidth;
  const alongX = Math.abs(ux) < 1e-6 ? Infinity : stop.halfWidth / Math.abs(ux);
  const alongY = Math.abs(uy) < 1e-6 ? Infinity : stop.halfHeight / Math.abs(uy);
  return Math.min(alongX, alongY);
}

/** A frame keeps a targeted card's name and stats readable; a pad marks a placement zone. */
function Reticle(props: { testid: string; box: Box | null; shape: ReticleShape }): ReactElement {
  const { box } = props;
  // The position rides the standalone `translate` (compositor-only, the ghost/LanePick/GIGA
  // pattern), apart from `transform`'s centering; `.drag-reticle` sits at the layer's origin.
  const style: CSSProperties =
    box === null
      ? { display: "none" }
      : props.shape === "ring"
        ? { left: 0, top: 0, translate: `${box.x}px ${box.y}px`, width: box.size, height: box.size }
        : props.shape === "frame"
          ? {
              left: 0,
              top: 0,
              translate: `${box.x}px ${box.y}px`,
              width: box.width + 2 * RETICLE_FRAME_OUTSET_PX,
              height: box.height + 2 * RETICLE_FRAME_OUTSET_PX,
            }
          : { left: 0, top: 0, translate: `${box.x}px ${box.y}px`, width: box.width, height: box.height };
  return (
    <div
      className="drag-reticle"
      data-testid="drag-reticle"
      data-target={props.testid}
      data-shape={props.shape}
      style={style}
    />
  );
}
