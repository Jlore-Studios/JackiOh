// R10185000: your drawn card crosses from your deck to your hand as a card, turning face up and growing large
// enough to read on the way. A visual layer like the showcase (CLAUDE.md rule 7): click-through, over the board,
// above the effects layer and under the prompts. It starts on the runner's `start` of an entry the queue marked
// (`drawRevealEntries`) and never answers the queue, so it holds nothing back (R200): it plays on past the entry
// into the next moments of play. Several cards fly at once, each standing over from the one before.
//
// The card's slot in the hand, once the board shows it, stays unseen (opacity 0, so it still takes the pointer and
// the focus) until the card lands. Timers end each flight, never `animationend`, which a browser that draws no
// frame never fires (#8546); no slot stays unseen after a flight ends, is cut or unmounts. A press ends every
// flight at once and reaches its target; so do the pointer or the focus on an unseen slot, the queue's drain and
// reset, a result, a hand-over and the card leaving the hand. It hears no key (R2126000): the layer is
// click-through and a key does what it did.
//
// The motion is `translate` and `scale` alone, on the compositor, and each leg measures the page once.

import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactElement,
} from "react";
import { createPortal } from "react-dom";

import type { CardView, PlayerView } from "@jackioh/shared";

import { CardBack, CardFace } from "../cards/index.ts";
import { TheirCopy } from "../cards/loadouts.ts";
import { getFxSettings } from "../fx/settings.ts";
import { useLocale } from "../i18n/i18n.ts";
import { type AnimationQueue, animTestid, type RunnerSignal } from "./animations.ts";
import { CatalogContext } from "./catalog.ts";
import { DRAW_REVEAL_FAN_SHARE, DRAW_REVEAL_GAP_PX } from "./config.ts";
import { testid } from "./contract.ts";
import { drawRevealTimes, freePlace, type DrawRevealTimes } from "./drawReveal.ts";
import { namedFace } from "./faces.ts";
import { useSeatDeckCosmetics, useTheirLoadout, useWearerSeat } from "./wearer.ts";

import "./drawReveal.css";

export const DRAW_REVEAL_TESTID = "draw-reveal";
/** The attribute on a hand slot whose card is still flying to it (drawReveal.css). */
export const DRAW_REVEAL_SLOT_ATTRIBUTE = "data-draw-reveal";

export type DrawRevealProps = {
  /** The newest view, which holds the drawn card's face. */
  view: PlayerView;
  /** The view the board is showing, whose hand has the card's slot once it swaps. */
  shown: PlayerView;
  queue: AnimationQueue;
  /** The game's root, where the deck pile and the hand stand. */
  host: HTMLElement | null;
};

type Flight = { key: number; instanceId: string; viewer: PlayerView["viewer"]; place: number; times: DrawRevealTimes };

/** `out` leaves the deck and holds to be read, `home` flies to the hand, `landed` waits there for its slot. */
type Phase = "out" | "home" | "landed";

function handCardOf(view: PlayerView, instanceId: string): CardView | null {
  const hand = view.you.hand;
  return Array.isArray(hand) ? (hand.find((card) => card.instanceId === instanceId) ?? null) : null;
}

/** Whether a flight is still the viewer's to see: its seat still holds the device and its card the hand. */
function flies(flight: Flight, view: PlayerView): boolean {
  return flight.viewer === view.viewer && handCardOf(view, flight.instanceId) !== null;
}

export default function DrawReveal({ view, shown, queue, host }: DrawRevealProps): ReactElement | null {
  const [flights, setFlights] = useState<readonly Flight[]>([]);
  const counter = useRef(0);

  const end = useCallback((key: number) => setFlights((now) => now.filter((flight) => flight.key !== key)), []);
  const endAll = useCallback(() => setFlights((now) => (now.length === 0 ? now : [])), []);

  // Subscribed before Game feeds this view's events (a child's layout effects run first), as the showcase is.
  useLayoutEffect(() => {
    const unsubscribe = queue.subscribeSignals((signal: RunnerSignal) => {
      if (signal.kind === "drain" || signal.kind === "reset") {
        endAll();
        return;
      }
      if (signal.kind !== "start" || signal.entry.drawReveal === undefined) return;
      const viewer = signal.entry.view.viewer;
      const times = drawRevealTimes(getFxSettings().speed);
      for (const instanceId of signal.entry.drawReveal) {
        counter.current += 1;
        const key = counter.current;
        setFlights((now) => [...now, { key, instanceId, viewer, times, place: freePlace(now.map((f) => f.place)) }]);
      }
    });
    // A queue replaced (a new reduced-motion value) resets after this has let go of it.
    return () => {
      unsubscribe();
      endAll();
    };
  }, [queue, endAll]);

  // A finished game shows its result, and a card that has left the hand, or a seat that has handed the device
  // over, shows nothing: filtered in this render, so no commit shows the other seat's card, then forgotten.
  const over = shown.result !== null;
  const live = over ? [] : flights.filter((flight) => flies(flight, view));
  // React's "adjust state while rendering", so an ended flight never comes back.
  if (live.length !== flights.length) setFlights(live);

  // A press, or the pointer or the focus on a slot still unseen, ends every flight; the event goes on to its target.
  const up = live.length > 0;
  useEffect(() => {
    if (!up) return undefined;
    const onReach = (event: Event): void => {
      if (event.target instanceof Element && event.target.closest(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`) !== null) endAll();
    };
    window.addEventListener("pointerdown", endAll, true);
    window.addEventListener("pointerover", onReach, true);
    window.addEventListener("focusin", onReach, true);
    return () => {
      window.removeEventListener("pointerdown", endAll, true);
      window.removeEventListener("pointerover", onReach, true);
      window.removeEventListener("focusin", onReach, true);
    };
  }, [up, endAll]);

  if (live.length === 0) return null;
  return createPortal(
    <>
      {live.map((flight) => (
        <FlyingCard key={flight.key} flight={flight} view={view} shown={shown} host={host} onEnd={end} />
      ))}
    </>,
    document.body,
  );
}

/** Writes `--name: value` pairs onto `element`. */
function setVars(element: HTMLElement, vars: Readonly<Record<string, string>>): void {
  for (const [name, value] of Object.entries(vars)) element.style.setProperty(name, value);
}

/** The translation and scale that put `element`'s box, as CSS places it, on a box centred at `x`, `y`, `height` tall. */
function toward(element: HTMLElement, x: number, y: number, height: number): { x: string; y: string; scale: string } | null {
  const own = element.getBoundingClientRect();
  if (own.width === 0 || own.height === 0 || height <= 0) return null;
  return {
    x: `${(x - (own.left + own.width / 2)).toFixed(1)}px`,
    y: `${(y - (own.top + own.height / 2)).toFixed(1)}px`,
    scale: (height / own.height).toFixed(3),
  };
}

/**
 * Where the card's face stands in the hand, and how tall: its own once the board draws it, else the hand's
 * edge, past its last card (the middle of an empty hand).
 */
function handSpot(host: HTMLElement, instanceId: string): { x: number; y: number; height: number } | null {
  const own = host.querySelector<HTMLElement>(`[data-testid="${testid.handCard(instanceId)}"]`);
  if (own !== null) {
    const box = own.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2, height: own.offsetHeight || box.height };
  }
  const hand = host.querySelector<HTMLElement>(`[data-testid="${testid.hand("you")}"]`);
  if (hand === null) return null;
  const last = Array.from(hand.querySelectorAll<HTMLElement>(".card-hand")).at(-1);
  const box = (last ?? hand).getBoundingClientRect();
  return {
    x: last === undefined ? box.left + box.width / 2 : box.right,
    y: box.top + box.height / 2,
    height: last?.offsetHeight || box.height,
  };
}

/** The hand slot holding the card, or null while the board shows none. */
function slotOf(host: HTMLElement | null, instanceId: string): HTMLElement | null {
  return host?.querySelector<HTMLElement>(`[data-testid="${testid.handCard(instanceId)}"]`)?.closest<HTMLElement>(".hand-slot") ?? null;
}

function FlyingCard({
  flight,
  view,
  shown,
  host,
  onEnd,
}: {
  flight: Flight;
  view: PlayerView;
  shown: PlayerView;
  host: HTMLElement | null;
  onEnd: (key: number) => void;
}): ReactElement | null {
  const { key, instanceId, viewer, place, times } = flight;
  const [phase, setPhase] = useState<Phase>("out");
  const root = useRef<HTMLDivElement>(null);
  const lookup = useContext(CatalogContext);
  const locale = useLocale();
  const worn = useWearerSeat() === viewer;
  const theirs = useTheirLoadout(worn ? null : viewer);
  const { cardBack } = useSeatDeckCosmetics(viewer);
  const card = handCardOf(view, instanceId);
  const defId = card?.defId;
  const radiant = card?.radiant ?? false;
  const face = useMemo(
    () => (defId === undefined ? null : namedFace(lookup, view, { defId, radiant, instanceId }, locale)),
    [lookup, view, defId, radiant, instanceId, locale],
  );

  // Leg one: placed by the stylesheet, clear of the control column and above the hand, measured once before paint.
  useLayoutEffect(() => {
    const element = root.current;
    if (element === null || host === null) return;
    const controls = host.querySelector<HTMLElement>(".control-bar")?.getBoundingClientRect();
    if (controls !== undefined && controls.width > 0 && controls.left > window.innerWidth / 2) {
      setVars(element, { "--draw-right": `${(window.innerWidth - controls.left + DRAW_REVEAL_GAP_PX).toFixed(1)}px` });
    }
    const hand = host.querySelector<HTMLElement>(`[data-testid="${testid.hand("you")}"]`)?.getBoundingClientRect();
    if (hand !== undefined && hand.height > 0) {
      setVars(element, { "--draw-bottom": `${(window.innerHeight - hand.top + DRAW_REVEAL_GAP_PX).toFixed(1)}px` });
    }
    const pile = host.querySelector<HTMLElement>(`[data-testid="${animTestid.library("you")}"]`)?.getBoundingClientRect();
    if (pile === undefined || pile.width === 0) return;
    const from = toward(element, pile.left + pile.width / 2, pile.top + pile.height / 2, pile.height);
    if (from !== null) setVars(element, { "--from-x": from.x, "--from-y": from.y, "--from-s": from.scale });
  }, [host]);

  // Leg two: aimed at the card's place in the hand, as that stands when the card sets off, and again should the
  // board draw it while the card is still flying.
  useLayoutEffect(() => {
    const element = root.current;
    if (element === null || host === null || phase !== "home") return;
    const spot = handSpot(host, instanceId);
    if (spot === null) return;
    const to = toward(element, spot.x, spot.y, spot.height);
    if (to !== null) setVars(element, { "--to-x": to.x, "--to-y": to.y, "--to-s": to.scale });
  }, [host, instanceId, phase, shown]);

  // Both legs are timed from the start, so a slow render never stretches the flight.
  useEffect(() => {
    const home = window.setTimeout(() => setPhase("home"), times.outMs + times.holdMs);
    const landed = window.setTimeout(() => setPhase("landed"), times.outMs + times.holdMs + times.homeMs);
    return () => {
      window.clearTimeout(home);
      window.clearTimeout(landed);
    };
  }, [times]);

  // The slot, when the board has drawn it: unseen while the card flies to it, seen as it lands. A card that
  // lands first rests at the hand until it is drawn.
  useLayoutEffect(() => {
    const slot = slotOf(host, instanceId);
    if (slot === null) return undefined;
    if (phase === "landed") {
      onEnd(key);
      return undefined;
    }
    slot.setAttribute(DRAW_REVEAL_SLOT_ATTRIBUTE, "hidden");
    return () => slot.removeAttribute(DRAW_REVEAL_SLOT_ATTRIBUTE);
  }, [host, instanceId, shown, phase, key, onEnd]);

  if (face === null) return null;
  // Portrait phones centre the reveal and fan it out both ways: 0, -1, +1, -2, +2 ...
  const fan = Math.ceil(place / 2) * (place % 2 === 1 ? -1 : 1);
  return (
    <div
      ref={root}
      className="draw-reveal"
      data-testid={DRAW_REVEAL_TESTID}
      data-instance={instanceId}
      data-phase={phase}
      aria-hidden="true"
      style={
        {
          pointerEvents: "none",
          "--draw-place": String(place),
          "--draw-fan": String(fan),
          "--draw-fan-share": String(DRAW_REVEAL_FAN_SHARE),
          "--draw-out-ms": `${String(times.outMs)}ms`,
          "--draw-home-ms": `${String(times.homeMs)}ms`,
        } as CSSProperties
      }
    >
      <div className="draw-reveal-card">
        <span className="draw-reveal-back">
          <CardBack back={cardBack} />
        </span>
        <span className="draw-reveal-face">
          <TheirCopy loadout={theirs}>
            <CardFace face={face} layout="full" worn={worn} eagerArt fetchPriority="high" still />
          </TheirCopy>
        </span>
      </div>
    </div>
  );
}
