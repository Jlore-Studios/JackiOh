// R3156000 (#3156): the Dev tools' door, a top-bar button for a dev account on a computer (no
// `DEV_PANEL_HIDDEN_QUERY` window), opening `DevTools.tsx` in a dialog. R7327000: the menus' shell makes it once
// and each top bar places it. The server decides (CLAUDE.md rule 7): it shows only when `/api/auth/me` says
// `isDev`, and every route checks `DEV_PROFILE_IDS`. Escape, Back (R2127000), the scrim and the ✕ close the
// dialog (Dialog.tsx, R3221000), and the focus goes back to the button.

import { Suspense, lazy, useCallback, useId, useRef, useState, useSyncExternalStore, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { Dialog } from "../game/Dialog.tsx";
import { queryList, subscribeTo } from "../game/mediaQuery.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import type { Account } from "../net/gate.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { DEV_PANEL_HIDDEN_QUERY } from "./devPanel.ts";

import "../auth/tavern.css";
import "./dev-panel.css";

export const devButtonTestid = {
  /** The name it had on the front screen alone (R3156000), kept for the specs that press it. */
  button: "landing-dev",
  panel: "dev-panel",
  close: "dev-panel-close",
} as const;

// #8811: only a dev account opens it, so no first load downloads it.
const DevTools = lazy(() => import("./DevTools.tsx"));

function subscribe(onChange: () => void): () => void {
  return subscribeTo(DEV_PANEL_HIDDEN_QUERY, onChange);
}

/** A host with no media queries shows no button: it cannot say it is a computer. */
function onComputer(): boolean {
  const list = queryList(DEV_PANEL_HIDDEN_QUERY);
  return list !== null && !list.matches;
}

/** Whether this window is a computer's (not `DEV_PANEL_HIDDEN_QUERY`'s), kept current by the query's `change` event. */
export function useOnComputer(): boolean {
  return useSyncExternalStore(subscribe, onComputer, () => false);
}

/** R3221000: the Dev tools on Dialog.tsx, under a tavern shell that draws no box (dev-panel.css) for their skin. */
function DevPanel({ id, token, onClose }: { id: string; token: string; onClose: () => void }): ReactElement {
  return (
    <div className="tavern app-shell dev-layer">
      <Dialog
        role="dialog"
        id={id}
        testid={devButtonTestid.panel}
        closeTestid={devButtonTestid.close}
        className="dev-panel"
        title={t("Dev tools")}
        onClose={onClose}
        actions={[]}
      >
        <Suspense fallback={<Skeleton variant="panel" label={t("Loading the Dev tools…")} />}>
          <DevTools token={token} />
        </Suspense>
      </Dialog>
    </div>
  );
}

export function DevButton({ account }: { account: Account }): ReactElement | null {
  useLocale();
  const computer = useOnComputer();
  const button = useRef<HTMLButtonElement>(null);
  const panelId = useId();
  const [open, setOpen] = useState(false);

  const closePanel = useCallback((): void => {
    setOpen(false);
    const element = button.current;
    if (element !== null && element.isConnected) element.focus({ preventScroll: true });
  }, []);

  if (account.kind !== "ready" || account.me.isDev !== true || !computer) return null;

  return (
    <>
      <button
        ref={button}
        type="button"
        className="top-bar-button top-bar-button--text dev-button"
        data-testid={devButtonTestid.button}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        onClick={() => {
          setOpen(true);
        }}
      >
        {t("Dev")}
      </button>
      {open ? createPortal(<DevPanel id={panelId} token={account.token} onClose={closePanel} />, document.body) : null}
    </>
  );
}
