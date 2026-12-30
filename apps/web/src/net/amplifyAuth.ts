// Sign-in on AWS Amplify (#9324): `net/auth.ts`'s calls, made to Amplify's Better Auth when the build names a
// backend. The page is on another site than the backend, so it uses "token mode": no cookies, the session in
// a header each way. A session's token is opaque, so what the backend says of its account is kept beside it
// (`Session.account`). Authenticator apps are our own server's (R9324002), never Amplify's.

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN, AUTH_PROVIDER_TIMEOUT_SECONDS } from "@jackioh/server-config";
import { holdAccount, type SessionAccount } from "../auth/claims.ts";
import { challengeFor, challengeForRequest, forgetVerifier, newestFlow, newVerifier, type PkceFlow } from "../auth/pkce.ts";
import { ApiRequestError, apiRequest } from "./api.ts";
import type { AuthConfig, CodeExchange, LinkedIdentity, OAuthProvider, SignInResult } from "./auth.ts";
import { AuthError, genericRefusal, type AuthEndpoint, type AuthFailure } from "./authFailure.ts";
import { fetchWithTimeout } from "./fetchWithTimeout.ts";
import { paths, stripTrailingSlashes } from "./navigate.ts";
import { readSession, type Session } from "./session.ts";
import { readStoredJson, removeStored, setStored } from "./storage.ts";

/** How long until a session in use is asked about again, which extends it: `infra/amplify/amplify.jsonc`'s `updateAge`. */
export const AMPLIFY_SESSION_RENEW_SECONDS = 86_400;

export const SESSION_HEADER = "X-AmplifyGen3-Session";
export const SET_SESSION_HEADER = "X-AmplifyGen3-Set-Session";
const CODE_CHALLENGE_HEADER = "X-AmplifyGen3-Code-Challenge";
const SESSION_COOKIE = "amplifygen3.session_token";
/** The query of the address a provider's sign-in comes back to, always the site's root. */
const MODE_PARAMETER = "amplifygen3_mode";
export const RESUME_PARAMETER = "amplifygen3_resume";
const RESUME_FIELD = "amplifygen3Resume";

/** On `/login`'s address, which emailed link the player followed. */
export const CONFIRMED_PARAMETER = "confirmed";
export const RESET_PARAMETER = "reset";

export const FLOW_STORAGE_KEY = "jackioh.auth.flow";

/** Every account needs a name, which nothing here shows. */
const ACCOUNT_NAME = "Player";
/** The one app an account has (R9324002). */
const FACTOR_ID = "authenticator";
const FACTOR_PATH = "/api/auth/second-factor";
/** A reset link's token travels as a recovery session's, so that no other call can send it. */
const RESET_PREFIX = "reset:";

const UNAUTHORIZED = 401;
const FORBIDDEN = 403;
const CONFLICT = 409;
const TOO_MANY = 429;

export function amplifyConfig(): AuthConfig | null {
  const url: unknown = import.meta.env.VITE_AMPLIFY_BACKEND_URL;
  const publishableKey: unknown = import.meta.env.VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY;
  if (typeof url !== "string" || url.length === 0) return null;
  if (typeof publishableKey !== "string" || publishableKey.length === 0) return null;
  return { url: stripTrailingSlashes(url), publishableKey };
}

// The session header

const TOKEN_PATTERN = /^[\w.%+/=-]{1,512}$/u;

function cookieName(config: AuthConfig): string {
  return config.url.startsWith("https://") ? `__Host-${SESSION_COOKIE}` : SESSION_COOKIE;
}

function sessionHeader(config: AuthConfig, token: string): string {
  return TOKEN_PATTERN.test(token) ? `${cookieName(config)}=${token}` : "";
}

type SetCookie = { name: string; value: string; ends: boolean };

/** The cookies the backend would have set: a JSON array of `Set-Cookie` lines. */
function setCookies(header: string | null): SetCookie[] {
  let lines: unknown;
  try {
    lines = JSON.parse(header ?? "[]");
  } catch {
    return [];
  }
  if (!Array.isArray(lines)) return [];
  return lines.flatMap((line: unknown): SetCookie[] => {
    if (typeof line !== "string") return [];
    const [pair = "", ...attributes] = line.split(";");
    const at = pair.indexOf("=");
    if (at <= 0) return [];
    const ends = attributes.some((attribute) => /^max-age=(?:0|-\d+)$/iu.test(attribute.trim()));
    return [{ name: pair.slice(0, at).trim(), value: pair.slice(at + 1).trim(), ends }];
  });
}

type Answer = { status: number; json: unknown; cookies: SetCookie[] };

async function ask(
  config: AuthConfig,
  request: { path: string; body?: Record<string, unknown>; jar?: string; headers?: Record<string, string>; keepalive?: boolean },
): Promise<Answer> {
  const headers: Record<string, string> = {
    apikey: config.publishableKey,
    [SESSION_HEADER]: request.jar ?? "",
    ...request.headers,
  };
  const init: RequestInit = { method: request.body === undefined ? "GET" : "POST", headers, credentials: "omit" };
  if (request.body !== undefined) {
    headers["Content-Type"] = "application/json";
    init.body = JSON.stringify(request.body);
  }
  if (request.keepalive === true) init.keepalive = true;
  try {
    const { response, body } = await fetchWithTimeout(
      `${config.url}/auth${request.path}`,
      init,
      AUTH_PROVIDER_TIMEOUT_SECONDS * 1000,
      (answer) => answer.text(),
    );
    const json: unknown = body.length === 0 ? null : JSON.parse(body);
    return { status: response.status, json, cookies: setCookies(response.headers.get(SET_SESSION_HEADER)) };
  } catch {
    throw new AuthError("network");
  }
}

function isSuccess(answer: Answer): boolean {
  return answer.status >= 200 && answer.status < 300;
}

function field(value: unknown, key: string): unknown {
  return typeof value === "object" && value !== null ? (value as Record<string, unknown>)[key] : undefined;
}

function text(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null;
}

// Refusals

const CODES: ReadonlyMap<string, AuthFailure> = new Map<string, AuthFailure>([
  ["PASSWORD_TOO_SHORT", "weakPasswordLength"],
  ["PASSWORD_TOO_LONG", "passwordTooLong"],
  ["PASSWORD_COMPROMISED", "weakPasswordPwned"],
  ["INVALID_EMAIL", "invalidEmail"],
  ["SESSION_NOT_FRESH", "sessionEnded"],
  ["FAILED_TO_UNLINK_LAST_ACCOUNT", "lastIdentity"],
  ["EMAIL_PASSWORD_SIGN_UP_DISABLED", "signupsClosed"],
]);

/** What each call may say of the reason; anything else is the call's one plain refusal (R160, R192). */
const TELLS: Readonly<Partial<Record<AuthEndpoint, readonly AuthFailure[]>>> = {
  signUp: ["weakPasswordLength", "passwordTooLong", "weakPasswordPwned", "invalidEmail", "signupsClosed"],
  updatePassword: ["weakPasswordLength", "passwordTooLong", "weakPasswordPwned"],
  resend: ["invalidEmail"],
  recover: ["invalidEmail"],
  otp: ["invalidEmail"],
  identities: ["sessionEnded", "lastIdentity"],
};

const NEEDS_SESSION: ReadonlySet<AuthEndpoint> = new Set<AuthEndpoint>(["changeEmail", "identities", "refresh"]);

export function amplifyRefusal(endpoint: AuthEndpoint, status: number, json: unknown): AuthError {
  if (status === TOO_MANY) return new AuthError("rateLimited");
  if (status >= 500) return new AuthError("service");
  const told = CODES.get(text(field(json, "code")) ?? "");
  if (told !== undefined && TELLS[endpoint]?.includes(told) === true) return new AuthError(told);
  if (NEEDS_SESSION.has(endpoint) && (status === UNAUTHORIZED || status === FORBIDDEN)) return new AuthError("sessionEnded");
  if (endpoint === "updatePassword") return new AuthError("linkExpired");
  if (endpoint === "changeEmail") return new AuthError("emailChangeRefused");
  return new AuthError(genericRefusal(endpoint));
}

const CODE_PATTERN = /^[\w .:-]{1,64}$/u;

/** Why a provider's sign-in failed, for the browser's console alone: the player reads our one sentence (R160). */
function noteRefusal(provider: string, { status, json }: Answer): void {
  const code = text(field(json, "code")) ?? "";
  console.warn("auth.provider_refused", { provider, status, code: CODE_PATTERN.test(code) ? code : "none" });
}

// Sessions

/** R9324004, R10222001: the made-up address of a Roblox player, or of a player of the Jlore Studios login, is no address. */
function realAddress(email: string | null): string | null {
  const login: unknown = import.meta.env.VITE_JLORE_ID_DOMAIN;
  const domains: unknown[] = [AUTH_PLACEHOLDER_EMAIL_DOMAIN, login];
  const made = domains.some(
    (domain) => typeof domain === "string" && domain !== "" && email?.toLowerCase().endsWith(`@${domain}`) === true,
  );
  return made ? null : email;
}

function accountOf(user: unknown): SessionAccount | null {
  const sub = text(field(user, "id"));
  if (sub === null) return null;
  const address = text(field(user, "email"));
  const email = realAddress(address);
  // R3147003: only Roblox's name is a username; Google's is a person's.
  const username = address !== null && email === null ? text(field(user, "name")) : null;
  return { sub, email, ...(username === null ? {} : { username }) };
}

function sessionOf(token: string, account: SessionAccount): Session {
  holdAccount(token, account);
  return {
    accessToken: token,
    // Renewing asks about the same session, which extends it (R194).
    refreshToken: token,
    expiresAt: Date.now() + AMPLIFY_SESSION_RENEW_SECONDS * 1000,
    account,
  };
}

function tokenIn(config: AuthConfig, answer: Answer): string | null {
  const cookie = answer.cookies.findLast(({ name, ends }) => name === cookieName(config) && !ends);
  return cookie !== undefined && TOKEN_PATTERN.test(cookie.value) ? cookie.value : null;
}

/** The live session `token` is, or null when the backend has none. */
async function readAccount(config: AuthConfig, token: string): Promise<{ session: Session; emailVerified: boolean } | null> {
  const answer = await ask(config, { path: "/get-session?disableCookieCache=true", jar: sessionHeader(config, token) });
  // It answers "no session" as a 200 with null: a 401 is about our key.
  if (answer.status === UNAUTHORIZED) throw new AuthError("service");
  if (!isSuccess(answer)) throw amplifyRefusal("refresh", answer.status, answer.json);
  const user = field(answer.json, "user");
  const account = accountOf(user);
  if (account === null) return null;
  return {
    session: sessionOf(tokenIn(config, answer) ?? token, account),
    emailVerified: account.email !== null && field(user, "emailVerified") === true,
  };
}

/** A sign-in's answer as a session, with the code it still owes. */
async function signedIn(config: AuthConfig, answer: Answer): Promise<SignInResult | null> {
  const token = tokenIn(config, answer);
  const user = field(answer.json, "user");
  const account = accountOf(user);
  if (token === null || account === null) return null;
  const session = sessionOf(token, account);
  const emailVerified = account.email !== null && field(user, "emailVerified") === true;
  return { session, emailVerified, secondFactor: await factorOfNew(config, token) };
}

/** `factorOwed` for a session nobody holds yet: ended when our server can't say, rather than left live. */
async function factorOfNew(config: AuthConfig, token: string): Promise<string | null> {
  try {
    return await factorOwed(token);
  } catch (cause) {
    void amplifySignOut(config, token).catch(() => undefined);
    throw cause;
  }
}

export async function amplifySignIn(config: AuthConfig, email: string, password: string): Promise<SignInResult> {
  // An unconfirmed address is refused, and mailed a new link, which comes back here.
  const answer = await ask(config, { path: "/sign-in/email", body: { email, password, callbackURL: confirmedUrl("signup") } });
  if (!isSuccess(answer)) throw amplifyRefusal("signIn", answer.status, answer.json);
  const result = await signedIn(config, answer);
  if (result === null) throw new AuthError("credentials");
  return result;
}

/** A token our own server signed in with (R1443), as a session. */
export async function amplifySessionFor(config: AuthConfig, token: string): Promise<SignInResult> {
  const read = await readAccount(config, token);
  if (read === null) throw new AuthError("service");
  return { ...read, secondFactor: await factorOfNew(config, token) };
}

export async function amplifyRefresh(config: AuthConfig, token: string): Promise<Session> {
  const read = await readAccount(config, token);
  if (read === null) throw new AuthError("sessionEnded");
  return read.session;
}

/** Answers the status, which `net/auth.ts` reads as it does Supabase's. */
export async function amplifySignOut(config: AuthConfig, token: string): Promise<number> {
  // A reset link's token is no session.
  if (!TOKEN_PATTERN.test(token)) return 0;
  const answer = await ask(config, { path: "/sign-out", body: {}, jar: sessionHeader(config, token), keepalive: true });
  return answer.status;
}

// Email

export type ConfirmedLink = "signup" | "email_change";

function confirmedUrl(link: ConfirmedLink): string {
  return `${window.location.origin}${paths.login}?${CONFIRMED_PARAMETER}=${link}`;
}

/** Resolves whatever the backend says of the account (R192); only a malformed address is told. */
async function mail(config: AuthConfig, endpoint: "resend" | "recover" | "otp", path: string, body: Record<string, unknown>): Promise<void> {
  const answer = await ask(config, { path, body });
  if (isSuccess(answer)) return;
  const refusal = amplifyRefusal(endpoint, answer.status, answer.json);
  if (refusal.failure === "invalidEmail") throw refusal;
}

export function amplifyResend(config: AuthConfig, email: string): Promise<void> {
  return mail(config, "resend", "/send-verification-email", { email, callbackURL: confirmedUrl("signup") });
}

/** R9324004: the backend mails nothing at sign-up, so this asks for the confirmation itself. */
export async function amplifySignUp(config: AuthConfig, email: string, password: string): Promise<void> {
  const answer = await ask(config, {
    path: "/sign-up/email",
    body: { email, password, name: ACCOUNT_NAME, callbackURL: confirmedUrl("signup") },
  });
  if (!isSuccess(answer)) throw amplifyRefusal("signUp", answer.status, answer.json);
  // The account is made: a mail that failed is asked for again with "Resend", not by signing up twice.
  await amplifyResend(config, email).catch(() => undefined);
}

export function amplifyRequestReset(config: AuthConfig, email: string): Promise<void> {
  const redirectTo = `${window.location.origin}${paths.login}?${RESET_PARAMETER}=1`;
  return mail(config, "recover", "/request-password-reset", { email, redirectTo });
}

/** True for `resetSession`'s: saving the password with it signs nobody in. */
export function isResetSession(session: Session): boolean {
  return session.accessToken.startsWith(RESET_PREFIX);
}

/** The link's token as `/reset-password` holds a recovery session, so that page is one. */
export function resetSession(token: string): Session {
  return { accessToken: `${RESET_PREFIX}${token}`, refreshToken: null, expiresAt: null };
}

/** Saves the password and signs nobody in: a reset link never does here (R193). */
export async function amplifyResetPassword(config: AuthConfig, accessToken: string, newPassword: string): Promise<void> {
  if (!accessToken.startsWith(RESET_PREFIX)) throw new AuthError("linkExpired");
  const answer = await ask(config, {
    path: "/reset-password",
    body: { token: accessToken.slice(RESET_PREFIX.length), newPassword },
  });
  if (!isSuccess(answer)) throw amplifyRefusal("updatePassword", answer.status, answer.json);
}

export async function amplifyChangeEmail(config: AuthConfig, token: string, newEmail: string): Promise<void> {
  const answer = await ask(config, {
    path: "/change-email",
    body: { newEmail, callbackURL: confirmedUrl("email_change") },
    jar: sessionHeader(config, token),
  });
  if (!isSuccess(answer)) throw amplifyRefusal("changeEmail", answer.status, answer.json);
}

export function amplifySendCode(config: AuthConfig, email: string): Promise<void> {
  return mail(config, "otp", "/email-otp/send-verification-otp", { email, type: "sign-in" });
}

export async function amplifyVerifyCode(config: AuthConfig, email: string, otp: string): Promise<SignInResult> {
  const answer = await ask(config, { path: "/sign-in/email-otp", body: { email, otp } });
  if (!isSuccess(answer)) throw amplifyRefusal("verifyOtp", answer.status, answer.json);
  const result = await signedIn(config, answer);
  if (result === null) throw new AuthError("codeInvalid");
  return result;
}

// Google and Roblox

/** The backend's names for the providers, where they differ from the build's (R666, R3147000). */
const PROVIDER_IDS: ReadonlyMap<OAuthProvider, string> = new Map<OAuthProvider, string>([["custom:roblox", "roblox"]]);

/** `jlore` is the studio's own login (`net/jlore.ts`), which has no button among the providers'. */
type SignInPlace = OAuthProvider | "jlore";

function providerId(provider: SignInPlace): string {
  return provider === "jlore" ? provider : (PROVIDER_IDS.get(provider) ?? provider);
}

/** Where the backend may send a provider's sign-in back: it takes only a marked address on this site. */
function returnUrl(): string {
  return `${window.location.origin}/?${MODE_PARAMETER}=token`;
}

/**
 * `nonce` is the raw one; Google's token holds its SHA-256, which is what the backend compares. Nothing leaves
 * the page, but the backend refuses the token unread without a return address and a challenge, so it gets both.
 */
export async function amplifyGoogle(config: AuthConfig, token: string, nonce: string): Promise<SignInResult> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(nonce));
  const hashed = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  const answer = await ask(config, {
    path: "/sign-in/social",
    body: { provider: "google", callbackURL: returnUrl(), idToken: { token, nonce: hashed } },
    headers: { [CODE_CHALLENGE_HEADER]: await challengeFor(newVerifier()) },
  });
  if (!isSuccess(answer)) {
    noteRefusal("google", answer);
    if (answer.status >= 500 || answer.status === TOO_MANY) throw amplifyRefusal("signIn", answer.status, answer.json);
    throw new AuthError("oauthFailed");
  }
  const result = await signedIn(config, answer);
  if (result === null) {
    noteRefusal("google", answer);
    throw new AuthError("oauthFailed");
  }
  return result;
}

type KeptFlow = { state: string };

/**
 * The provider's address for a sign-in or a link. It comes back to the site's root with a handle that only a
 * browser holding this flow's state cookies can use, so no one can be signed in by a link sent to them.
 */
export async function amplifyProviderUrl(config: AuthConfig, provider: SignInPlace, flow: "oauth" | "link", token: string | null): Promise<string> {
  let challenge: string;
  try {
    // Kept as the newest flow, which says what a return is about.
    challenge = (await challengeForRequest(flow)).code_challenge;
  } catch {
    throw new AuthError("oauthUnavailable");
  }
  const answer = await ask(config, {
    path: flow === "link" ? "/link-social" : "/sign-in/social",
    body: {
      provider: providerId(provider),
      callbackURL: returnUrl(),
      [RESUME_FIELD]: true,
    },
    headers: { [CODE_CHALLENGE_HEADER]: challenge },
    ...(token === null ? {} : { jar: sessionHeader(config, token) }),
  });
  const url = text(field(answer.json, "url"));
  const state = answer.cookies
    .filter(({ name, ends }) => name.endsWith(".state") && !ends)
    .map(({ name, value }) => `${name}=${value}`)
    .join("; ");
  if (!isSuccess(answer) || url === null || !url.startsWith("https://") || state === "") {
    forgetVerifier(flow);
    if (!isSuccess(answer)) throw amplifyRefusal(flow === "link" ? "identities" : "otp", answer.status, answer.json);
    throw new AuthError("service");
  }
  setStored(FLOW_STORAGE_KEY, JSON.stringify({ state } satisfies KeptFlow));
  return url;
}

function takeFlow(): { flow: PkceFlow; state: string } | null {
  const flow = newestFlow();
  const state = readStoredJson<string | null>(
    FLOW_STORAGE_KEY,
    (value) => (typeof value.state === "string" ? value.state : null),
    () => null,
  );
  removeStored(FLOW_STORAGE_KEY);
  if (flow !== "oauth" && flow !== "link") return null;
  forgetVerifier(flow);
  return state === null ? null : { flow, state };
}

export async function amplifyResume(config: AuthConfig, handle: string): Promise<CodeExchange> {
  const kept = takeFlow();
  // Another browser's sign-in, or one already finished.
  if (kept === null) return { kind: "refused", flow: "oauth" };
  const { flow, state } = kept;
  // Linking is the signed-in account's, so its session goes along.
  const held = flow === "link" ? (readSession()?.accessToken ?? "") : "";
  const jar = [sessionHeader(config, held), state].filter((part) => part !== "").join("; ");
  const answer = await ask(config, { path: "/token-mode/resume", body: { handle }, jar });
  if (answer.status === TOO_MANY || answer.status >= 500) throw amplifyRefusal("otp", answer.status, answer.json);
  const back = text(field(answer.json, "redirectTo"));
  if (!isSuccess(answer) || back === null || failedReturn(back)) return { kind: "refused", flow };
  const token = tokenIn(config, answer) ?? (held === "" ? null : held);
  const read = token === null ? null : await readAccount(config, token);
  if (read === null) return { kind: "refused", flow };
  return { kind: "session", session: read.session, flow, secondFactor: await factorOwed(read.session.accessToken) };
}

function failedReturn(address: string): boolean {
  try {
    return new URL(address, window.location.origin).searchParams.has("error");
  } catch {
    return true;
  }
}

export async function amplifyIdentities(config: AuthConfig, token: string): Promise<LinkedIdentity[]> {
  const answer = await ask(config, { path: "/list-accounts", jar: sessionHeader(config, token) });
  if (!isSuccess(answer)) throw amplifyRefusal("identities", answer.status, answer.json);
  if (!Array.isArray(answer.json)) return [];
  return answer.json.flatMap((entry: unknown): LinkedIdentity[] => {
    const id = text(field(entry, "id"));
    const named = text(field(entry, "providerId"));
    if (id === null || named === null) return [];
    const ours = [...PROVIDER_IDS].find(([, theirs]) => theirs === named)?.[0];
    return [{ id, provider: ours ?? named }];
  });
}

export async function amplifyUnlink(config: AuthConfig, token: string, accountId: string): Promise<void> {
  const answer = await ask(config, { path: "/unlink-account", body: { accountId }, jar: sessionHeader(config, token) });
  if (!isSuccess(answer)) throw amplifyRefusal("identities", answer.status, answer.json);
}

// Authenticator apps, which our own server keeps (R9324002)

function factorRefusal(cause: unknown): AuthError {
  if (!(cause instanceof ApiRequestError)) return new AuthError("network");
  if (cause.status === UNAUTHORIZED) return new AuthError("sessionEnded");
  if (cause.status === TOO_MANY) return new AuthError("rateLimited");
  if (cause.status === 400) return new AuthError("mfaCodeInvalid");
  if (cause.status === CONFLICT || cause.status >= 500) return new AuthError("service");
  return new AuthError("mfaUnavailable");
}

async function factor<T>(token: string, path: string, options: { method?: "POST" | "DELETE"; body?: unknown } = {}): Promise<T> {
  try {
    return await apiRequest<T>(path, { token, ...options });
  } catch (cause) {
    throw factorRefusal(cause);
  }
}

type FactorState = { on: boolean; proved: boolean };

/** The app whose code this session still owes, or null. */
export async function factorOwed(token: string): Promise<string | null> {
  const state = await factor<FactorState>(token, FACTOR_PATH);
  return state.on && !state.proved ? FACTOR_ID : null;
}

export async function amplifyFactors(token: string): Promise<{ id: string; verified: boolean }[]> {
  const state = await factor<FactorState>(token, FACTOR_PATH);
  return state.on ? [{ id: FACTOR_ID, verified: true }] : [];
}

export async function amplifyProve(session: Session, code: string): Promise<Session> {
  await factor<unknown>(session.accessToken, `${FACTOR_PATH}/prove`, { method: "POST", body: { code } });
  return session;
}

export async function amplifyEnrol(token: string): Promise<{ factorId: string; qr: string; secret: string }> {
  const made = await factor<{ secret: string; qr: string }>(token, FACTOR_PATH, { method: "POST" });
  return { factorId: FACTOR_ID, qr: made.qr, secret: made.secret };
}

export async function amplifyRemoveFactor(token: string): Promise<void> {
  await factor<unknown>(token, FACTOR_PATH, { method: "DELETE" });
}
