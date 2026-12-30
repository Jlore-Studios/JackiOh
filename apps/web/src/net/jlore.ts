// The Jlore Studios login (R10222000, R10222005): one account for all the studio's sites, on pages of its own.
// Amplify sends the player there and back as it does for Google, so no call of ours goes to it from here.

import { amplifyConfig, amplifyProviderUrl } from "./amplifyAuth.ts";
import { AuthError } from "./authFailure.ts";
import { getStored, sessionStorageOrNull, setStored } from "./storage.ts";

/** What the login calls this site. */
const SITE = "jackioh";
const OPENED_KEY = "jackioh.auth.loginOpened";
/** R10222005: `/login` opens the login by itself, but not twice within this long. */
const OPEN_AGAIN_AFTER_MS = 15_000;

/** The login's origin, or null while this site has its own sign-in. */
export function jloreLogin(raw: unknown = import.meta.env.VITE_JLORE_LOGIN_URL): string | null {
  if (typeof raw !== "string" || amplifyConfig() === null) return null;
  const url = raw.trim();
  try {
    return url.startsWith("https://") && new URL(url).origin === url ? url : null;
  } catch {
    return null;
  }
}

/** The login's own page, which leads back here, or null while this site does not use it. */
export function jlorePage(page: "account" | "sign-out"): string | null {
  const login = jloreLogin();
  return login === null ? null : `${login}/${page}?site=${SITE}`;
}

/** Leaves for the login. It replaces this page, since Back would only lead there again. */
export async function openJloreLogin(): Promise<void> {
  const config = amplifyConfig();
  if (config === null) throw new AuthError("unconfigured");
  setStored(OPENED_KEY, String(Date.now()), sessionStorageOrNull());
  const url = await amplifyProviderUrl(config, "jlore", "oauth", null);
  window.location.replace(url);
}

/** True for a player sent there a moment ago, who came straight back, and where the tab can't remember that. */
export function justOpened(now: number): boolean {
  const store = sessionStorageOrNull();
  const at = getStored(OPENED_KEY, store);
  if (at === null) return !setStored(OPENED_KEY, "0", store);
  return now - Number(at) < OPEN_AGAIN_AFTER_MS;
}
