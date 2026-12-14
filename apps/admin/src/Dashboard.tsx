// The dashboard in tabs. Only the open tab is mounted, so only its reads
// issue; the tab lives in the URL hash, so a reload keeps it.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { ApiError, messageOf, type AdminApi } from "./api.ts";
import { AuthLossProvider, FORBIDDEN, isAuthLoss } from "./authLoss.ts";
import { Forbidden } from "./Forbidden.tsx";
import { tabIdOfHash } from "./hash.ts";
import type { Run } from "./section.ts";
import { tabs } from "./tabs.ts";
import { testids } from "./testids.ts";
import type { AdminMe } from "./types.ts";

type Status = { kind: "idle" } | { kind: "working" } | { kind: "done"; text: string } | { kind: "failed"; text: string };

function tabFromHash(): string {
  const id = tabIdOfHash(window.location.hash);
  return tabs.some((tab) => tab.id === id) ? id : "overview";
}

export function Dashboard({
  api,
  me,
  onSignOut,
  onSessionEnded,
}: {
  api: AdminApi;
  me: AdminMe;
  onSignOut: () => void;
  onSessionEnded: (message: string) => void;
}): ReactElement {
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const [revision, setRevision] = useState(0);
  const [openId, setOpenId] = useState<string>(() => tabFromHash());
  const busy = useRef(false);
  const [forbidden, setForbidden] = useState<string | null>(null);
  const refused = useRef(false);
  const authLost = useCallback(
    (refusal: ApiError) => {
      if (refused.current) return;
      refused.current = true;
      if (refusal.status === FORBIDDEN) setForbidden(refusal.message);
      else onSessionEnded(refusal.message);
    },
    [onSessionEnded],
  );

  useEffect(() => {
    const onHash = (): void => {
      setOpenId(tabFromHash());
    };
    window.addEventListener("hashchange", onHash);
    return () => {
      window.removeEventListener("hashchange", onHash);
    };
  }, []);

  const open = useCallback((id: string) => {
    window.location.hash = `#/${id}`;
    setOpenId(id);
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
        if (isAuthLoss(cause)) {
          authLost(cause);
          return;
        }
        setStatus({ kind: "failed", text: messageOf(cause) });
        if (cause instanceof ApiError) setRevision((count) => count + 1);
      },
    );
  }, [authLost]);

  const current = tabs.find((tab) => tab.id === openId) ?? tabs[0];
  if (current === undefined) throw new Error("the dashboard has no tabs");

  if (forbidden !== null) return <Forbidden message={forbidden} onSignOut={onSignOut} />;

  return (
    <main data-testid={testids.dashboard}>
      <h1>JackiOh dev dashboard</h1>
      <nav data-testid={testids.tabs} aria-label="Dashboard tabs">
        <div className="row" role="tablist">
          {tabs.map((tab) => (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={openId === tab.id}
              data-testid={testids.tab(tab.id)}
              onClick={() => {
                open(tab.id);
              }}
            >
              {tab.title}
            </button>
          ))}
        </div>
      </nav>
      <AuthLossProvider value={authLost}>
        <current.Panel
          api={api}
          me={me}
          onSignOut={onSignOut}
          revision={revision}
          working={status.kind === "working"}
          run={run}
        />
      </AuthLossProvider>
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
