// R7325000: one toast card for every kind, in the one stack (`stack.ts`): mark, title, body, fields, answers and a ✕.
// Only an error is an `alert`, the rest polite statuses; only news passes `timeoutMs`.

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
  /** The ✕; a card without one takes no pointer, so it never covers what the player presses. */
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

/** A dialog's own stack, so its toasts show over the scrim and in the dialog's Tab order. */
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

/** A ref that keeps the window's stack clear of a screen's own answers (`keepToastsClear`). */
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

  // News goes after `timeoutMs` on screen, counted afresh once the pointer and focus leave.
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
