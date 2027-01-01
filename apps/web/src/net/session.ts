// Rule 7: tokens are not game state; browser storage stays here. Per-tab `sessionStorage` (R632) wins over
// the M8 fixture in `localStorage` (A6), which no production build reads: each read of it sits behind
// `import.meta.env.MODE !== "production"`, which Vite folds away there
// (scripts/check-production-bundle.mjs refuses a bundle that still names it). Pending addresses are
// non-secret; recovery stays per tab (R193).

import { AUTH_PENDING_ADDRESS_TTL_SECONDS } from "@jackioh/server-config";
import { holdAccount, type SessionAccount } from "../auth/claims.ts";
import { forgetGuest } from "./guest.ts";
import { clearReadCache } from "./readCache.ts";
import { localStorageOrNull, readStoredJson, removeStored, sessionStorageOrNull, setStored } from "./storage.ts";

export const SESSION_STORAGE_KEY = "jackioh.session";

/** e2e/support/config.ts `SESSION_STORAGE_KEY`; read by no production build (R632). */
export const E2E_SESSION_STORAGE_KEY = "jackioh.e2e.session";

/**
 * Whether a change to `key` in storage can change the session this build reads: the tab's key, and outside a
 * production build the end-to-end fixtures' (R632).
 */
export function isSessionStorageKey(key: string): boolean {
  return key === SESSION_STORAGE_KEY || (import.meta.env.MODE !== "production" && key === E2E_SESSION_STORAGE_KEY);
}

export type Session = {
  accessToken: string;
  refreshToken?: string | null;
  expiresAt?: number | null;
  /** Only an Amplify session's, whose token says nothing itself (R9324005). */
  account?: SessionAccount;
};

function accountIn(value: unknown): SessionAccount | null {
  if (typeof value !== "object" || value === null) return null;
  const { sub, email, username } = value as Record<string, unknown>;
  if (typeof sub !== "string" || sub.length === 0) return null;
  return { sub, email: typeof email === "string" ? email : null, ...(typeof username === "string" ? { username } : {}) };
}

/** Untrusted storage must not crash boot or become a session without a non-empty token. */
function parse(key: string, store: Storage | null): Session | null {
  return readStoredJson<Session | null>(
    key,
    (parsed) => {
      const token = parsed.accessToken;
      if (typeof token !== "string" || token.length === 0) throw new Error("no session without a token");
      const session: Session = { accessToken: token };
      const refresh = parsed.refreshToken;
      if (typeof refresh === "string" || refresh === null) session.refreshToken = refresh;
      const expires = parsed.expiresAt;
      if (typeof expires === "number" || expires === null) session.expiresAt = expires;
      const account = accountIn(parsed.account);
      if (account !== null) {
        session.account = account;
        holdAccount(token, account);
      }
      return session;
    },
    () => null,
    store,
  );
}

// R6985000: a session this tab's storage refused, held for the page so the sign-in still works; a reload
// drops it, as R632 requires.
let unkept: Session | null = null;

export function readSession(): Session | null {
  if (typeof window === "undefined") return null;
  if (unkept !== null) return unkept;
  const tab = sessionStorageOrNull();
  const shared = localStorageOrNull();

  const current = parse(SESSION_STORAGE_KEY, tab);
  if (current !== null) return current;

  // Migrate a shared session to this tab.
  const older = parse(SESSION_STORAGE_KEY, shared);
  if (older !== null) {
    try {
      tab?.setItem(SESSION_STORAGE_KEY, JSON.stringify(older));
      removeStored(SESSION_STORAGE_KEY, shared);
    } catch {
      // Keep this read's session if storage is unavailable.
    }
    return older;
  }

  // R632: the end-to-end fixtures' session, outside a production build only.
  if (import.meta.env.MODE !== "production") return parse(E2E_SESSION_STORAGE_KEY, shared);
  return null;
}

/**
 * Keeps `session` in this tab's storage (R632). False when the device refused it (R6985000): the page still
 * holds the session, a reload will not, and a sign-in says so. A later kept write or a sign-out ends the hold.
 */
export function writeSession(session: Session): boolean {
  if (typeof window === "undefined") return true;
  // R10420000: the account plays here now, not the device's guest.
  forgetGuest();
  if (!setStored(SESSION_STORAGE_KEY, JSON.stringify(session), sessionStorageOrNull())) {
    unkept = session;
    // An older session left in storage must not come back on reload; best effort.
    removeStored(SESSION_STORAGE_KEY, sessionStorageOrNull());
    return false;
  }
  unkept = null;
  // R632: shared tokens must not remain there.
  removeStored(SESSION_STORAGE_KEY, localStorageOrNull());
  return true;
}

export function clearSession(): void {
  // R2125000: every sign-out ends here, and the menus' kept answers go with it.
  clearReadCache();
  unkept = null;
  if (typeof window === "undefined") return;
  forgetGuest();
  removeStored(SESSION_STORAGE_KEY, sessionStorageOrNull());
  removeStored(SESSION_STORAGE_KEY, localStorageOrNull());
  if (import.meta.env.MODE !== "production") removeStored(E2E_SESSION_STORAGE_KEY, localStorageOrNull());
}

// Pending addresses (R193): hints that never authenticate; the reset one blocks recovery-link account swaps.
// They expire (R192) and clear on sign-in or sign-out.

export const PENDING_EMAIL_STORAGE_KEY = "jackioh.auth.pendingEmail";

export const PENDING_RESET_STORAGE_KEY = "jackioh.auth.pendingReset";

type RememberedAddress = { address: string; at: number };

function rememberAddress(key: string, email: string): void {
  if (typeof window === "undefined") return;
  const trimmed = email.trim();
  if (trimmed.length === 0) return;
  const value: RememberedAddress = { address: trimmed, at: Date.now() };
  // Blocked storage leaves the sign-in path intact.
  setStored(key, JSON.stringify(value));
}

export type PendingAddress = { readonly address: string; readonly at: number };

function rememberedEntry(key: string): PendingAddress | null {
  if (typeof window === "undefined") return null;
  return readStoredJson<PendingAddress | null>(
    key,
    (parsed) => {
      const { address, at } = parsed;
      if (typeof address !== "string" || typeof at !== "number" || !Number.isFinite(at)) {
        throw new Error("no pending address without a shaped entry");
      }
      const age = Date.now() - at;
      if (age < 0 || age > AUTH_PENDING_ADDRESS_TTL_SECONDS * 1000) {
        forgetAddress(key);
        throw new Error("pending address expired");
      }
      const trimmed = address.trim();
      if (trimmed.length === 0) throw new Error("pending address is blank");
      return { address: trimmed, at };
    },
    () => null,
  );
}

function rememberedAddress(key: string): string | null {
  return rememberedEntry(key)?.address ?? null;
}

function forgetAddress(key: string): void {
  removeStored(key);
}

export function rememberPendingEmail(email: string): void {
  rememberAddress(PENDING_EMAIL_STORAGE_KEY, email);
}

export function pendingEmail(): string | null {
  return rememberedAddress(PENDING_EMAIL_STORAGE_KEY);
}

/** Keeps the provider's per-address interval across reloads (R192). */
export function pendingEmailEntry(): PendingAddress | null {
  return rememberedEntry(PENDING_EMAIL_STORAGE_KEY);
}

export function forgetPendingEmail(): void {
  forgetAddress(PENDING_EMAIL_STORAGE_KEY);
}

export function rememberPendingReset(email: string): void {
  rememberAddress(PENDING_RESET_STORAGE_KEY, email);
}

export function pendingReset(): string | null {
  return rememberedAddress(PENDING_RESET_STORAGE_KEY);
}

export function pendingResetEntry(): PendingAddress | null {
  return rememberedEntry(PENDING_RESET_STORAGE_KEY);
}

export function forgetPendingReset(): void {
  forgetAddress(PENDING_RESET_STORAGE_KEY);
}

/** R193: an address left armed could accept someone else's link. */
export function forgetPendingAddresses(): void {
  forgetPendingEmail();
  forgetPendingReset();
}

// R3147002: a removed new account's provider, to link to the old account. Kept across the sign-in; it only
// words `/login` and opens `/account`'s linking; sign-out forgets it.

export const LINK_AFTER_SIGN_IN_STORAGE_KEY = "jackioh.auth.linkAfterSignIn";

export function rememberLinkAfterSignIn(provider: string): void {
  rememberAddress(LINK_AFTER_SIGN_IN_STORAGE_KEY, provider);
}

export function linkAfterSignIn(): string | null {
  return rememberedAddress(LINK_AFTER_SIGN_IN_STORAGE_KEY);
}

export function forgetLinkAfterSignIn(): void {
  forgetAddress(LINK_AFTER_SIGN_IN_STORAGE_KEY);
}
