// Client view of §9.4's server gate (rule 7): pending accounts to `/activate`, anonymous to `/login`.
// R194 renews near expiry or after a 401 and tries a failed renewal again; R632 re-reads after storage or
// bfcache changes; R2630000 opens on the last answer and reads again, R3206000 not at all inside
// `READ_CACHE_FRESH_MS`.

import { useEffect, useLayoutEffect, useRef, useState } from "react";

import {
  AUTH_SESSION_REFRESH_MARGIN_SECONDS,
  AUTH_SESSION_RENEWAL_FLOOR_SECONDS,
} from "@jackioh/server-config";
import { sessionIdFromToken, subjectFromToken } from "../auth/redirect.ts";
import {
  ApiRequestError,
  ApiUnreachableError,
  apiRequest,
  bodylessMessage,
  getMe,
  retryAfterMsOf,
  type MeResponse,
  type RequestOptions,
} from "./api.ts";
import { AuthError, authConfig, refreshSession, revokeSession, sessionNearExpiry } from "./auth.ts";
import { noteBattlegroundsOpen } from "./battlegroundsOpen.ts";
import { isDeviceKey, readGuest } from "./guest.ts";
import { noteGuestPlay } from "./guestPlay.ts";
import { noteJlardsOpen } from "./jlardsOpen.ts";
import { cachedRead, forgetRead, freshRead, keepRead } from "./readCache.ts";
import { clearSession, isSessionStorageKey, readSession, writeSession, type Session } from "./session.ts";
import { messageOf } from "./errors.ts";

export type Account =
  | { kind: "loading" }
  /** No session, or the server refused the token; `expired`: a refused renewal cleared it (R194). */
  | { kind: "anonymous"; reason?: "expired" }
  /** Unreachable or unexpected. `retryAfterMs` is a rate limit's wait (R192), counted down before `retry`. */
  | ({ kind: "error"; retry?: () => void } & ReadFailure)
  | {
      kind: "ready";
      token: string;
      me: MeResponse;
      /** Epoch ms, this device's clock. */
      expiresAt?: number | null;
      /** R194 */
      renewable?: boolean;
    };

function renewableToken(session: Session): string | null {
  const token = session.refreshToken;
  if (typeof token !== "string" || token.length === 0) return null;
  // A build with no provider configured cannot renew anything.
  if (authConfig() === null) return null;
  return token;
}

export function isUnauthorized(cause: unknown): boolean {
  return cause instanceof ApiRequestError && cause.status === 401;
}

/** What the gate says for R109's API limit; the wait is counted down beside it (R192). */
export const GATE_RATE_LIMITED_MESSAGE = "Too many requests from this account or network. Wait a moment, then try again.";

/** The error's own sentence; a rate limit gets ours and its wait (R192). */
function errorAccount(cause: unknown, retry: () => void): Account {
  const failure = readFailureOf(cause);
  if (failure.reason === "busy") return { kind: "error", ...failure, message: GATE_RATE_LIMITED_MESSAGE, retry };
  return { kind: "error", ...failure, retry };
}

/** R7364000. */
export type FailureReason = "offline" | "busy" | "signedOut" | "server";

/** A screen's own failed read (R192, R7364000). */
export type ReadFailure = {
  message: string;
  retryAfterMs?: number;
  reason?: FailureReason;
  status?: number;
  detail?: string;
};

/** A request or lazy chunk that never arrived. */
const TRANSPORT_WORDS = /fetch|network|load failed|import/iu;

export function failureReasonOf(cause: unknown): FailureReason {
  if (cause instanceof ApiUnreachableError) return "offline";
  if (cause instanceof ApiRequestError) {
    if (cause.status === 429 || cause.code === "rate_limited") return "busy";
    if (cause.status === 401) return "signedOut";
    return "server";
  }
  if (cause instanceof TypeError && TRANSPORT_WORDS.test(cause.message)) return "offline";
  return "server";
}

function detailOf(cause: unknown, reason: FailureReason): string | undefined {
  if (reason === "offline" || reason === "busy") return undefined;
  if (cause instanceof ApiRequestError) return cause.message === bodylessMessage(cause.status) ? undefined : cause.message;
  const message = messageOf(cause).trim();
  return message === "" ? undefined : message;
}

export function readFailureOf(cause: unknown): ReadFailure {
  const wait = retryAfterMsOf(cause);
  const reason = failureReasonOf(cause);
  const detail = detailOf(cause, reason);
  return {
    message: messageOf(cause),
    reason,
    ...(cause instanceof ApiRequestError ? { status: cause.status } : {}),
    ...(detail === undefined ? {} : { detail }),
    ...(wait === null ? {} : { retryAfterMs: wait }),
  };
}

type Renewal = { ok: true; session: Session } | { ok: false; account: Account };

function differentAccounts(a: string, b: string): boolean {
  const first = subjectFromToken(a);
  const second = subjectFromToken(b);
  return first !== null && second !== null && first !== second;
}

/** Renew only the session that started the read: a changed store wins; an account mismatch ends it. */
async function renew(stale: Session, refreshToken: string, retry: () => void): Promise<Renewal> {
  const stored = readSession();
  if (stored === null) return { ok: false, account: { kind: "anonymous" } };
  if (stored.accessToken !== stale.accessToken) return { ok: true, session: stored };
  try {
    const session = await refreshSession(refreshToken);
    const now = readSession();
    if (now === null) {
      void revokeSession(session.accessToken);
      return { ok: false, account: { kind: "anonymous" } };
    }
    if (now.accessToken !== stale.accessToken) return { ok: true, session: now };
    if (differentAccounts(stale.accessToken, session.accessToken)) {
      clearSession();
      void revokeSession(session.accessToken);
      return { ok: false, account: { kind: "anonymous", reason: "expired" } };
    }
    writeSession(session);
    return { ok: true, session };
  } catch (cause) {
    if (cause instanceof AuthError && cause.failure === "sessionEnded") {
      // One signed in meanwhile is not this one's to end.
      const now = readSession();
      if (now === null || now.accessToken === stale.accessToken) clearSession();
      return { ok: false, account: { kind: "anonymous", reason: "expired" } };
    }
    return { ok: false, account: errorAccount(cause, retry) };
  }
}

/** R2630000: the path the gate's last answer is kept under, among the menus' (`readCache.ts`). */
const ME_PATH = "/api/auth/me";

/** R2630000: only an active account that owes nothing; a redirect, ban or prompt never rests on a kept answer. */
function opensAtOnce(me: MeResponse): boolean {
  return (
    me.profile.status === "active" &&
    me.ageCheckOwed !== true &&
    me.termsOwed !== true &&
    me.username?.promptOwed !== true
  );
}

/** R2630000: what a gate starts from: the page's last answer for this tab's session, or `loading`. */
function startingAccount(): Account {
  const session = readSession();
  if (session === null) return { kind: "loading" };
  const me = cachedRead<MeResponse>(session.accessToken, ME_PATH);
  return me !== undefined && opensAtOnce(me) ? readyAccount(session, me) : { kind: "loading" };
}

/**
 * R3206000: a fresh kept answer for an account that owes nothing sends no read. The server still
 * enforces every gate (rule 7): a refusal arrives on the next request that needs it.
 */
function freshAccount(session: Session): MeResponse | undefined {
  const me = freshRead<MeResponse>(session.accessToken, ME_PATH);
  return me !== undefined && opensAtOnce(me) ? me : undefined;
}

/** R3207003: this tab's last kept answer, any age; undefined before a read or after sign-out or a change. */
export function keptAccount(): MeResponse | undefined {
  const session = readSession();
  return session === null ? undefined : cachedRead<MeResponse>(session.accessToken, ME_PATH);
}

/** R3207003: whether `me` is fresh: a gate may open on any age (R2630000), so not every answer stands in for a read. */
export function isFreshAccount(me: MeResponse): boolean {
  const session = readSession();
  return session !== null && freshRead<MeResponse>(session.accessToken, ME_PATH) === me;
}

function readyAccount(session: Session, me: MeResponse): Account {
  return {
    kind: "ready",
    token: session.accessToken,
    me,
    expiresAt: typeof session.expiresAt === "number" && Number.isFinite(session.expiresAt) ? session.expiresAt : null,
    renewable: renewableToken(session) !== null,
  };
}

/**
 * R194: the provider renewed it and the server still refuses it, as it does everybody the login signed out
 * everywhere or shut out (R10222008). Held on to, it would have `/login` take the player for signed in.
 */
function endRefused(refused: Session): Account {
  const now = readSession();
  // One signed in meanwhile is not this one's to end.
  if (now !== null && now.accessToken !== refused.accessToken) return { kind: "anonymous" };
  if (now !== null) {
    clearSession();
    void revokeSession(refused.accessToken);
  }
  return { kind: "anonymous", reason: "expired" };
}

async function resolveAccount(retry: () => void): Promise<Account> {
  let session = readSession();
  if (session === null) return { kind: "anonymous" };

  let renewed = false;
  const early = renewableToken(session);
  if (early !== null && sessionNearExpiry(session, Date.now())) {
    const renewal = await renew(session, early, retry);
    if (!renewal.ok) return renewal.account;
    session = renewal.session;
    renewed = true;
  }

  const kept = freshAccount(session);
  if (kept !== undefined) return readyAccount(session, kept);

  try {
    const me = await getMe(session.accessToken);
    return readyAccount(session, me);
  } catch (cause) {
    if (!isUnauthorized(cause)) return errorAccount(cause, retry);
  }

  // A 401 is no session, unless a refresh token is still unspent on this read.
  if (renewed) return endRefused(session);
  const late = renewableToken(session);
  if (late === null) return { kind: "anonymous" };

  const renewal = await renew(session, late, retry);
  if (!renewal.ok) return renewal.account;
  try {
    const me = await getMe(renewal.session.accessToken);
    return readyAccount(renewal.session, me);
  } catch (cause) {
    if (isUnauthorized(cause)) return endRefused(renewal.session);
    return errorAccount(cause, retry);
  }
}

const ACCOUNT_CHANGED = "jackioh:account-changed";

/** Tells every `useAccount` in this tab to read again (a renewal, or the status moved on elsewhere). */
export function announceAccountChange(): void {
  if (typeof window === "undefined") return;
  // R2630000: the next screen's gate waits for the account as it now is.
  forgetRead(readSession()?.accessToken ?? null, ME_PATH);
  window.dispatchEvent(new Event(ACCOUNT_CHANGED));
}

/** Hears `announceAccountChange`; answers the function that stops hearing. */
export function onAccountChange(listener: () => void): () => void {
  window.addEventListener(ACCOUNT_CHANGED, listener);
  return () => {
    window.removeEventListener(ACCOUNT_CHANGED, listener);
  };
}

export type UnauthorizedOutcome =
  /** Retry once with `token`. */
  | { kind: "renewed"; token: string }
  /** `expired` when the provider refused the renewal (R194). */
  | { kind: "signedOut"; expired: boolean }
  /** Another account: a request is never resent as another. */
  | { kind: "switched" }
  /** Provider unreachable; the session is kept. */
  | { kind: "failed" };

/** `renewed`, unless the session to retry with belongs to another account than `token` did. */
function renewedAs(token: string, next: string): UnauthorizedOutcome {
  return differentAccounts(token, next) ? { kind: "switched" } : { kind: "renewed", token: next };
}

/** R194 for a screen's own 401: renew once, sharing any renewal in flight. */
export async function renewAfterUnauthorized(token: string): Promise<UnauthorizedOutcome> {
  const session = readSession();
  if (session === null) return { kind: "signedOut", expired: false };
  // Someone renewed while this request was out: retry with what storage holds now.
  if (session.accessToken !== token) return renewedAs(token, session.accessToken);
  const refreshToken = renewableToken(session);
  if (refreshToken === null) return { kind: "signedOut", expired: false };
  const renewal = await renew(session, refreshToken, () => undefined);
  if (renewal.ok) return renewedAs(token, renewal.session.accessToken);
  if (renewal.account.kind === "anonymous") {
    return { kind: "signedOut", expired: renewal.account.reason === "expired" };
  }
  return { kind: "failed" };
}

/** `switched`: another account; every screen was told to read again. */
export type RenewedCall<T> =
  | { kind: "ok"; value: T }
  | { kind: "signedOut"; expired: boolean }
  | { kind: "switched" };

/** R194: on a 401 renew once, tell this tab's screens, and call again; other failures are the call's own. */
export async function callWithRenewal<T>(token: string, call: (token: string) => Promise<T>): Promise<RenewedCall<T>> {
  try {
    return { kind: "ok", value: await call(token) };
  } catch (cause) {
    if (!isUnauthorized(cause)) throw cause;
    // A guest's key has nothing to renew it with (R10417000).
    if (isDeviceKey(token)) return { kind: "signedOut", expired: false };
    const renewal = await renewAfterUnauthorized(token);
    if (renewal.kind === "signedOut") return { kind: "signedOut", expired: renewal.expired };
    if (renewal.kind === "failed") throw cause;
    announceAccountChange();
    if (renewal.kind === "switched") return { kind: "switched" };
    return { kind: "ok", value: await call(renewal.token) };
  }
}

/** What a call made with no usable session gets: the refusal the server gives a missing token. */
const SIGNED_OUT = { code: "unauthorized", message: "Sign in to continue." } as const;

/** `call` as the signed-in account (#936: S8 signatures take no token), read at each call. */
export async function withSession<T>(call: (token: string) => Promise<T>): Promise<T> {
  const session = readSession();
  if (session === null) throw new ApiRequestError(401, SIGNED_OUT);
  const answer = await callWithRenewal(session.accessToken, call);
  if (answer.kind === "ok") return answer.value;
  throw new ApiRequestError(401, SIGNED_OUT);
}

/** `path` as the signed-in account (`withSession`); the token goes last, so no option replaces it. */
export function sessionRequest<T>(path: string, options: Omit<RequestOptions, "token"> = {}): Promise<T> {
  return withSession((token) => apiRequest<T>(path, { ...options, token }));
}

/**
 * `path` as whoever plays here: the signed-in account, else this device's guest (R10420000). A key the server
 * refuses, or none, has the gate read again, and it asks the visitor (`auth/GuestGate.tsx`).
 */
export async function playerRequest<T>(path: string, options: Omit<RequestOptions, "token"> = {}): Promise<T> {
  if (readSession() !== null) return sessionRequest<T>(path, options);
  try {
    const guest = readGuest();
    if (guest === null) throw new ApiRequestError(401, SIGNED_OUT);
    return await apiRequest<T>(path, { ...options, token: guest.key });
  } catch (cause) {
    if (isUnauthorized(cause)) announceAccountChange();
    throw cause;
  }
}

/** Two tokens of the same provider session (a renewal rotated it), when both name one. */
function sameSession(a: string, b: string): boolean {
  const first = sessionIdFromToken(a);
  return first !== null && first === sessionIdFromToken(b);
}

function tokenNearExpiry(account: Extract<Account, { kind: "ready" }>, now: number): boolean {
  const expiresAt = account.expiresAt;
  return typeof expiresAt === "number" && expiresAt - now <= AUTH_SESSION_REFRESH_MARGIN_SECONDS * 1000;
}

/** What a read leaves on screen; a first read and a retry start from `loading`, so show what they found. */
export function settleAccount(previous: Account, next: Account, now: number): Account {
  if (previous.kind !== "ready") return next;
  if (next.kind === "error") {
    // A failed background re-read keeps the screen, unless the device now holds another session (or none).
    const stored = readSession();
    if (stored !== null && !differentAccounts(previous.token, stored.accessToken)) return previous;
    return next;
  }
  if (
    next.kind === "ready" &&
    next.token !== previous.token &&
    next.me.profile.id === previous.me.profile.id &&
    sameSession(previous.token, next.token) &&
    !tokenNearExpiry(previous, now)
  ) {
    // Renewed elsewhere: the held token is still good for a while.
    return { ...next, token: previous.token, expiresAt: previous.expiresAt ?? null };
  }
  return next;
}

/** `setTimeout`'s own ceiling (a signed 32-bit millisecond count); a longer wait fires at once. */
const LONGEST_TIMER_MS = 2_147_483_647;

/** R194: the longest wait between the tries of a renewal that keeps failing, once the token has expired. */
const LONGEST_RENEWAL_RETRY_MS = 60_000;

/**
 * R194: re-read near expiry and on wake, no more often than the floor, so short tokens cannot loop. A renewal
 * that fails leaves `renewAt` as it was, so the timer is set again: at the floor until the token expires, then
 * at doubling waits. A new expiry, or a refusal, runs the effect's cleanup and ends the tries.
 */
function useRenewalBeforeExpiry(account: Account, reread: () => void): void {
  const renewAt =
    account.kind === "ready" && account.renewable === true && typeof account.expiresAt === "number"
      ? account.expiresAt - AUTH_SESSION_REFRESH_MARGIN_SECONDS * 1000
      : null;
  const lastRenewal = useRef<number | null>(null);

  useEffect(() => {
    if (renewAt === null) return;
    const floor = AUTH_SESSION_RENEWAL_FLOOR_SECONDS * 1000;
    const expiresAt = renewAt + AUTH_SESSION_REFRESH_MARGIN_SECONDS * 1000;
    let wait = floor;
    const dueAt = (gap: number): number =>
      Math.max(renewAt, lastRenewal.current === null ? 0 : lastRenewal.current + gap);
    let timer: number | undefined;
    const schedule = (): void => {
      window.clearTimeout(timer);
      timer = window.setTimeout(fire, Math.min(Math.max(0, dueAt(wait) - Date.now()), LONGEST_TIMER_MS));
    };
    // A timer can fire before `Date.now()` says it is due (a long task lags its clock): wait out the rest.
    function fire(): void {
      const now = Date.now();
      if (now < dueAt(wait)) {
        schedule();
        return;
      }
      lastRenewal.current = now;
      wait = now < expiresAt ? floor : Math.min(wait * 2, LONGEST_RENEWAL_RETRY_MS);
      schedule();
      reread();
    }
    // A wake, or the network's return, is held to the floor alone, and the waits grow from there again.
    const onWake = (): void => {
      if (document.visibilityState === "hidden") return;
      wait = floor;
      fire();
    };
    schedule();
    document.addEventListener("visibilitychange", onWake);
    window.addEventListener("focus", onWake);
    window.addEventListener("pageshow", onWake);
    window.addEventListener("online", onWake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onWake);
      window.removeEventListener("focus", onWake);
      window.removeEventListener("pageshow", onWake);
      window.removeEventListener("online", onWake);
    };
  }, [renewAt, reread]);
}

export function useAccount(): Account {
  const [attempt, setAttempt] = useState(0);
  const [account, setAccount] = useState<Account>(startingAccount);
  const [reread] = useState(() => (): void => {
    setAttempt((count) => count + 1);
  });

  useRenewalBeforeExpiry(account, reread);

  // R2630000: kept in the commit that draws it, so a late effect never undoes a later change.
  // R3206000: not the answer the gate opened on, or the fresh window would never close.
  useLayoutEffect(() => {
    if (account.kind !== "ready") return;
    // R9249051: a server that does not say has it closed.
    noteBattlegroundsOpen(account.me.battlegroundsOpen === true);
    noteJlardsOpen(account.me.jlardsOpen === true);
    noteGuestPlay(account.me.guestPlay === true);
    if (cachedRead(account.token, ME_PATH) !== account.me) keepRead(account.token, ME_PATH, account.me);
  }, [account]);

  useEffect(() => {
    let canceled = false;
    const retry = (): void => {
      setAccount({ kind: "loading" });
      setAttempt((count) => count + 1);
    };

    resolveAccount(retry)
      .then((next) => {
        if (!canceled) setAccount((previous) => settleAccount(previous, next, Date.now()));
      })
      .catch((cause: unknown) => {
        if (!canceled) setAccount((previous) => settleAccount(previous, errorAccount(cause, retry), Date.now()));
      });

    // Another tab changed the session: read again, keeping the screen so it does not flash "Checking…".
    const onStorage = (event: StorageEvent): void => {
      if (event.key !== null && !isSessionStorageKey(event.key)) return;
      setAttempt((count) => count + 1);
    };
    const onChanged = (): void => {
      setAttempt((count) => count + 1);
    };
    // Restored from bfcache: the account may have changed.
    const onPageShow = (event: PageTransitionEvent): void => {
      if (event.persisted) setAttempt((count) => count + 1);
    };
    window.addEventListener("storage", onStorage);
    window.addEventListener(ACCOUNT_CHANGED, onChanged);
    window.addEventListener("pageshow", onPageShow);

    return () => {
      canceled = true;
      window.removeEventListener("storage", onStorage);
      window.removeEventListener(ACCOUNT_CHANGED, onChanged);
      window.removeEventListener("pageshow", onPageShow);
    };
  }, [attempt]);

  return account;
}
