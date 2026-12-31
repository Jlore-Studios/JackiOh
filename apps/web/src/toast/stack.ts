// R7325000: the one toast stack, the window's or a dialog's own (`ToastScope`, over its scrim). Plain DOM: each card
// is portalled into a slot, the newest first, so a shown card never moves; past the cap the rest wait, counted. The
// window's stack waits whole while a board is shown (R4039001), and keeps clear of a screen's answers.

import { upTo } from "../breakpoints.ts";
import { boardShownNow, onBoardShown } from "../game/boardShown.ts";
import { queryList, subscribeTo } from "../game/mediaQuery.ts";
import { formatNumber, subscribeLocale, t } from "../i18n/i18n.ts";
import { toastTestid } from "./testids.ts";

/** How many cards a stack shows at once; the older wait behind them. */
export const TOAST_STACK_MAX = 3;

/** On a phone two keep the screen's lower half clear. */
export const TOAST_STACK_MAX_PHONE = 2;

const PHONE_QUERY = upTo("phone");

/** How many cards a stack shows now. */
export function toastStackMax(): number {
  return queryList(PHONE_QUERY)?.matches === true ? TOAST_STACK_MAX_PHONE : TOAST_STACK_MAX;
}

/** How long news (the feed's row) shows before it goes by itself; the inbox's Recent keeps it. */
export const TOAST_INFO_MS = 6000;

/** How long the echo of the player's own act (the deck editor's add or removal) shows. */
export const TOAST_ECHO_MS = 2600;

export type ToastScopeKind = "window" | "dialog";

/** Which way the window's stack keeps clear of a screen's element: above it, or beside it on the end side. */
export type ToastClearSide = "bottom" | "end";

/** The custom properties on the window's host that toast.css adds to its offsets. */
export const TOAST_CLEAR_BOTTOM = "--toast-clear-bottom";
export const TOAST_CLEAR_END = "--toast-clear-end";

export type ToastStack = {
  readonly scope: ToastScopeKind;
  /** The host: placed by toast.css, `data-scope` its kind. */
  readonly host: HTMLElement;
  /** The slots, newest first: a live region from the start, so each card is read out. */
  readonly list: HTMLElement;
  /** How many wait behind the shown cards, when any do. */
  readonly more: HTMLElement;
};

const listeners = new Set<() => void>();
/** Each open slot's stack. */
const stackOf = new WeakMap<HTMLElement, ToastStack>();
let windowStack: ToastStack | null = null;

function emit(): void {
  for (const listener of [...listeners]) listener();
}

/** Each time any stack changes. */
export function onToastStacks(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function held(stack: ToastStack): boolean {
  return stack.scope === "window" && boardShownNow();
}

/** A stack's elements, not yet in the page. */
export function buildToastStack(scope: ToastScopeKind): ToastStack {
  const host = document.createElement(scope === "window" ? "section" : "div");
  host.className = "toast-host";
  host.dataset.scope = scope;
  host.dataset.testid = toastTestid.host;
  const list = document.createElement("div");
  list.className = "toast-stack";
  list.setAttribute("aria-live", "polite");
  const more = document.createElement("p");
  more.className = "toast-more";
  more.dataset.testid = toastTestid.more;
  more.hidden = true;
  host.append(list, more);
  const stack: ToastStack = { scope, host, list, more };
  relayout(stack);
  return stack;
}

/** The window's stack, made and put at the end of the page on first use (`main.tsx` asks at boot). */
export function windowToastStack(): ToastStack {
  if (windowStack === null) {
    const stack = buildToastStack("window");
    windowStack = stack;
    onBoardShown(() => {
      relayout(stack);
    });
    subscribeTo(PHONE_QUERY, () => {
      relayout(stack);
    });
    subscribeLocale(() => {
      relayout(stack);
    });
  }
  if (!windowStack.host.isConnected) document.body.append(windowStack.host);
  return windowStack;
}

/** A card's slot, first in `stack`. */
export function openSlot(stack: ToastStack, slot: HTMLElement): void {
  // Stay the page's last element, the end of the Tab order, keeping the focus through the move.
  if (stack.scope === "window" && stack.host.parentElement === document.body && document.body.lastElementChild !== stack.host) {
    const focused = document.activeElement;
    document.body.append(stack.host);
    if (focused instanceof HTMLElement && stack.host.contains(focused)) focused.focus();
  }
  stackOf.set(slot, stack);
  stack.list.prepend(slot);
  relayout(stack);
}

export function closeSlot(slot: HTMLElement): void {
  const stack = stackOf.get(slot);
  stackOf.delete(slot);
  slot.remove();
  if (stack !== undefined) relayout(stack);
}

/** Whether a slot's card is on screen: open, within the cap and not held behind a board. */
export function slotShown(slot: HTMLElement): boolean {
  const stack = stackOf.get(slot);
  return stack !== undefined && !slot.hidden && !held(stack);
}

function relayout(stack: ToastStack): void {
  stack.host.hidden = held(stack);
  const slots = [...stack.list.children].filter((child): child is HTMLElement => child instanceof HTMLElement);
  const max = toastStackMax();
  slots.forEach((slot, index) => {
    slot.hidden = index >= max;
  });
  const waiting = Math.max(0, slots.length - max);
  stack.more.hidden = waiting === 0;
  stack.more.textContent = waiting === 0 ? "" : t("{count} more", { count: formatNumber(waiting) });
  if (stack.scope === "window") {
    stack.host.setAttribute("aria-label", t("Notifications"));
    measureClear();
  }
  emit();
}

const clear = new Map<Element, ToastClearSide>();
let sizes: ResizeObserver | null = null;
let frame = 0;

function measureSoon(): void {
  if (frame !== 0) return;
  frame = window.requestAnimationFrame(() => {
    frame = 0;
    measureClear();
  });
}

/** Keeps the window's stack clear of `element` (above or beside it) while they overlap; answers the release. */
export function keepToastsClear(element: Element, side: ToastClearSide): () => void {
  if (clear.size === 0) {
    window.addEventListener("resize", measureSoon, { passive: true });
    document.addEventListener("scroll", measureSoon, { capture: true, passive: true });
  }
  clear.set(element, side);
  if (typeof ResizeObserver !== "undefined") {
    sizes ??= new ResizeObserver(measureSoon);
    sizes.observe(element);
    if (windowStack !== null) sizes.observe(windowStack.host);
  }
  measureClear();
  return () => {
    clear.delete(element);
    sizes?.unobserve(element);
    if (clear.size === 0) {
      window.removeEventListener("resize", measureSoon);
      document.removeEventListener("scroll", measureSoon, { capture: true });
    }
    measureClear();
  };
}

/** Where the stack would rest, and how far it must move from there to clear what it would lie over. */
function measureClear(): void {
  if (windowStack === null) return;
  const { host } = windowStack;
  host.style.setProperty(TOAST_CLEAR_BOTTOM, "0px");
  host.style.setProperty(TOAST_CLEAR_END, "0px");
  if (clear.size === 0) return;
  const rest = host.getBoundingClientRect();
  if (rest.width === 0 || rest.height === 0) return;
  const { clientWidth, clientHeight } = document.documentElement;
  let bottom = 0;
  let end = 0;
  for (const [element, side] of clear) {
    const box = element.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) continue;
    if (box.left >= rest.right || box.right <= rest.left || box.top >= rest.bottom || box.bottom <= rest.top) continue;
    if (side === "bottom") bottom = Math.max(bottom, clientHeight - box.top);
    else end = Math.max(end, clientWidth - box.left);
  }
  host.style.setProperty(TOAST_CLEAR_BOTTOM, `${String(Math.ceil(bottom))}px`);
  host.style.setProperty(TOAST_CLEAR_END, `${String(Math.ceil(end))}px`);
}
