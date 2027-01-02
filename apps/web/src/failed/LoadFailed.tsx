// R7364000: a menu panel's failed read: what, why, the technical words, Try again.

import { useEffect, useId, useState, type ReactElement, type ReactNode } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import { announceAccountChange, type ReadFailure } from "../net/gate.ts";
import { useCountdown } from "../auth/cooldown.ts";

import "./failed.css";

export const loadFailedTestid = {
  root: "load-failed",
  mark: "load-failed-mark",
  reason: "load-failed-reason",
  detail: "load-failed-detail",
  retry: "load-failed-retry",
} as const;

export type LoadFailedProps = {
  /** Through `t()`: "Your cards didn't load." */
  what: string;
  failure?: ReadFailure | null;
  onRetry: () => void;
  busy?: boolean;
  testId?: string;
  retryTestId?: string;
  /** After the player's own act; else a `status`. */
  alert?: boolean;
  compact?: boolean;
  children?: ReactNode;
};

type Why = NonNullable<ReadFailure["reason"]> | "unknown";

function useOnline(): boolean {
  const [online, setOnline] = useState(() => (typeof navigator === "undefined" ? true : navigator.onLine));
  useEffect(() => {
    if (typeof window === "undefined") return;
    const markOnline = (): void => setOnline(true);
    const markOffline = (): void => setOnline(false);
    window.addEventListener("online", markOnline);
    window.addEventListener("offline", markOffline);
    return () => {
      window.removeEventListener("online", markOnline);
      window.removeEventListener("offline", markOffline);
    };
  }, []);
  return online;
}

function whyOf(failure: ReadFailure | null | undefined, online: boolean): Why {
  if (failure?.reason !== undefined) return failure.reason;
  if (failure !== null && failure !== undefined) return "server";
  return online ? "unknown" : "offline";
}

function reasonWords(why: Why, wait: number): string {
  switch (why) {
    case "offline":
      return t("Couldn't reach JackiOh. Check your connection, then try again.");
    case "busy":
      return wait > 0
        ? `${t("Too many requests at once.")} ${t("You can try again in {seconds} s.", { seconds: formatNumber(wait) })}`
        : t("Too many requests from this account or network. Wait a moment, then try again.");
    case "signedOut":
      return t("Your sign-in may have run out. Try again, and sign in if asked.");
    case "server":
      return t("Something went wrong on our side. Try again in a moment.");
    case "unknown":
      return t("Try again in a moment.");
  }
}

function detailWords(failure: ReadFailure | null | undefined): string | null {
  if (failure === null || failure === undefined) return null;
  const status = failure.status === undefined ? null : t("Error {status}", { status: String(failure.status) });
  // R711000: the server's refusal is English on the wire, so it is looked up where it is displayed.
  const words = failure.detail === undefined ? null : t(failure.detail);
  if (status !== null && words !== null) return `${status} · ${words}`;
  return status ?? words;
}

/** The empty state's tankard, knocked over. */
function Spilled(): ReactElement {
  return (
    <svg viewBox="0 0 24 24" width="36" height="36" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <path d="M5 4v11" />
      <path d="M5 5h9a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H5" />
      <path d="M8 15v2.5a2.5 2.5 0 0 0 2.5 2.5h0a2.5 2.5 0 0 0 2.5-2.5V15" />
      <path d="M16 10h2.5M19 7.5l1.5-1.5M19 12.5l1.5 1.5" />
    </svg>
  );
}

export function LoadFailed({
  what,
  failure,
  onRetry,
  busy = false,
  testId,
  retryTestId,
  alert = false,
  compact = false,
  children,
}: LoadFailedProps): ReactElement {
  const wait = useCountdown(failure?.reason === "busy" ? failure.retryAfterMs : undefined);
  const online = useOnline();
  const why = whyOf(failure, online);
  const detail = detailWords(failure);
  const wordsId = useId();
  const retry = (): void => {
    // R194: the gate renews the session or asks for a sign-in.
    if (failure?.reason === "signedOut") announceAccountChange();
    onRetry();
  };
  return (
    <div
      className={compact ? "failed-state failed-state--compact" : "failed-state"}
      data-testid={loadFailedTestid.root}
      data-reason={why}
      role={alert ? "alert" : "status"}
    >
      <span className="failed-state__mark" aria-hidden="true" data-testid={loadFailedTestid.mark}>
        <Spilled />
      </span>
      <div className="failed-state__body">
        <div className="failed-state__words" id={wordsId} data-testid={testId}>
          <p className="failed-state__title">{what}</p>
          <p className="failed-state__reason" data-testid={loadFailedTestid.reason}>
            {reasonWords(why, wait)}
          </p>
          {detail === null ? null : (
            <p className="failed-state__detail" data-testid={loadFailedTestid.detail}>
              {detail}
            </p>
          )}
        </div>
        <div className="failed-state__actions">
          <button
            type="button"
            className="button-secondary failed-state__retry"
            data-testid={retryTestId ?? loadFailedTestid.retry}
            aria-describedby={wordsId}
            disabled={busy || wait > 0}
            onClick={retry}
          >
            {wait > 0 ? t("Try again in {seconds} s", { seconds: formatNumber(wait) }) : t("Try again")}
          </button>
          {children}
        </div>
      </div>
    </div>
  );
}
