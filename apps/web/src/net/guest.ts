// This device's own account, for playing with no sign-up (§9.4, R10417000, R10420000). The key is shown once and
// proves nobody's identity, so it is kept in `localStorage`, where every tab plays as the same guest. A sign-in and a
// sign-out both drop it: the account is who plays here from then on, and the old guest never comes back.

import { DEVICE_KEY_PREFIX, TERMS_VERSION } from "@jackioh/server-config";
import { readStoredJson, removeStored, setStored } from "./storage.ts";

export const GUEST_STORAGE_KEY = "jackioh.guest";

export type Guest = {
  key: string;
  /** The Terms and Privacy Policy its player agreed to; a later version asks again. */
  termsVersion: string;
};

/** Whether `token` is a device's key and not a person's: the two travel under different names. */
export function isDeviceKey(token: string): boolean {
  return token.startsWith(DEVICE_KEY_PREFIX);
}

/** The guest a device refused to store (blocked storage), held for this page. */
let unkept: Guest | null = null;

export function readGuest(): Guest | null {
  if (typeof window === "undefined") return null;
  if (unkept !== null) return unkept;
  return readStoredJson<Guest | null>(
    GUEST_STORAGE_KEY,
    ({ key, termsVersion }) =>
      typeof key === "string" && isDeviceKey(key) && typeof termsVersion === "string" ? { key, termsVersion } : null,
    () => null,
  );
}

/** Whether `guest` agreed to the terms in force. */
export function agreedToCurrentTerms(guest: Guest): boolean {
  return guest.termsVersion === TERMS_VERSION;
}

export function keepGuest(key: string): void {
  const guest: Guest = { key, termsVersion: TERMS_VERSION };
  unkept = setStored(GUEST_STORAGE_KEY, JSON.stringify(guest)) ? null : guest;
}

export function forgetGuest(): void {
  unkept = null;
  removeStored(GUEST_STORAGE_KEY);
}
