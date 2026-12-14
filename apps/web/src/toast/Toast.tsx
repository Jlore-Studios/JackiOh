// R7325000: one toast card, the same for every kind, drawn into the one stack (`stack.ts`). Its anatomy: the kind's
// mark, a title, at most one line of body, any fields the toast needs (a challenge's deck picker), its answers, and
// the ✕ that sends it away (`DialogClose`, named "Dismiss"); the echo of the player's own act alone has no ✕ and
// takes no pointer. An error is an `alert`;
// every other card a `status` inside the stack's polite live region, so none takes the focus. An actionable toast
// (a challenge, an invite, Undo) waits for its answer or its window and passes no `timeoutMs`; news passes one and
// goes by itself, its clock paused while a pointer or the focus is on it and stopped while it is not shown. Under
// Reduce motion (the media query or the settings panel's switch) a card appears without sliding in.

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactElement,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

import { DialogClose } from "../game/Dialog.tsx";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { Icon, type IconName } from "../icons/Icon.tsx";
import { useSetting } from "../settings/store.ts";
import {
  buildToastStack,
  closeSlot,
  keepToastsClear,
  onToastStacks,
  openSlot,
  slotShown,
  windowToastStack,
  type ToastClearSide,
  type ToastStack,
} from "./stack.ts";
import { toastTestid } from "./testids.ts";

import "./toast.css";

/** What a toast is about; each has its mark. An `error` is the one `alert`. */
export type ToastKind = "challenge" | "invite" | "notification" | "undo" | "status" | "error";

export const TOAST_MARKS: Readonly<Record<ToastKind, IconName>> = {
  challenge: "swords",
  invite: "door",
  notification: "bell",
  undo: "undo",
  status: "info",
  error: "alert",
};

export type ToastProps = {
  kind: ToastKind;
  title: ReactNode;
  /** One line under the title. */
  body?: ReactNode;
  /** Fields between the body and the answers: a picker, a refusal. */
  children?: ReactNode;
  /** The toast's answers, the primary first. */
  actions?: ReactNode;
  /**
   * The ✕. A toast with none is the echo of the player's own act (the deck editor's add or removal): it takes no
   * pointer, so it never covers what the player is pressing, and its screen takes it away.
   */
  onDismiss?: () => void;
  dismissLabel?: string;
  dismissTestid?: string;
  /** The ✕ waits while an answer is on its way. */
  busy?: boolean;
  /** News only: the toast goes by itself after this long on screen. */
  timeoutMs?: number;
  /** The card's own id, which its screen's tests and e2e specs read. */
  testid?: string;
  /** The card's name for a screen reader: what kind of toast it is. */
  label?: string;
  /** `data-*` attributes for the card. */
  data?: Readonly<Record<`data-${string}`, string>>;
};

const ScopeContext = createContext<ToastStack | null>(null);

/**
 * A dialog's own stack: a toast drawn inside it shows over the dialog's scrim, and its answers are stops of the
 * dialog's Tab order. Its children are the dialog's content; the stack follows them.
 */
export function ToastScope({ children }: { children: ReactNode }): ReactElement {
  const [stack] = useState(() => buildToastStack("dialog"));
  const anchor = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const at = anchor.current;
    if (at === null) return undefined;
    at.append(stack.host);
    return () => {
      stack.host.remove();
    };
  }, [stack]);
  return (
    <ScopeContext.Provider value={stack}>
      {children}
      <div ref={anchor} className="toast-anchor" />
    </ScopeContext.Provider>
  );
}

/**
 * A ref for a screen's own answers that sit where the window's stack does: the stack keeps clear of the element
 * while it is mounted (`keepToastsClear`), above it (`bottom`) or beside it (`end`).
 */
export function useToastClearance(side: ToastClearSide): (element: Element | null) => (() => void) | undefined {
  return useCallback(
    (element: Element | null) => {
      if (element === null) return undefined;
      return keepToastsClear(element, side);
    },
    [side],
  );
}

function useReducedMotion(): boolean {
  const panel = useSetting("reduceMotion");
  const os = useOsReducedMotion();
  return panel || os;
}

export function Toast(props: ToastProps): ReactElement {
  const { kind, title, body, children, actions, onDismiss, dismissLabel, dismissTestid, busy, timeoutMs, testid, label, data } = props;
  useLocale();
  const scope = useContext(ScopeContext);
  const [slot] = useState(() => {
    const element = document.createElement("div");
    element.className = "toast-slot";
    return element;
  });
  useLayoutEffect(() => {
    openSlot(scope ?? windowToastStack(), slot);
    return () => {
      closeSlot(slot);
    };
  }, [scope, slot]);
  const shown = useSyncExternalStore(
    onToastStacks,
    () => slotShown(slot),
    () => false,
  );
  const reduced = useReducedMotion();

  // News goes by itself once it has been on screen for `timeoutMs`, counted afresh after a pointer or the focus leaves it.
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const expire = useEffectEvent(() => {
    onDismiss?.();
  });
  useEffect(() => {
    if (timeoutMs === undefined || !shown || hovered || focused) return undefined;
    const timer = window.setTimeout(() => {
      expire();
    }, timeoutMs);
    return () => {
      window.clearTimeout(timer);
    };
  }, [timeoutMs, shown, hovered, focused]);

  return createPortal(
    <div
      className="toast"
      role={kind === "error" ? "alert" : "status"}
      aria-label={label}
      data-testid={testid}
      data-toast={kind}
      data-shown={String(shown)}
      data-motion={reduced ? "reduced" : "full"}
      data-passive={onDismiss === undefined ? "" : undefined}
      {...data}
      onPointerEnter={() => {
        setHovered(true);
      }}
      onPointerLeave={() => {
        setHovered(false);
      }}
      onFocus={() => {
        setFocused(true);
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setFocused(false);
      }}
    >
      <span className="toast__mark" aria-hidden="true">
        <Icon name={TOAST_MARKS[kind]} />
      </span>
      <div className="toast__content">
        <p className="toast__title">{title}</p>
        {body === undefined ? null : <p className="toast__body">{body}</p>}
        {children}
        {actions === undefined ? null : <div className="toast__actions">{actions}</div>}
      </div>
      {onDismiss === undefined ? null : (
        <DialogClose
          onClick={() => {
            onDismiss();
          }}
          label={dismissLabel ?? t("Dismiss")}
          testid={dismissTestid ?? toastTestid.dismiss}
          disabled={busy}
        />
      )}
    </div>,
    slot,
  );
}
