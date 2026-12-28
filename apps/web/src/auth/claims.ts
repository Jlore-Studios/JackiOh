// A token's claims, decoded without verifying them (the server alone verifies a token). An Amplify token is opaque
// (R9324005), so its claims are what the sign-in said of the account, kept in the session and held here.
// It imports nothing, so `net/readCache.ts` can read `sub` without an import cycle (`net/auth.ts` imports `net/api.ts`).

/** What an Amplify sign-in said of its account: `email` null for a made-up address (R9324004), `username` a Roblox player's. */
export type SessionAccount = { sub: string; email: string | null; username?: string };

const held = new Map<string, Record<string, unknown>>();

/** Makes `token`'s claims readable for this page. */
export function holdAccount(token: string, { sub, email, username }: SessionAccount): void {
  held.set(token, { sub, email, user_metadata: { preferred_username: username } });
}

export function claimsOf(token: string): Record<string, unknown> | null {
  const account = held.get(token);
  if (account !== undefined) return account;
  const parts = token.split(".");
  const payload = parts[1];
  if (payload === undefined || payload.length === 0) return null;
  try {
    const base64 = payload.replace(/-/gu, "+").replace(/_/gu, "/");
    const padded = base64 + "=".repeat((4 - (base64.length % 4)) % 4);
    const binary = atob(padded);
    const bytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
    const claims: unknown = JSON.parse(new TextDecoder().decode(bytes));
    return typeof claims === "object" && claims !== null ? (claims as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

function text(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null;
}

export function tokenClaim(token: string, name: "email" | "sub" | "session_id"): string | null {
  return text(claimsOf(token)?.[name]);
}

/** A string in a metadata object, for wording or a first value only: `user_metadata` is the user's to edit, so nothing here decides (the server judges). */
export function tokenMetadata(token: string, bag: "app_metadata" | "user_metadata", name: string): string | null {
  const metadata = claimsOf(token)?.[bag];
  if (typeof metadata !== "object" || metadata === null) return null;
  return text((metadata as Record<string, unknown>)[name]);
}
