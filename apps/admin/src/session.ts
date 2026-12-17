// The session lives in this tab's `sessionStorage` alone, never `localStorage`, so closing the tab forgets
// it; renewed before expiry (R194). Non-production builds also take the e2e fixture's session from
// `localStorage` (as apps/web/src/net/session.ts); Vite folds that away in production (build.test.ts).

import { useCallback, useEffect, useRef, useState } from "react";

import type { TokenSource } from "./api.ts";
import { AuthError, refreshSession, revokeSession, type Session } from "./auth.ts";
import { AUTH_SESSION_REFRESH_MARGIN_SECONDS, AUTH_SESSION_RENEWAL_FLOOR_SECONDS, MS_PER_SECOND } from "./wire.ts";

export const SESSION_STORAGE_KEY = "jackioh.admin.session";

/** e2e/support/config.ts `SESSION_STORAGE_KEY`; read by no production build. */
export const E2E_SESSION_STORAGE_KEY = "jackioh.e2e.session";

const REFRESH_MARGIN_MS = AUTH_SESSION_REFRESH_MARGIN_SECONDS * MS_PER_SECOND;
const RENEWAL_FLOOR_MS = AUTH_SESSION_RENEWAL_FLOOR_SECONDS * MS_PER_SECOND;

function storage(kind: "sessionStorage" | "localStorage"): Storage | null {
  try {
    return typeof window === "undefined" ? null : window[kind];
  } catch {
    return null;
  }
}

function read(kind: "sessionStorage" | "localStorage", key: string): string | null {
  try {
    return storage(kind)?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

function remove(kind: "sessionStorage" | "localStorage", key: string): void {
  try {
    storage(kind)?.removeItem(key);
  } catch {
    // Blocked storage held nothing.
  }
}

/** Untrusted storage never crashes the boot, and is a session only with a non-empty token. */
export function parseSession(raw: string | null): Session | null {
  if (raw === null) return null;
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return null;
  }
  if (typeof value !== "object" || value === null) return null;
  const { accessToken, refreshToken, expiresAt } = value as Record<string, unknown>;
  if (typeof accessToken !== "string" || accessToken.length === 0) return null;
  return {
    accessToken,
    refreshToken: typeof refreshToken === "string" && refreshToken.length > 0 ? refreshToken : null,
    expiresAt: typeof expiresAt === "number" && Number.isFinite(expiresAt) ? expiresAt : null,
  };
}

export function bootSession(): Session | null {
  if (import.meta.env.MODE !== "production") {
    const fixture = parseSession(read("localStorage", E2E_SESSION_STORAGE_KEY));
    if (fixture !== null) return { accessToken: fixture.accessToken, refreshToken: null, expiresAt: null };
  }
  return parseSession(read("sessionStorage", SESSION_STORAGE_KEY));
}

/** Whether the tab's storage kept the session (R7089000); a refused one stays in memory until the tab is left. */
export function storeSession(session: Session): boolean {
  try {
    const store = storage("sessionStorage");
    if (store === null) return false;
    store.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
    return true;
  } catch {
    return false;
  }
}

export function forgetSession(): void {
  remove("sessionStorage", SESSION_STORAGE_KEY);
  if (import.meta.env.MODE !== "production") remove("localStorage", E2E_SESSION_STORAGE_KEY);
}

/** Close to expiry, renewable, and not just tried: a failed renewal waits out the floor too. */
export function dueForRenewal(session: Session, now: number, lastRenewal: number | null): boolean {
  if (session.refreshToken === null || session.expiresAt === null) return false;
  if (lastRenewal !== null && now - lastRenewal < RENEWAL_FLOOR_MS) return false;
  return session.expiresAt - now <= REFRESH_MARGIN_MS;
}

export type SessionKeeper = {
  session: Session | null;
  /** `null` after a plain sign-out. */
  notice: string | null;
  /** A fresh sign-in the tab's storage refused (R7089000): held in memory, gone on reload. */
  unkept: boolean;
  /** Try again: store the held session once more. */
  keepAgain: () => void;
  adopt: (session: Session) => void;
  end: (notice: string | null) => void;
  token: TokenSource;
};

export function useSession(): SessionKeeper {
  const [session, setSession] = useState<Session | null>(bootSession);
  const [notice, setNotice] = useState<string | null>(null);
  const [unkept, setUnkept] = useState(false);
  const current = useRef(session);
  const lastRenewal = useRef<number | null>(null);

  /** Whether the tab kept `next`; a renewal ignores the answer, a sign-in shows it (R7089000). */
  const replace = useCallback((next: Session | null): boolean => {
    current.current = next;
    setSession(next);
    if (next === null) {
      forgetSession();
      setUnkept(false);
      return true;
    }
    const kept = storeSession(next);
    if (kept) setUnkept(false);
    return kept;
  }, []);

  const adopt = useCallback(
    (next: Session) => {
      setNotice(null);
      lastRenewal.current = null;
      if (!replace(next)) setUnkept(true);
    },
    [replace],
  );

  const keepAgain = useCallback(() => {
    const held = current.current;
    if (held !== null && storeSession(held)) setUnkept(false);
  }, []);

  const end = useCallback(
    (message: string | null) => {
      const held = current.current;
      replace(null);
      setNotice(message);
      if (held !== null) void revokeSession(held);
    },
    [replace],
  );

  const renew = useCallback(async (): Promise<Session> => {
    const held = current.current;
    if (held === null || held.refreshToken === null) throw new AuthError("sessionEnded");
    try {
      const next = await refreshSession(held.refreshToken);
      lastRenewal.current = Date.now();
      if (current.current === held) replace(next);
      return current.current ?? next;
    } catch (cause) {
      lastRenewal.current = Date.now();
      if (cause instanceof AuthError && cause.failure === "sessionEnded" && current.current === held) end(cause.message);
      throw cause;
    }
  }, [replace, end]);

  const token = useCallback(async (): Promise<string> => {
    const held = current.current;
    if (held === null) throw new AuthError("sessionEnded");
    if (!dueForRenewal(held, Date.now(), lastRenewal.current)) return held.accessToken;
    try {
      return (await renew()).accessToken;
    } catch (cause) {
      // Unreachable: the server judges the held token.
      if (cause instanceof AuthError && cause.failure === "sessionEnded") throw cause;
      return held.accessToken;
    }
  }, [renew]);

  // So a dashboard left open stays signed in.
  useEffect(() => {
    if (session === null || session.refreshToken === null || session.expiresAt === null) return;
    const floor = lastRenewal.current === null ? 0 : lastRenewal.current + RENEWAL_FLOOR_MS;
    const at = Math.max(session.expiresAt - REFRESH_MARGIN_MS, floor);
    const timer = setTimeout(
      () => {
        renew().catch(() => undefined);
      },
      Math.max(0, at - Date.now()),
    );
    return () => {
      clearTimeout(timer);
    };
  }, [session, renew]);

  return { session, notice, unkept, keepAgain, adopt, end, token };
}
