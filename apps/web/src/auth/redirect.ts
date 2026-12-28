// Emailed auth links, read once and scrubbed (R193, R323, R324, R3024000).
// `/login` exchanges a one-time PKCE code (R323); legacy sessions and errors arrive in fragments or queries (R324).
// Navigation after an auth link must use `paths`.

import {
  isAuthCode,
  isEmailLinkToken,
  isEmailLinkType,
  revokeSignedOutSession,
  type EmailLinkType,
} from "../net/auth.ts";
import { CONFIRMED_PARAMETER, RESET_PARAMETER, RESUME_PARAMETER, amplifyConfig, type ConfirmedLink } from "../net/amplifyAuth.ts";
import { paths } from "../net/navigate.ts";
import type { Session } from "../net/session.ts";
import { tokenClaim } from "./claims.ts";
import { getStored, readStoredJson, removeStored, sessionStorageOrNull, setStored } from "../net/storage.ts";

export type SessionLinkType = "signup" | "invite" | "magiclink" | "email_change";

export type AuthRedirect =
  | { kind: "none" }
  | { kind: "session"; session: Session; email: string | null; linkType: SessionLinkType }
  | { kind: "recovery"; session: Session; email: string | null }
  /** R323: a PKCE link's one-time code, for `/login` to exchange; never a session by itself. */
  | { kind: "code"; code: string }
  /** R3024000: a mailed link, nothing done yet: only the player's press goes on to the provider. */
  | { kind: "press"; token: string; linkType: EmailLinkType }
  /** R9324005, on Amplify: the mailed link has done its work already, and signed nobody in. */
  | { kind: "confirmed"; linkType: ConfirmedLink }
  /** R9324005, on Amplify: a reset link's token, which saves one new password. */
  | { kind: "reset"; token: string }
  /** `mailed` when the address says it was a mailed link's, never a provider's. */
  | { kind: "error"; failure: "linkExpired" | "linkDenied"; mailed?: true };

const AUTH_PARAMETERS: readonly string[] = [
  "access_token",
  "refresh_token",
  "expires_at",
  "expires_in",
  "token_type",
  "type",
  "error",
  "error_code",
  "error_description",
];

const CODE_PARAMETER = "code";

const TOKEN_PARAMETER = "token_hash";

const CODE_PATHS: ReadonlySet<string> = new Set([paths.login, paths.landing]);

function codeCounts(url: URL): boolean {
  return CODE_PATHS.has(url.pathname) && url.searchParams.has(CODE_PARAMETER);
}

function pressCounts(url: URL): boolean {
  return CODE_PATHS.has(url.pathname) && url.searchParams.has(TOKEN_PARAMETER);
}

/** R3024000: a token and a type this client knows, or nothing: neither is ever sent otherwise. */
function pressLink(params: URLSearchParams): AuthRedirect {
  const token = params.get(TOKEN_PARAMETER) ?? "";
  const linkType = params.get("type") ?? "";
  return isEmailLinkToken(token) && isEmailLinkType(linkType) ? { kind: "press", token, linkType } : NONE;
}

/** Amplify's returns (R9324005); a build without Amplify reads none of them. */
const AMPLIFY_PARAMETERS: readonly string[] = [RESUME_PARAMETER, CONFIRMED_PARAMETER, RESET_PARAMETER];
/** The backend's handles and reset tokens. Anything else is never sent. */
const AMPLIFY_VALUE_PATTERN = /^[\w.~-]{1,512}$/u;

function amplifyCounts(url: URL): boolean {
  return (
    amplifyConfig() !== null && CODE_PATHS.has(url.pathname) && AMPLIFY_PARAMETERS.some((name) => url.searchParams.has(name))
  );
}

function readAmplify(params: URLSearchParams): AuthRedirect {
  const confirmed = params.get(CONFIRMED_PARAMETER);
  const mailed = confirmed !== null || params.has(RESET_PARAMETER);
  if (params.has("error")) return { kind: "error", failure: "linkExpired", ...(mailed ? { mailed } : {}) };
  if (confirmed !== null) {
    return confirmed === "signup" || confirmed === "email_change" ? { kind: "confirmed", linkType: confirmed } : NONE;
  }
  const value = params.get(mailed ? "token" : RESUME_PARAMETER) ?? "";
  if (!AMPLIFY_VALUE_PATTERN.test(value)) return NONE;
  return mailed ? { kind: "reset", token: value } : { kind: "code", code: value };
}

const SESSION_TYPES: ReadonlySet<string> = new Set<SessionLinkType>(["signup", "invite", "magiclink", "email_change"]);

function isSessionLinkType(type: string): type is SessionLinkType {
  return SESSION_TYPES.has(type);
}

const NONE: AuthRedirect = { kind: "none" };

function fragmentParams(url: URL): URLSearchParams {
  return new URLSearchParams(url.hash.startsWith("#") ? url.hash.slice(1) : url.hash);
}

function hasAuthParameter(params: URLSearchParams): boolean {
  return AUTH_PARAMETERS.some((name) => params.has(name));
}

function positiveNumber(raw: string | null): number | null {
  if (raw === null || raw.trim().length === 0) return null;
  const value = Number(raw);
  return Number.isFinite(value) && value > 0 ? value : null;
}

/** Decodes an unverified email claim; `/login` acts only after server acceptance. */
export function emailFromToken(token: string): string | null {
  return tokenClaim(token, "email");
}

/** An unverified account claim, to compare renewed and stored sessions. */
export function subjectFromToken(token: string): string | null {
  return tokenClaim(token, "sub");
}

/** An unverified session claim, to distinguish a renewal from a new sign-in. */
export function sessionIdFromToken(token: string): string | null {
  return tokenClaim(token, "session_id");
}

export function sessionKeyOf(token: string): string {
  return sessionIdFromToken(token) ?? token;
}

function readParams(params: URLSearchParams): AuthRedirect {
  // An error outranks any token beside it. `error_description` is never read.
  const errorCode = params.get("error_code");
  if (params.has("error") || errorCode !== null) {
    return { kind: "error", failure: errorCode === "otp_expired" ? "linkExpired" : "linkDenied" };
  }

  const accessToken = params.get("access_token");
  const type = params.get("type");
  if (accessToken === null || accessToken.length === 0 || type === null) return NONE;
  if (type !== "recovery" && !isSessionLinkType(type)) return NONE;

  const refreshToken = params.get("refresh_token");
  const session: Session = {
    accessToken,
    refreshToken: refreshToken !== null && refreshToken.length > 0 ? refreshToken : null,
    expiresAt: null,
  };
  const expiresAt = positiveNumber(params.get("expires_at"));
  const expiresIn = positiveNumber(params.get("expires_in"));
  if (expiresIn !== null) {
    session.expiresAt = Date.now() + expiresIn * 1000;
  } else if (expiresAt !== null) {
    session.expiresAt = expiresAt * 1000;
  }

  const email = emailFromToken(accessToken);
  if (isSessionLinkType(type)) return { kind: "session", session, email, linkType: type };
  return { kind: "recovery", session, email };
}

/** Fragment before query; errors win, and R323 codes count only on `/login` and `/`. */
export function parseAuthRedirect(url: URL): AuthRedirect {
  if (amplifyCounts(url)) return readAmplify(url.searchParams);
  const fromFragment = readParams(fragmentParams(url));
  if (fromFragment.kind !== "none") return fromFragment;
  const fromQuery = readParams(url.searchParams);
  if (fromQuery.kind !== "none") return fromQuery;
  if (pressCounts(url)) return pressLink(url.searchParams);
  if (!codeCounts(url)) return NONE;
  const code = url.searchParams.get(CODE_PARAMETER) ?? "";
  return isAuthCode(code) ? { kind: "code", code } : NONE;
}

function carriesAuth(url: URL): boolean {
  return (
    hasAuthParameter(fragmentParams(url)) ||
    hasAuthParameter(url.searchParams) ||
    codeCounts(url) ||
    pressCounts(url) ||
    amplifyCounts(url)
  );
}

let consumed: AuthRedirect | null = null;

/** R193: scrub auth URL data before rendering; cached for StrictMode. */
export function consumeAuthRedirect(): AuthRedirect {
  if (consumed !== null) return consumed;

  const url = new URL(window.location.href);
  if (!carriesAuth(url)) return NONE;

  const result = parseAuthRedirect(url);
  try {
    window.history.replaceState(null, "", url.pathname);
  } catch {
    // A sandboxed frame may refuse; the tokens are still never rendered or stored from here.
  }
  consumed = result;
  return result;
}

export function clearConsumedAuthRedirect(): void {
  consumed = null;
}

/** R193: consume links at boot before lazy login leaves a token in the URL. */
export function adoptAuthRedirect(loginPathname: string): boolean {
  if (typeof window === "undefined") return false;
  const url = new URL(window.location.href);
  if (!carriesAuth(url)) return false;
  consumeAuthRedirect();
  if (url.pathname === loginPathname) return false; // already scrubbed; `/login` reads the cache
  try {
    window.history.replaceState(null, "", loginPathname);
  } catch {
    return false;
  }
  return true;
}

// Recovery is tab-local (`sessionStorage`, never `localStorage`), so an unrepeatable link survives reload.

export const RECOVERY_STORAGE_KEY = "jackioh.auth.recovery";

export type HeldRecovery = { session: Session; email: string | null };

let recovery: HeldRecovery | null = null;

function writeRecoveryMirror(value: HeldRecovery | null): void {
  // Blocked storage: the memory copy still serves this page; a reload asks for a new link.
  if (value === null) removeStored(RECOVERY_STORAGE_KEY, sessionStorageOrNull());
  else setStored(RECOVERY_STORAGE_KEY, JSON.stringify(value), sessionStorageOrNull());
}

/** Treat the storage mirror as untrusted: only a session with an access token survives. */
function readRecoveryMirror(): HeldRecovery | null {
  return readStoredJson(
    RECOVERY_STORAGE_KEY,
    (value) => {
      const session = value.session as { accessToken?: unknown; refreshToken?: unknown; expiresAt?: unknown } | undefined;
      if (typeof session?.accessToken !== "string" || session.accessToken.length === 0) return null;
      return {
        session: {
          accessToken: session.accessToken,
          refreshToken: typeof session.refreshToken === "string" ? session.refreshToken : null,
          expiresAt: typeof session.expiresAt === "number" ? session.expiresAt : null,
        },
        email: typeof value.email === "string" ? value.email : null,
      };
    },
    () => null,
    sessionStorageOrNull(),
  );
}

export function holdRecoverySession(session: Session, email: string | null): void {
  recovery = { session, email };
  writeRecoveryMirror(recovery);
}

/** An expired recovery session is usable only with a refresh token (R194). */
export function recoverySession(): HeldRecovery | null {
  const held = recovery ?? readRecoveryMirror();
  if (held === null) return null;
  const expiresAt = held.session.expiresAt;
  const renewable = typeof held.session.refreshToken === "string" && held.session.refreshToken.length > 0;
  if (!renewable && typeof expiresAt === "number" && Number.isFinite(expiresAt) && expiresAt <= Date.now()) {
    releaseRecoverySession();
    return null;
  }
  recovery = held;
  return held;
}

export function releaseRecoverySession(): void {
  cancelScheduledAbandon();
  recovery = null;
  writeRecoveryMirror(null);
}

/** On unsaved exit, revoke recovery. Renew expired access first (R194); best effort. */
export function abandonRecoverySession(): void {
  const held = recovery ?? readRecoveryMirror();
  releaseRecoverySession();
  if (held !== null) void revokeSignedOutSession(held.session);
}

let scheduledAbandon: ReturnType<typeof setTimeout> | null = null;

/** Defer abandonment so StrictMode's development remount can retain the session. */
export function abandonRecoverySessionSoon(): void {
  cancelScheduledAbandon();
  scheduledAbandon = setTimeout(() => {
    scheduledAbandon = null;
    abandonRecoverySession();
  }, 0);
}

export function keepRecoverySession(): void {
  cancelScheduledAbandon();
}

function cancelScheduledAbandon(): void {
  if (scheduledAbandon === null) return;
  clearTimeout(scheduledAbandon);
  scheduledAbandon = null;
}

// R3025000: how linking a provider ended, said once on `/account`. Tab-local, as recovery is.

export const LINK_RESULT_STORAGE_KEY = "jackioh.auth.linkResult";

export type LinkResult = "linked" | "failed";

export function holdLinkResult(result: LinkResult): void {
  setStored(LINK_RESULT_STORAGE_KEY, result, sessionStorageOrNull());
}

export function hasLinkResult(): boolean {
  return getStored(LINK_RESULT_STORAGE_KEY, sessionStorageOrNull()) !== null;
}

export function takeLinkResult(): LinkResult | null {
  const raw = getStored(LINK_RESULT_STORAGE_KEY, sessionStorageOrNull());
  removeStored(LINK_RESULT_STORAGE_KEY, sessionStorageOrNull());
  return raw === "linked" || raw === "failed" ? raw : null;
}
