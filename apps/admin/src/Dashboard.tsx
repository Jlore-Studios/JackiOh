// The dashboard: tabs (Overview, then each file in `src/tabs/`, tabs.ts), only the open one mounted so only
// its reads run, and the open one in the URL's hash so a reload keeps it. One request at a time (every
// action button waits while one is out); the status line shows its answer, and each answer moves
// `revision`, so the open tab reads what the request left.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { messageOf, type AdminApi } from "./api.ts";
import { OVERVIEW, Overview } from "./Overview.tsx";
import type { Run } from "./section.ts";
import { TABS, type Tab, type TabProps } from "./tabs.ts";
import { testids } from "./testids.ts";
import type { AdminMe } from "./types.ts";

type Status = { kind: "idle" } | { kind: "working" } | { kind: "done"; text: string } | { kind: "failed"; text: string };

const OVERVIEW_TAB: Tab = { id: OVERVIEW, label: "Overview", order: 0, View: Overview };

const ALL: readonly Tab[] = [OVERVIEW_TAB, ...TABS];

/** The hash's tab, or Overview. */
function openTab(): Tab {
  const id = window.location.hash.slice(1);
  return ALL.find((tab) => tab.id === id) ?? OVERVIEW_TAB;
}

export function Dashboard({ api, me, onSignOut }: { api: AdminApi; me: AdminMe; onSignOut: () => void }): ReactElement {
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const [revision, setRevision] = useState(0);
  const [open, setOpen] = useState(openTab);
  const busy = useRef(false);

  useEffect(() => {
    const follow = (): void => {
      setOpen(openTab());
    };
    window.addEventListener("hashchange", follow);
    return () => {
      window.removeEventListener("hashchange", follow);
    };
  }, []);

  const run = useCallback<Run>((action) => {
    if (busy.current) return;
    busy.current = true;
    setStatus({ kind: "working" });
    action().then(
      (text) => {
        busy.current = false;
        setStatus({ kind: "done", text });
        setRevision((count) => count + 1);
      },
      (cause: unknown) => {
        busy.current = false;
        setStatus({ kind: "failed", text: messageOf(cause) });
      },
    );
  }, []);

  const props: TabProps = { api, revision, working: status.kind === "working", run, me, onSignOut };
  const { View } = open;

  return (
    <main data-testid={testids.dashboard}>
      <h1>JackiOh dev dashboard</h1>
      <nav className="tabs row" aria-label="Views">
        {ALL.map((tab) => (
          <a
            key={tab.id}
            href={`#${tab.id}`}
            data-testid={testids.tab(tab.id)}
            aria-current={tab.id === open.id ? "page" : undefined}
          >
            {tab.label}
          </a>
        ))}
      </nav>
      <div data-testid={testids.tabPanel} data-tab={open.id}>
        <View key={open.id} {...props} />
      </div>
      <p
        className={`status ${status.kind}`}
        data-testid={testids.status}
        data-state={status.kind}
        role="status"
        aria-live="polite"
      >
        {status.kind === "working" ? "Working…" : status.kind === "idle" ? "" : status.text}
      </p>
    </main>
  );
}
