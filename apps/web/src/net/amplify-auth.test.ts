/** Sign-in on Amplify (R9324005, R9324006): `net/auth.ts`'s own calls, against a stand-in for its backend and for our server. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN } from "@jackioh/server-config";
import { PKCE_STORAGE_KEY } from "../auth/pkce.ts";
import { parseAuthRedirect, emailFromToken, subjectFromToken } from "../auth/redirect.ts";
import { providerUsername } from "../auth/UsernamePrompt.tsx";
import { FLOW_STORAGE_KEY, SESSION_HEADER, SET_SESSION_HEADER, isResetSession, resetSession } from "./amplifyAuth.ts";
import {
  AUTH_NOTICES,
  authConfig,
  emailCodeNotice,
  enrollTotp,
  exchangeAuthCode,
  linkableProviders,
  listIdentities,
  oauthAuthorizeUrl,
  identityLinkUrl,
  refreshSession,
  requestEmailChange,
  requestEmailSignIn,
  requestPasswordReset,
  resendConfirmation,
  revokeSession,
  signIn,
  signInWithGoogleIdToken,
  signInWithUsername,
  signUp,
  unlinkIdentity,
  updatePassword,
  verifyEmailCode,
  verifySecondFactor,
} from "./auth.ts";
import { AUTH_MESSAGES } from "./authFailure.ts";
import { clearSession, pendingEmail, pendingReset, readSession, writeSession } from "./session.ts";

const BACKEND = "https://app.backend.amplify.test";
const KEY = "amplify-publishable";
const COOKIE = "__Host-amplifygen3.session_token";
const TOKEN = "abc123.c2ln%3D";
const USER = { id: "user-1", email: "a@example.test", name: "Player", emailVerified: true };
const setsToken = (token = TOKEN): string => `${COOKIE}=${token}; Path=/; Max-Age=2592000; HttpOnly; Secure`;

type Sent = { url: string; path: string; method: string; headers: Headers; body: Record<string, unknown> | null; credentials: unknown };
type Reply = { status?: number; body?: unknown; cookies?: string[] };

const sent: Sent[] = [];
let replies: Record<string, Reply | Error> = {};

function lastTo(path: string): Sent {
  const found = sent.findLast((request) => request.path === path);
  if (found === undefined) throw new Error(`nothing was sent to ${path}: ${sent.map((request) => request.path).join(", ")}`);
  return found;
}

beforeEach(() => {
  sent.length = 0;
  replies = { "/api/auth/second-factor": { body: { on: false, proved: false } } };
  vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
  vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
  vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", `${BACKEND}/`);
  vi.stubEnv("VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY", KEY);
  vi.stubEnv("VITE_AUTH_OAUTH_PROVIDERS", "google,custom:roblox");
  vi.stubGlobal("fetch", async (input: string | URL, init: RequestInit = {}) => {
    const url = new URL(typeof input === "string" ? input : input.href, window.location.origin);
    const path = url.origin === BACKEND ? url.pathname.replace(/^\/auth/u, "") : url.pathname;
    sent.push({
      url: url.href,
      path,
      method: init.method ?? "GET",
      headers: new Headers(init.headers),
      body: typeof init.body === "string" ? (JSON.parse(init.body) as Record<string, unknown>) : null,
      credentials: init.credentials,
    });
    const reply = replies[path] ?? { status: 404, body: { code: "NOT_FOUND" } };
    if (reply instanceof Error) throw reply;
    const headers = new Headers({ "Content-Type": "application/json" });
    if (reply.cookies !== undefined) headers.set(SET_SESSION_HEADER, JSON.stringify(reply.cookies));
    const status = reply.status ?? 200;
    return Promise.resolve(new Response(status === 204 ? null : JSON.stringify(reply.body ?? {}), { status, headers }));
  });
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  clearSession();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("which sign-in service the build uses", () => {
  it("R9324005 is Amplify's only when both its settings are there, and Supabase's otherwise", () => {
    expect(authConfig()).toEqual({ url: BACKEND, publishableKey: KEY });
    vi.stubEnv("VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY", "");
    expect(authConfig()?.url).toBe("https://project.supabase.co");
    vi.stubEnv("VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY", KEY);
    vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", "");
    expect(authConfig()?.url).toBe("https://project.supabase.co");
  });
});

describe("a session on Amplify", () => {
  it("R9324005 a sign-in sends no browser cookie, and keeps the opaque token with what the backend said of the account", async () => {
    replies["/sign-in/email"] = { body: { user: USER }, cookies: ["other=1; Path=/", setsToken()] };
    const result = await signIn("a@example.test", "correct horse battery");
    const request = lastTo("/sign-in/email");
    expect(request.credentials).toBe("omit");
    expect(request.headers.get("apikey")).toBe(KEY);
    expect(request.headers.get(SESSION_HEADER)).toBe("");
    expect(result).toMatchObject({ emailVerified: true, secondFactor: null, session: { accessToken: TOKEN, refreshToken: TOKEN } });

    writeSession(result.session);
    expect(readSession()).toEqual(result.session);
    expect(emailFromToken(TOKEN)).toBe("a@example.test");
    expect(subjectFromToken(TOKEN)).toBe("user-1");
    expect(sent.every((sentTo) => !sentTo.url.includes("supabase"))).toBe(true);
  });

  it("R9324005 every refusal of a sign-in is the one plain sentence, an unconfirmed address's too (R160)", async () => {
    for (const code of ["INVALID_EMAIL_OR_PASSWORD", "EMAIL_NOT_VERIFIED", "USER_NOT_FOUND"]) {
      replies["/sign-in/email"] = { status: 401, body: { code } };
      await expect(signIn("a@example.test", "wrong")).rejects.toMatchObject({ failure: "credentials" });
    }
    replies["/sign-in/email"] = { status: 429 };
    await expect(signIn("a@example.test", "wrong")).rejects.toMatchObject({ failure: "rateLimited" });
    replies["/sign-in/email"] = new TypeError("offline");
    await expect(signIn("a@example.test", "wrong")).rejects.toMatchObject({ failure: "network" });
  });

  it("R9324005 a renewal asks about the same session, and a session the backend no longer has is ended", async () => {
    replies["/get-session"] = { body: { user: USER, session: {} } };
    await expect(refreshSession(TOKEN)).resolves.toMatchObject({ accessToken: TOKEN, account: { sub: "user-1" } });
    expect(lastTo("/get-session").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}`);
    replies["/get-session"] = { body: null };
    await expect(refreshSession(TOKEN)).rejects.toMatchObject({ failure: "sessionEnded" });
    // A 401 is about this build's key, never the player's session.
    replies["/get-session"] = { status: 401 };
    await expect(refreshSession(TOKEN)).rejects.toMatchObject({ failure: "service" });
  });

  it("R9324005 signing out ends the session there, and never sends a reset link's token", async () => {
    replies["/sign-out"] = { body: { success: true } };
    await revokeSession(TOKEN);
    expect(lastTo("/sign-out").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}`);
    sent.length = 0;
    await revokeSession(resetSession("t0ken").accessToken);
    expect(sent).toEqual([]);
  });

  it("R9324005 a token that is no cookie value is never put in the header", async () => {
    replies["/get-session"] = { body: null };
    await expect(refreshSession("a; b=c")).rejects.toMatchObject({ failure: "sessionEnded" });
    expect(lastTo("/get-session").headers.get(SESSION_HEADER)).toBe("");
  });

  it("R9324004 a Roblox player's made-up address is shown nowhere, and their username is offered as a first name", async () => {
    replies["/get-session"] = {
      body: { user: { id: "user-2", email: `7-x@${AUTH_PLACEHOLDER_EMAIL_DOMAIN}`, name: "builder", emailVerified: false } },
    };
    const session = await refreshSession("roblox.sig");
    expect(session.account).toEqual({ sub: "user-2", email: null, username: "builder" });
    expect(emailFromToken("roblox.sig")).toBeNull();
    expect(providerUsername("roblox.sig")).toBe("builder");
  });

  it("R9324005 a username's sign-in, which our server makes, becomes a session as any other", async () => {
    replies["/api/auth/username-signin"] = { body: { session: { accessToken: TOKEN }, emailVerified: true, secondFactor: null } };
    replies["/get-session"] = { body: { user: USER } };
    await expect(signInWithUsername("name", "pw")).resolves.toMatchObject({
      emailVerified: true,
      session: { accessToken: TOKEN, account: { email: "a@example.test" } },
    });
  });
});

describe("the emails", () => {
  it("R9324005 a sign-up asks for its confirmation itself, and one that fails to send still made the account", async () => {
    replies["/sign-up/email"] = { body: { user: USER } };
    replies["/send-verification-email"] = new TypeError("offline");
    await expect(signUp("a@example.test", "correct horse battery")).resolves.toEqual({ needsEmailConfirmation: true });
    expect(lastTo("/send-verification-email").body).toEqual({
      email: "a@example.test",
      callbackURL: `${window.location.origin}/login?confirmed=signup`,
    });
    expect(pendingEmail()).toBe("a@example.test");
  });

  it("R9324005 a sign-up says what is wrong with the password, and nothing of an address already taken (R160)", async () => {
    replies["/sign-up/email"] = { status: 400, body: { code: "PASSWORD_TOO_SHORT" } };
    await expect(signUp("a@example.test", "x")).rejects.toMatchObject({ failure: "weakPasswordLength" });
    replies["/sign-up/email"] = { status: 422, body: { code: "USER_ALREADY_EXISTS_USE_ANOTHER_EMAIL" } };
    await expect(signUp("a@example.test", "x")).rejects.toMatchObject({ failure: "signUpRefused" });
  });

  it("R9324005 what a mailer answers of an account is never told (R192)", async () => {
    const calls: [string, () => Promise<void>][] = [
      ["/send-verification-email", () => resendConfirmation("a@example.test")],
      ["/request-password-reset", () => requestPasswordReset("a@example.test")],
      ["/email-otp/send-verification-otp", () => requestEmailSignIn("a@example.test")],
    ];
    for (const [path, call] of calls) {
      for (const status of [200, 400, 404, 429, 500]) {
        replies[path] = { status, body: { code: "USER_NOT_FOUND" } };
        await expect(call(), `${path} ${String(status)}`).resolves.toBeUndefined();
      }
      replies[path] = { status: 400, body: { code: "INVALID_EMAIL" } };
      await expect(call(), path).rejects.toMatchObject({ failure: "invalidEmail" });
    }
    expect(pendingReset()).toBe("a@example.test");
    expect(emailCodeNotice()).toBe(AUTH_NOTICES.emailCodeOnlySent);
  });

  it("R9324005 an emailed code signs in, and a wrong one is refused as any", async () => {
    replies["/sign-in/email-otp"] = { body: { user: USER }, cookies: [setsToken()] };
    await expect(verifyEmailCode("a@example.test", "1234 5678")).resolves.toMatchObject({ session: { accessToken: TOKEN } });
    expect(lastTo("/sign-in/email-otp").body).toEqual({ email: "a@example.test", otp: "12345678" });
    replies["/sign-in/email-otp"] = { status: 400, body: { code: "INVALID_OTP" } };
    await expect(verifyEmailCode("a@example.test", "12345678")).rejects.toMatchObject({ failure: "codeInvalid" });
  });

  it("R9324005 a reset link's token saves one password, and only that", async () => {
    const held = resetSession("reset-t0ken");
    expect(isResetSession(held)).toBe(true);
    replies["/reset-password"] = { body: { status: true } };
    await updatePassword(held.accessToken, "correct horse battery");
    expect(lastTo("/reset-password").body).toEqual({ token: "reset-t0ken", newPassword: "correct horse battery" });
    replies["/reset-password"] = { status: 400, body: { code: "INVALID_TOKEN" } };
    await expect(updatePassword(held.accessToken, "correct horse battery")).rejects.toMatchObject({ failure: "linkExpired" });
    sent.length = 0;
    await expect(updatePassword(TOKEN, "correct horse battery")).rejects.toMatchObject({ failure: "linkExpired" });
    expect(sent).toEqual([]);
  });

  it("R9324005 an address change is asked for with the session, and refused in one sentence (R663)", async () => {
    replies["/change-email"] = { body: { status: true } };
    await requestEmailChange(TOKEN, "b@example.test");
    expect(lastTo("/change-email").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}`);
    expect(lastTo("/change-email").body?.["callbackURL"]).toBe(`${window.location.origin}/login?confirmed=email_change`);
    replies["/change-email"] = { status: 400 };
    await expect(requestEmailChange(TOKEN, "b@example.test")).rejects.toMatchObject({ failure: "emailChangeRefused" });
    replies["/change-email"] = { status: 401 };
    await expect(requestEmailChange(TOKEN, "b@example.test")).rejects.toMatchObject({ failure: "sessionEnded" });
  });
});

describe("the authenticator app's code, which our server keeps", () => {
  it("R9324002 a sign-in that owes a code says so, and the code proves the same session", async () => {
    replies["/sign-in/email"] = { body: { user: USER }, cookies: [setsToken()] };
    replies["/api/auth/second-factor"] = { body: { on: true, proved: false } };
    const result = await signIn("a@example.test", "pw");
    expect(result.secondFactor).toBe("authenticator");
    expect(lastTo("/api/auth/second-factor").headers.get("Authorization")).toBe(`Bearer ${TOKEN}`);
    replies["/api/auth/second-factor/prove"] = { status: 204 };
    await expect(verifySecondFactor(result.session, "authenticator", "123 456")).resolves.toBe(result.session);
    expect(lastTo("/api/auth/second-factor/prove").body).toEqual({ code: "123456" });
    replies["/api/auth/second-factor/prove"] = { status: 400, body: { error: { code: "invalid_code", message: "no" } } };
    await expect(verifySecondFactor(result.session, "authenticator", "123456")).rejects.toMatchObject({ failure: "mfaCodeInvalid" });
  });

  it("R9324005 a sign-in whose code can't be asked about is refused, and its session ended", async () => {
    replies["/sign-in/email"] = { body: { user: USER }, cookies: [setsToken()] };
    replies["/api/auth/second-factor"] = { status: 503, body: { error: { code: "unavailable", message: "no" } } };
    replies["/sign-out"] = {};
    await expect(signIn("a@example.test", "pw")).rejects.toMatchObject({ failure: "service" });
    expect(lastTo("/sign-out").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}`);
  });

  it("R9324002 a new app is shown as the server's QR code and its key", async () => {
    replies["/api/auth/second-factor"] = { status: 201, body: { secret: "GEZD", uri: "otpauth://x", qr: "<svg xmlns='x'/>" } };
    await expect(enrollTotp({ accessToken: TOKEN })).resolves.toEqual({
      factorId: "authenticator",
      qrCode: `data:image/svg+xml;charset=utf-8,${encodeURIComponent("<svg xmlns='x'/>")}`,
      secret: "GEZD",
    });
  });
});

describe("Google and Roblox", () => {
  const STATE = "__Host-amplifygen3.state=s1.sig; Path=/; Max-Age=300";

  async function leaveFor(provider: "google" | "custom:roblox"): Promise<string> {
    replies["/sign-in/social"] = { body: { url: "https://provider.test/authorize", redirect: true }, cookies: [STATE] };
    return oauthAuthorizeUrl(provider);
  }

  it("R9324005 Google's own button hands over the nonce Google's token holds", async () => {
    replies["/sign-in/social"] = { body: { user: USER }, cookies: [setsToken()] };
    await expect(signInWithGoogleIdToken("a.b.c", "raw")).resolves.toMatchObject({ session: { accessToken: TOKEN } });
    const { idToken } = lastTo("/sign-in/social").body as { idToken: { token: string; nonce: string } };
    // SHA-256 of "raw", which GIS was given (R2983000).
    expect(idToken).toEqual({ token: "a.b.c", nonce: "d7439bee24773bcbfa2d0a97947ee36227b10d1022b1a55847e928965bb6bfde" });
    // The backend refuses the token unread without these two (CODE_CHALLENGE_REQUIRED, TOKEN_MODE_CALLBACK_REQUIRED).
    expect(lastTo("/sign-in/social").body).toMatchObject({ callbackURL: `${window.location.origin}/?amplifygen3_mode=token` });
    expect(lastTo("/sign-in/social").headers.get("X-AmplifyGen3-Code-Challenge")).toMatch(/^[\w-]{43}$/u);
    expect(window.localStorage.getItem(PKCE_STORAGE_KEY)).toBeNull();
    replies["/sign-in/social"] = { status: 401, body: { code: "INVALID_TOKEN" } };
    await expect(signInWithGoogleIdToken("a.b.c", "raw")).rejects.toMatchObject({ failure: "oauthFailed" });
  });

  it("R160 a refused Google token tells the console its status and code, and nothing else", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const told = async (reply: Reply): Promise<unknown[]> => {
      warn.mockClear();
      replies["/sign-in/social"] = reply;
      await expect(signInWithGoogleIdToken("a.b.c", "raw")).rejects.toMatchObject({
        failure: "oauthFailed",
        message: AUTH_MESSAGES.oauthFailed,
      });
      return warn.mock.calls;
    };
    expect(await told({ status: 401, body: { code: "INVALID_TOKEN", message: "a.b.c" } })).toEqual([
      ["auth.provider_refused", { provider: "google", status: 401, code: "INVALID_TOKEN" }],
    ]);
    expect(await told({ status: 401, body: { code: "<a.b.c raw>" } })).toEqual([
      ["auth.provider_refused", { provider: "google", status: 401, code: "none" }],
    ]);
    // Answered, with no session in it.
    expect(await told({ body: { user: USER } })).toEqual([
      ["auth.provider_refused", { provider: "google", status: 200, code: "none" }],
    ]);
    warn.mockRestore();
  });

  it("R9324005 a provider's return signs in only the browser that left, once", async () => {
    await expect(leaveFor("custom:roblox")).resolves.toBe("https://provider.test/authorize");
    expect(lastTo("/sign-in/social").body).toEqual({
      provider: "roblox",
      callbackURL: `${window.location.origin}/?amplifygen3_mode=token`,
      amplifygen3Resume: true,
    });
    replies["/token-mode/resume"] = { body: { redirectTo: `${window.location.origin}/` }, cookies: [setsToken()] };
    replies["/get-session"] = { body: { user: USER } };
    await expect(exchangeAuthCode("handle-1")).resolves.toMatchObject({ kind: "session", flow: "oauth", session: { accessToken: TOKEN } });
    expect(lastTo("/token-mode/resume").headers.get(SESSION_HEADER)).toBe("__Host-amplifygen3.state=s1.sig");

    // Again, or in another browser: nothing is asked.
    sent.length = 0;
    await expect(exchangeAuthCode("handle-1")).resolves.toEqual({ kind: "refused", flow: "oauth" });
    expect(sent).toEqual([]);
    expect(window.localStorage.getItem(FLOW_STORAGE_KEY)).toBeNull();
  });

  it("R9324005 a return the backend answers with an error signs nobody in", async () => {
    await leaveFor("google");
    replies["/token-mode/resume"] = {
      body: { redirectTo: `${window.location.origin}/?error=account_not_linked` },
      cookies: [setsToken()],
    };
    await expect(exchangeAuthCode("handle-1")).resolves.toEqual({ kind: "refused", flow: "oauth" });
  });

  it("R9324005 a start with no state cookie to come back with never leaves", async () => {
    replies["/sign-in/social"] = { body: { url: "https://provider.test/authorize" } };
    await expect(oauthAuthorizeUrl("google")).rejects.toMatchObject({ failure: "service" });
  });

  it("R9324005 linking goes and comes back with the account's own session", async () => {
    writeSession({ accessToken: TOKEN });
    replies["/link-social"] = { body: { url: "https://provider.test/authorize" }, cookies: [STATE] };
    await identityLinkUrl("google", TOKEN);
    expect(lastTo("/link-social").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}`);
    replies["/token-mode/resume"] = { body: { redirectTo: "/" } };
    replies["/get-session"] = { body: { user: USER } };
    await expect(exchangeAuthCode("handle-1")).resolves.toMatchObject({ kind: "session", flow: "link", session: { accessToken: TOKEN } });
    expect(lastTo("/token-mode/resume").headers.get(SESSION_HEADER)).toBe(`${COOKIE}=${TOKEN}; __Host-amplifygen3.state=s1.sig`);
  });

  it("R9324006 an account's ways in are read and removed by Amplify's names, and Roblox is not one to link", async () => {
    replies["/list-accounts"] = { body: [{ id: "i1", providerId: "credential" }, { id: "i2", providerId: "roblox" }, { id: 3 }] };
    await expect(listIdentities(TOKEN)).resolves.toEqual([
      { id: "i1", provider: "credential" },
      { id: "i2", provider: "custom:roblox" },
    ]);
    replies["/unlink-account"] = { status: 400, body: { code: "FAILED_TO_UNLINK_LAST_ACCOUNT" } };
    await expect(unlinkIdentity(TOKEN, "i2")).rejects.toMatchObject({ failure: "lastIdentity" });
    expect(linkableProviders()).toEqual(["google"]);
    vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", "");
    expect(linkableProviders()).toEqual(["google", "custom:roblox"]);
  });
});

describe("an address Amplify sends the player back to", () => {
  const read = (path: string): unknown => parseAuthRedirect(new URL(path, "https://jackioh.test"));

  it("R9324005 is read for what it says, and only on a build that uses Amplify", () => {
    const returns: [string, unknown][] = [
      ["/?amplifygen3_mode=token&amplifygen3_resume=h-1", { kind: "code", code: "h-1" }],
      ["/login?confirmed=signup", { kind: "confirmed", linkType: "signup" }],
      ["/login?confirmed=email_change", { kind: "confirmed", linkType: "email_change" }],
      ["/login?reset=1&token=t0k", { kind: "reset", token: "t0k" }],
    ];
    for (const [path, expected] of returns) expect(read(path), path).toEqual(expected);
    expect(read("/login?reset=1&error=INVALID_TOKEN")).toEqual({ kind: "error", failure: "linkExpired", mailed: true });
    expect(read("/login?confirmed=signup&error=TOKEN_EXPIRED")).toEqual({ kind: "error", failure: "linkExpired", mailed: true });
    expect(read("/?amplifygen3_mode=token&error=access_denied")).toEqual({ kind: "error", failure: "linkDenied" });
    for (const path of ["/login?confirmed=other", "/login?reset=1", "/login?reset=1&token=a%20b", "/account?confirmed=signup"]) {
      expect(read(path), path).toEqual({ kind: "none" });
    }
    vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", "");
    for (const [path] of returns) expect(read(path), path).toEqual({ kind: "none" });
  });
});
