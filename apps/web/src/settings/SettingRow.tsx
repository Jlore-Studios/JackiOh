// R9368000: one option of the settings menu: its name and its control, with its explanation folded under the row
// until the name is pressed or the row is held. The name is a button of its own, so pressing it never changes the
// setting; the control takes its accessible name from the name's text and keeps the explanation as its
// description while folded. One row is open at a time across the panel (`OpenRowContext`); a row drawn outside
// it keeps its own.

import {
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
  type ReactNode,
} from "react";

import { CLICK_SUPPRESS_MS } from "../cards/inspect/constants.ts";
import { useInspectTrigger } from "../cards/inspect/useInspectTrigger.tsx";
import "./settings.css";

/** The open row's id (null with every row folded) and its setter, as `useState` returns them. */
export type OpenRow = readonly [string | null, (row: string | null) => void];

export const OpenRowContext = createContext<OpenRow | null>(null);

/** What a row's control takes to be named and described by the row. */
export type ControlNames = { id: string; "aria-labelledby"?: string; "aria-describedby"?: string };

export type SettingRowProps = {
  /** The option's name, already translated. */
  name: string;
  /** What the option does, already translated; null draws a plain label with nothing to open. */
  explanation: string | null;
  /** The control, or the slider's value, at the end of the name's line. */
  control: (names: ControlNames) => ReactNode;
  /** A control on its own line under the name: the slider's track. */
  below?: (names: ControlNames) => ReactNode;
  className?: string;
  lineClassName?: string;
  /** A storage notice: inside the row, outside what a hold opens. */
  children?: ReactNode;
};

const NO_OVERLAY = (): null => null;

/** A hold on a picker or on the slider's track is that control's own; a held control has none of its own. */
const OWN_HOLD = 'select:enabled, input[type="range"]:enabled';

/**
 * The click that ends a hold is swallowed wherever it lands: opening the held row folds the one above it, or
 * scrolls the list, so another option can be under the finger by the lift. So the window takes it, before anything
 * under it does, with the mouse press a touch's lift sends ahead of it, which would open a picker or move a slider.
 * It ends with that click, with the next press or key, or CLICK_SUPPRESS_MS after a lift that sends none.
 * `onLift` ends the held row's press, wherever it is let go.
 */
function swallowLift(pointerId: number | null, onLift: () => void): void {
  let expiry: ReturnType<typeof setTimeout> | null = null;
  const listening = new AbortController();
  const end = (): void => {
    if (expiry !== null) clearTimeout(expiry);
    listening.abort();
  };
  const lift = (event: PointerEvent): void => {
    if (event.pointerId !== pointerId) return;
    onLift();
    // A cancelled pointer sends no click.
    if (event.type === "pointercancel") end();
    else expiry = setTimeout(end, CLICK_SUPPRESS_MS);
  };
  const options = { capture: true, signal: listening.signal };
  window.addEventListener("pointerup", lift, options);
  window.addEventListener("pointercancel", lift, options);
  window.addEventListener("pointerdown", end, options);
  window.addEventListener(
    "keydown",
    () => {
      // Only once let go: a key pressed during the hold leaves the lift's click still to come.
      if (expiry !== null) end();
    },
    options,
  );
  window.addEventListener("mousedown", (event) => event.preventDefault(), options);
  window.addEventListener(
    "click",
    (event) => {
      event.preventDefault();
      event.stopPropagation();
      end();
    },
    options,
  );
}

export function SettingRow({ name, explanation, control, below, className, lineClassName, children }: SettingRowProps): ReactElement {
  const id = useId();
  const nameId = `${id}-name`;
  const textId = `${id}-explanation`;
  const shared = useContext(OpenRowContext);
  const own = useState<string | null>(null);
  const [openRow, setOpenRow] = shared ?? own;
  const open = explanation !== null && openRow === id;
  const rowRef = useRef<HTMLDivElement>(null);
  /** Whether the press now down has been held long enough to open or fold the row. */
  const held = useRef(false);

  const toggle = (): void => {
    setOpenRow(open ? null : id);
  };

  const { handlers } = useInspectTrigger(
    { key: `setting-row-${id}`, render: NO_OVERLAY },
    {
      hover: false,
      holdAnyPointer: true,
      onLongPress: (pointerId) => {
        held.current = true;
        // The release is seen on the window, with no React event to pass on, and `onPointerUp` reads none. Widening
        // its type instead would edit `cards/`, which counts as a change to how cards look (R2529000).
        swallowLift(pointerId ?? null, () => (handlers.onPointerUp as () => void)());
        toggle();
      },
    },
  );

  // An option opened at the bottom of the list scrolls into view: now, which is all there is under Reduce motion,
  // and again once it has unfolded to its height.
  const reveal = (): void => {
    if (open) rowRef.current?.scrollIntoView?.({ block: "nearest" });
  };
  useEffect(reveal, [open]);

  const names: ControlNames =
    explanation === null ? { id: `${id}-control` } : { id: `${id}-control`, "aria-labelledby": nameId, "aria-describedby": textId };
  const line = lineClassName === undefined ? "settings-control" : `settings-control ${lineClassName}`;

  return (
    <div ref={rowRef} className={className === undefined ? "settings-row" : `settings-row ${className}`} data-open={open ? "" : undefined}>
      {explanation === null ? (
        <>
          <div className={line}>
            <label className="settings-label" htmlFor={names.id}>
              {name}
            </label>
            {control(names)}
          </div>
          {below?.(names)}
        </>
      ) : (
        <div
          className="settings-row__surface"
          onPointerDown={(event: ReactPointerEvent<HTMLElement>) => {
            held.current = false;
            if (event.target instanceof Element && event.target.closest(OWN_HOLD) !== null) return;
            handlers.onPointerDown(event);
          }}
          onPointerMove={handlers.onPointerMove}
          onPointerUp={handlers.onPointerUp}
          onPointerCancel={handlers.onPointerCancel}
          // A press that leaves the row before it was held is over, wherever it is let go.
          onPointerLeave={(event) => {
            if (!held.current) handlers.onPointerCancel(event);
          }}
          onContextMenu={handlers.onContextMenu}
        >
          <div className={line}>
            <button type="button" className="settings-name" aria-expanded={open} aria-controls={textId} onClick={toggle}>
              <span className="settings-label" id={nameId}>
                {name}
              </span>
              <span className="settings-chevron" aria-hidden="true" />
            </button>
            {control(names)}
          </div>
          {below?.(names)}
          <div
            className="settings-fold"
            onTransitionEnd={(event) => {
              if (event.target === event.currentTarget) reveal();
            }}
          >
            <p className="settings-explanation" id={textId}>
              {explanation}
            </p>
          </div>
        </div>
      )}
      {children}
    </div>
  );
}
