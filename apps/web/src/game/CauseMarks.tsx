// R8519000, R8519003: outlines the card behind the entry in flight and everything it reaches, and counts a merged
// run (R8519002). Attributes on the board's own elements and a CSS outline, never a layer over them: a face
// stays as readable as it was. It draws the same with the effects off and under reduced motion.

import { useLayoutEffect, useRef, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { formatNumber, t } from "../i18n/i18n.ts";
import type { AnimationEntry } from "./animations.ts";
import type { MergedRun } from "./causes.ts";
import "./causes.css";

/** On an element, what the cause in flight makes of it. */
export const CAUSE_ATTR = "data-cause";
export const CAUSE_SCALE_VAR = "--cause-scale";
export const CAUSE_COUNT_TESTID = "cause-count";
/** How far over the topmost card it reached a merged run's count stands, in pixels. */
const COUNT_LIFT_PX = 6;
/** The least room a count keeps from the top of the screen, in pixels. */
const COUNT_TOP_PX = 28;

function elementOf(id: string): HTMLElement | null {
  return document.querySelector<HTMLElement>(`[data-testid="${attrValue(id)}"]`);
}

/** `CSS.escape` does not exist under jsdom; a test id only needs its quotes and backslashes escaped. */
function attrValue(id: string): string {
  return id.replace(/["\\]/g, "\\$&");
}

/** What a merged run says: how many it reached, and what each took. */
function countWords({ count, amount, tone }: MergedRun): string {
  const times = formatNumber(count);
  if (amount === null || tone === null) return t("×{count}", { count: times });
  const each = formatNumber(amount);
  return tone === "damage" ? t("×{count}, {amount} damage each", { count: times, amount: each }) : t("×{count}, {amount} healing each", { count: times, amount: each });
}

/** Over the middle of everything the run reached. */
function placeOver(elements: readonly HTMLElement[]): { left: number; top: number } {
  const boxes = elements.map((element) => element.getBoundingClientRect());
  if (boxes.length === 0) return { left: window.innerWidth / 2, top: window.innerHeight / 2 };
  const left = Math.min(...boxes.map((box) => box.left));
  const right = Math.max(...boxes.map((box) => box.right));
  return { left: (left + right) / 2, top: Math.max(COUNT_TOP_PX, Math.min(...boxes.map((box) => box.top)) - COUNT_LIFT_PX) };
}

export default function CauseMarks({ entry }: { entry: AnimationEntry | null }): ReactElement | null {
  const count = useRef<HTMLSpanElement | null>(null);
  const merged = entry?.merged;
  useLayoutEffect(() => {
    const cause = entry?.cause;
    if (cause === undefined) return undefined;
    const targets = cause.targets.flatMap((id) => elementOf(id) ?? []);
    const source = cause.at === null ? null : elementOf(cause.at);
    const marked = source === null ? targets : [...targets, source];
    for (const element of targets) element.setAttribute(CAUSE_ATTR, "target");
    source?.setAttribute(CAUSE_ATTR, "source");
    for (const element of marked) element.style.setProperty(CAUSE_SCALE_VAR, String(cause.scale));
    if (count.current !== null) {
      const { left, top } = placeOver(targets);
      count.current.style.left = `${String(left)}px`;
      count.current.style.top = `${String(top)}px`;
    }
    return () => {
      for (const element of marked) {
        element.removeAttribute(CAUSE_ATTR);
        element.style.removeProperty(CAUSE_SCALE_VAR);
      }
    };
  }, [entry]);
  if (merged === undefined) return null;
  return createPortal(
    <span ref={count} className="cause-count" data-testid={CAUSE_COUNT_TESTID} aria-hidden="true">
      {countWords(merged)}
    </span>,
    document.body,
  );
}
