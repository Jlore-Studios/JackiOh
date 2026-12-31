// The chips of Jlore Jlards' draws and purchases, over the board (`handDeal.ts`): each drawn Resource flies from the
// Deck to the mana, each Valor card to the Valor track, each card kept to the hand, and a bought card from its pile to
// where it goes. Click-through like the effects layer; it starts on the queue's own signal and answers nothing, so it
// holds nothing back (R200). Timers end each flight, never `animationend` (#8546), and a drained queue ends them all.
// Under reduced motion the queue plays no entry, so nothing here moves.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { CardArt, CardBack } from "../cards/index.ts";
import { animTestid, type AnimationEntry, type AnimationQueue, type RunnerSignal } from "../game/animations.ts";
import { useCardInfo } from "../game/catalog.ts";
import { sideOf, sideView } from "../game/contract.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { CHIP_FLIGHT_MS } from "./config.ts";
import { chipStaggerMs, type DealChip } from "./handDeal.ts";
import { jlardsTestid } from "./testids.ts";
import "./handDeal.css";

type Flight = { key: number; chip: DealChip; from: string; to: string; delayMs: number; ms: number };

/** The flights an entry sets off, in the order they leave. */
export function flightsOf(entry: AnimationEntry): Omit<Flight, "key">[] {
  if (entry.deal !== undefined) {
    const { side, chips } = entry.deal;
    // The entry may have been shortened to fit its burst, or by the player's speed; the chips with it.
    const planned = CHIP_FLIGHT_MS + chipStaggerMs(chips.length) * Math.max(0, chips.length - 1);
    const scale = entry.durationMs / planned;
    const toOf = (chip: DealChip): string => {
      switch (chip.kind) {
        case "mana":
          return animTestid.mana(side);
        case "valor":
          return jlardsTestid.valor(side);
        case "card":
          return animTestid.hand(side);
        case "recycle":
          return animTestid.library(side);
      }
    };
    return chips.map((chip, at) => ({
      chip,
      from: chip.kind === "recycle" ? animTestid.graveyard(side) : animTestid.library(side),
      to: toOf(chip),
      delayMs: at * chipStaggerMs(chips.length) * scale,
      ms: CHIP_FLIGHT_MS * scale,
    }));
  }
  const [bought] = entry.events;
  if (bought?.type !== "bought") return [];
  const side = sideOf(entry.view, bought.player);
  const pile = entry.view.jlards?.piles.find((listed) => listed.id === bought.pile);
  const { hand } = sideView(entry.view, side);
  const toHand = pile?.kind === "prophet" || (Array.isArray(hand) && hand.some((card) => card.instanceId === bought.instanceId));
  return [
    {
      chip: { kind: "mana", defId: bought.defId, radiant: bought.radiant, amount: 0 },
      from: jlardsTestid.pile(bought.pile),
      to: toHand ? animTestid.hand(side) : animTestid.graveyard(side),
      delayMs: 0,
      ms: entry.durationMs,
    },
  ];
}

export type HandDealLayerProps = { queue: AnimationQueue; host: HTMLElement | null };

export function HandDealLayer({ queue, host }: HandDealLayerProps): ReactElement | null {
  const [flights, setFlights] = useState<readonly Flight[]>([]);
  const counter = useRef(0);
  const end = useCallback((key: number) => setFlights((now) => now.filter((flight) => flight.key !== key)), []);

  // Subscribed before Game feeds this view's events, as DrawReveal is.
  useLayoutEffect(() => {
    const endAll = (): void => setFlights((now) => (now.length === 0 ? now : []));
    const unsubscribe = queue.subscribeSignals((signal: RunnerSignal) => {
      if (signal.kind === "drain" || signal.kind === "reset") endAll();
      if (signal.kind !== "start" || signal.entry.durationMs <= 0) return;
      const begun = flightsOf(signal.entry).map((flight) => {
        counter.current += 1;
        return { ...flight, key: counter.current };
      });
      if (begun.length > 0) setFlights((now) => [...now, ...begun]);
    });
    return () => {
      unsubscribe();
      endAll();
    };
  }, [queue]);

  if (flights.length === 0) return null;
  return createPortal(
    <div className="jl-flights" data-testid={jlardsTestid.flights} aria-hidden="true">
      {flights.map((flight) => (
        <Chip key={flight.key} flight={flight} host={host} onEnd={end} />
      ))}
    </div>,
    document.body,
  );
}

function boxOf(host: HTMLElement | null, id: string): DOMRect | null {
  const own = host?.querySelector<HTMLElement>(`[data-testid="${id}"]`);
  // A purchase with the shop's sheet shut leaves from the button that opens it.
  const box = (own ?? host?.querySelector<HTMLElement>(`[data-testid="${jlardsTestid.toggle}"]`))?.getBoundingClientRect();
  return box === undefined || (box.width === 0 && box.height === 0) ? null : box;
}

function Chip({ flight, host, onEnd }: { flight: Flight; host: HTMLElement | null; onEnd: (key: number) => void }): ReactElement {
  const { key, chip, from, to, delayMs, ms } = flight;
  const root = useRef<HTMLSpanElement>(null);

  useLayoutEffect(() => {
    const element = root.current;
    const start = boxOf(host, from);
    const goal = boxOf(host, to);
    if (element === null || start === null || goal === null) return;
    const place = (name: string, box: DOMRect): void => {
      element.style.setProperty(`--${name}-x`, `${(box.left + box.width / 2).toFixed(1)}px`);
      element.style.setProperty(`--${name}-y`, `${(box.top + box.height / 2).toFixed(1)}px`);
    };
    place("from", start);
    place("to", goal);
    element.dataset.placed = "true";
  }, [host, from, to]);

  useEffect(() => {
    const timer = window.setTimeout(() => onEnd(key), delayMs + ms);
    return () => window.clearTimeout(timer);
  }, [key, delayMs, ms, onEnd]);

  return (
    <span
      ref={root}
      className="jl-flight"
      data-kind={chip.kind}
      data-to={to}
      style={{ "--chip-ms": `${String(Math.round(ms))}ms`, "--chip-delay": `${String(Math.round(delayMs))}ms` } as CSSProperties}
    >
      {chip.kind === "card" || chip.kind === "recycle" ? (
        <span className="jl-flight-back">
          <CardBack />
        </span>
      ) : (
        <ChipFace chip={chip} />
      )}
    </span>
  );
}

function ChipFace({ chip }: { chip: Extract<DealChip, { defId: string }> }): ReactElement {
  const info = useCardInfo(chip.defId, chip.radiant);
  return (
    <span className="jl-flight-face" data-radiant={chip.radiant ? "true" : undefined}>
      <CardArt defId={chip.defId} radiant={chip.radiant} tags={info.tags} type={info.type} shape="strip" />
      {chip.amount === 0 ? null : <span className="jl-flight-amount">{formatNumber(chip.amount, { signDisplay: "always" })}</span>}
    </span>
  );
}
