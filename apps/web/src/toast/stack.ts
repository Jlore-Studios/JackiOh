// R7325000: the one toast stack. Every toast the client draws is a card (`Toast.tsx`) in one stack: the window's, at
// its foot on the end side inside the safe-area insets, on `--z-toast` under every dialog (toast.css). A dialog that
// raises a toast of its own (the friends drawer's Undo) holds a stack of the same kind inside it (`ToastScope`), so
// the card is over its scrim and in its Tab order.
//
// A stack is plain DOM, made once and kept: each card is portalled into a slot of its own, and a new slot goes
// first, so the newest is on top and a card already shown never moves when another arrives. Only the newest
// `TOAST_STACK_MAX` show; the rest wait behind them, counted on a line under the stack, and show as those go. While
// a board is shown the window's stack waits whole (R4039001 held the feed's toast so; it would cover the hand, End
// turn and the field) and shows again once the board goes. A card's own timeout runs only while it is shown.

import { boardShownNow, onBoardShown } from "../game/boardShown.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { toastTestid } from "./testids.ts";

/** How many cards a stack shows at once; the older wait behind them. */
export const TOAST_STACK_MAX = 3;

/** How long news (the feed's row) shows before it goes by itself; the inbox's Recent keeps it. */
export const TOAST_INFO_MS = 6000;

/** How long the echo of the player's own act (the deck editor's add or removal) shows. */
export const TOAST_ECHO_MS = 2600;

export type ToastScopeKind = "window" | "dialog";

export type ToastStack = {
  readonly scope: ToastScopeKind;
  /** The host: placed by toast.css, `data-scope` its kind. */
  readonly host: HTMLElement;
  /** The slots, newest first; a polite live region, there before any card, so each card put in it is read out. */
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

/** Each time any stack changes: a card opens or goes, the cap or a board hides or shows one. */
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
  }
  if (!windowStack.host.isConnected) document.body.append(windowStack.host);
  return windowStack;
}

/** A card's slot, first in `stack`. */
export function openSlot(stack: ToastStack, slot: HTMLElement): void {
  // The window's stack stays the page's last element (a dialog's portal may have come after it), so its cards are
  // the last stops of the Tab order; a focused card keeps the focus through the move.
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
  slots.forEach((slot, index) => {
    slot.hidden = index >= TOAST_STACK_MAX;
  });
  const waiting = Math.max(0, slots.length - TOAST_STACK_MAX);
  stack.more.hidden = waiting === 0;
  stack.more.textContent = waiting === 0 ? "" : t("{count} more", { count: formatNumber(waiting) });
  if (stack.scope === "window") stack.host.setAttribute("aria-label", t("Notifications"));
  emit();
}
