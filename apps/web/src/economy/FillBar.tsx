// The bar that fills (#1658, part of #1651, §14.5). Rule 7: `size`, `value`, `fills` and `sizes` (R2728000)
// are the server's; the bar only plays them, in transform and opacity only. Reduced motion, or `still`
// (R1953000), draws the end state at once. A visually hidden `<progress>` rests at `value` for screen readers.

import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactElement } from "react";

import { useFxSettings } from "../fx/settings.ts";
import { reducedMotionNow } from "../game/animations.ts";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import { useSetting } from "../settings/store.ts";
import { BURST_MS, fraction, segmentMs, segments, sizeAt } from "./bars.ts";
import "./economy.css";

export type FillBarProps = {
  /** Already through `t()`. */
  label: string;
  size: number;
  value: number;
  /** Where the bar starts; without it the bar does not move. */
  from?: number;
  /** How many times the bar fills and restarts on its way from `from` to `value`; 0 when absent. */
  fills?: number;
  /** Each sweep's bar size, one per fill then the resting one (R2728000), the server's; `size` when absent. */
  sizes?: readonly number[];
  /** `{value} / {size}` when absent. */
  caption?: string;
  /** Called with the fill's number (from 1) as the bar bursts. */
  onFill?: (fill: number) => void;
  onDone?: () => void;
  /** Draw the end state at once, as under reduced motion, whatever the motion settings say. */
  still?: boolean;
  testid?: string;
};

type Position = { step: number; phase: "sweep" | "burst" | "done" };

/** The panel's switch, the system's (followed live) or the effects' own. */
export function useReducedMotion(): boolean {
  const [fx] = useFxSettings();
  const panel = useSetting("reduceMotion");
  const system = useOsReducedMotion();
  return panel || system || reducedMotionNow(fx);
}

function sweepStyle(from: number, to: number, ms: number): CSSProperties {
  return {
    transform: `scaleX(${String(from)})`,
    "--fill-from": from,
    "--fill-to": to,
    "--fill-ms": `${String(ms)}ms`,
  } as CSSProperties;
}

/**
 * The bar. A new `size`, `value`, `from`, `fills` or `sizes` starts it afresh: a bar given a new
 * answer plays that answer, not the rest of the last one.
 */
export default function FillBar(props: FillBarProps): ReactElement {
  const { size, value, from, fills = 0, sizes } = props;
  return <Bar key={`${String(size)}:${String(value)}:${String(from ?? "-")}:${String(fills)}:${sizes?.join(",") ?? ""}`} {...props} />;
}

function Bar({ label, size, value, from, fills = 0, sizes, caption, onFill, onDone, still = false, testid }: FillBarProps): ReactElement {
  const reduced = useReducedMotion() || still;
  const plan = useMemo(
    () => (from === undefined ? [] : segments(size, value, from, fills, sizes)),
    [size, value, from, fills, sizes],
  );
  const [position, setPosition] = useState<Position>({ step: 0, phase: from === undefined ? "done" : "sweep" });
  const told = useRef(0);
  const finished = useRef(false);
  const callbacks = useRef({ onFill, onDone });
  useEffect(() => {
    callbacks.current = { onFill, onDone };
  });

  // Motion off: done at once (settled during render, so it never paints mid-fill), every fill reported once
  // however often it re-renders.
  const settled = plan.length - 1;
  if (from !== undefined && reduced && (position.phase !== "done" || position.step !== settled)) {
    setPosition({ step: settled, phase: "done" });
  }
  useEffect(() => {
    if (from === undefined || !reduced) return;
    for (let fill = told.current + 1; fill < plan.length; fill += 1) {
      told.current = fill;
      callbacks.current.onFill?.(fill);
    }
    if (!finished.current) {
      finished.current = true;
      callbacks.current.onDone?.();
    }
  }, [from, reduced, plan]);

  useEffect(() => {
    if (from === undefined || reduced || position.phase === "done") return undefined;
    const segment = plan[position.step]!;
    const wait = position.phase === "sweep" ? segmentMs(segment, sizeAt(size, sizes, position.step)) : BURST_MS;
    const timer = window.setTimeout(() => {
      if (position.phase === "burst") {
        setPosition({ step: position.step + 1, phase: "sweep" });
      } else if (segment.burst) {
        told.current = Math.max(told.current, position.step + 1);
        callbacks.current.onFill?.(position.step + 1);
        setPosition({ step: position.step, phase: "burst" });
      } else {
        finished.current = true;
        setPosition({ step: position.step, phase: "done" });
        callbacks.current.onDone?.();
      }
    }, wait);
    return () => {
      window.clearTimeout(timer);
    };
  }, [from, reduced, plan, position, size, sizes]);

  const segment = from === undefined || reduced || position.phase === "done" ? undefined : plan[position.step];
  const sweeping = segment !== undefined && position.phase === "sweep";
  const bursting = segment !== undefined && position.phase === "burst";
  const bursts = segment === undefined ? Math.max(0, plan.length - 1) : position.step + (bursting ? 1 : 0);
  // R2728000: a sweep or burst is drawn on its own step's bar; at rest the bar is `size`.
  const across = segment === undefined ? size : sizeAt(size, sizes, position.step);

  const fillStyle: CSSProperties = sweeping
    ? sweepStyle(fraction(segment.from, across), fraction(segment.to, across), segmentMs(segment, across))
    : { transform: `scaleX(${String(fraction(bursting ? segment.to : value, across))})` };

  return (
    <div
      className="fill-bar"
      data-testid={testid}
      data-state={sweeping ? "filling" : bursting ? "bursting" : "resting"}
      data-bursts={bursts}
    >
      <span className="fill-bar__label">{label}</span>
      <div className="fill-bar__track" aria-hidden="true">
        <div className="fill-bar__well">
          <div key={position.step} className={sweeping ? "fill-bar__fill fill-bar__fill--sweep" : "fill-bar__fill"} style={fillStyle} />
        </div>
        {bursting ? (
          <span
            key={position.step}
            className="fill-bar__burst"
            style={{ "--burst-ms": `${String(BURST_MS)}ms` } as CSSProperties}
          />
        ) : null}
      </div>
      <progress className="fill-bar__progress" max={size} value={value} aria-label={label} />
      <span className="fill-bar__caption">{caption ?? `${String(value)} / ${String(size)}`}</span>
    </div>
  );
}
