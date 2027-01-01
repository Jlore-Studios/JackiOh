// Spec 14: landing and sign-in (B22, B23, B29-B31, B37 and B40).
// No server or provider: API calls are intercepted, sessions seed in `onBeforeLoad`, and links use
// `/login` hashes or queries. Cloudflare's script is support/turnstile.ts's stand-in.

import {
  AUTH_PASSWORD_MIN_LENGTH,
} from "../../../apps/web/src/wire/serverConfig.ts";
import {
  activateTestid,
  landingTestid,
  loginTestid,
  resetTestid,
  shellTestid,
} from "../../../apps/web/src/auth/testids.ts";
import {
  SESSION_STORAGE_KEY,
  rememberPendingEmail,
  rememberPendingReset,
} from "../../../apps/web/src/net/session.ts";
import { SESSION_STORAGE_KEY as FIXTURE_SESSION_KEY, routes } from "../../support/config.ts";
import { PLAY_SCREEN, PLAY_SIGN_IN, ts as byTestid } from "../../support/testids.ts";
import { TURNSTILE_PASS, TURNSTILE_SITE_KEY, stubTurnstile } from "../../support/turnstile.ts";

// Values from config

const TOKEN = "e2e-token-spec-14";
const EMAIL = "e2e-spec14@jackioh.test";

/** A server 429 sentence the screen must relay verbatim. */
const SERVER_RATE_SENTENCE = "Too many attempts. Wait, then try again. (spec 14 stub)";
const RETRY_AFTER_MS = 3_600_000;
/** The server's own words for a token Cloudflare refused (crates/server/src/turnstile.rs). */
const CHECK_FAILED_SENTENCE = "The check didn't pass. Try it again.";

/** Provider text that must never reach the page (R193). */
const PROVIDER_TEXT = "PROVIDER-SAYS-7f3a Email link is invalid or has expired";

/** The 404 play's testids, which live in notfound/NotFoundPlay.tsx, a component file this project does not type-check. */
const NOT_FOUND = {
  path: "not-found-path",
  lost: "not-found-lost",
  ways: "not-found-ways",
  way: "not-found-way-",
  wayKeys: ["play", "practice", "almanac"],
} as const;

/** Routes omitted from support/config.ts, copied from navigate.ts because e2e type-checks alone. */
const LANDING = "/";
const RESET_PASSWORD = "/reset-password";

// Stubbed API

type MeState = "pending" | "active" | "banned" | "failing";

type Api = {
  me: MeState;
  activate: "rateLimited" | "invalid";
  /** Server-owned address by bearer token; a forged JWT payload must not choose the account. */
  accounts: Record<string, string>;
};

function corsHeaders(origin: unknown): Record<string, string> {
  return {
    "access-control-allow-origin": typeof origin === "string" ? origin : "*",
    "access-control-allow-methods": "GET, POST, PUT, DELETE, OPTIONS",
    "access-control-allow-headers": "authorization, content-type, idempotency-key",
    "access-control-expose-headers": "retry-after",
    "access-control-max-age": "600",
    "content-type": "application/json",
  };
}

function meBody(status: "pending" | "active" | "banned", email: string = EMAIL) {
  return {
    profile: { id: "profile-spec-14", status },
    emailVerified: true,
    currentMatchId: null,
    currentSeriesId: null,
    email,
  };
}

function payloadEmail(token: string): string | null {
  const payload = token.split(".")[1];
  if (payload === undefined || payload.length === 0) return null;
  try {
    const base64 = payload.replace(/-/g, "+").replace(/_/g, "/");
    const claims = JSON.parse(atob(base64 + "=".repeat((4 - (base64.length % 4)) % 4))) as { email?: unknown };
    return typeof claims.email === "string" ? claims.email : null;
  } catch {
    return null;
  }
}

function bearerOf(header: string | string[] | undefined): string {
  const value = Array.isArray(header) ? (header[0] ?? "") : (header ?? "");
  return value.replace(/^Bearer /, "");
}

/** A live API state: StrictMode may read twice, so tests change fields rather than a counter. */
function stubApi(initial: Partial<Api> = {}): Api {
  const api: Api = { me: "pending", activate: "rateLimited", accounts: {}, ...initial };

  // Cypress tries newest routes first; this catch-all must be registered first.
  cy.intercept({ pathname: /^\/api\// }, (req) => {
    const headers = corsHeaders(req.headers.origin);
    if (req.method === "OPTIONS") {
      req.reply({ statusCode: 204, headers });
      return;
    }
    req.reply({
      statusCode: 404,
      headers,
      body: { error: { code: "not_found", message: `spec 14 has no stub for ${req.url}` } },
    });
  });

  cy.intercept({ method: "GET", pathname: "/api/auth/me" }, (req) => {
    const headers = corsHeaders(req.headers.origin);
    if (api.me === "failing") {
      req.reply({ statusCode: 500, headers, body: { error: { code: "internal", message: "the server fell over" } } });
      return;
    }
    const bearer = bearerOf(req.headers.authorization);
    const email = api.accounts[bearer] ?? payloadEmail(bearer) ?? EMAIL;
    req.reply({ statusCode: 200, headers, body: meBody(api.me, email) });
  }).as("me");

  cy.intercept({ method: "GET", pathname: "/api/account/activation" }, (req) => {
    req.reply({
      statusCode: 200,
      headers: corsHeaders(req.headers.origin),
      body: { siteKey: TURNSTILE_SITE_KEY, paused: false },
    });
  }).as("activation");

  cy.intercept({ method: "POST", pathname: "/api/account/activate" }, (req) => {
    const headers = corsHeaders(req.headers.origin);
    if (api.activate === "invalid") {
      req.reply({
        statusCode: 403,
        headers,
        body: { error: { code: "check_failed", message: CHECK_FAILED_SENTENCE } },
      });
      return;
    }
    req.reply({
      statusCode: 429,
      headers: { ...headers, "retry-after": String(Math.ceil(RETRY_AFTER_MS / 1000)) },
      body: { error: { code: "rate_limited", message: SERVER_RATE_SENTENCE, details: { retryAfterMs: RETRY_AFTER_MS } } },
    });
  }).as("activate");

  return api;
}

function forbidProvider(): void {
  cy.intercept({ pathname: /\/auth\/v1\// }, () => {
    throw new Error("spec 14 must never reach the auth provider");
  }).as("provider");
}

function visitSignedIn(path: string): void {
  cy.visit(path, {
    onBeforeLoad(win) {
      win.localStorage.setItem(FIXTURE_SESSION_KEY, JSON.stringify({ accessToken: TOKEN }));
    },
  });
}

function sessionKeysIn(win: Window): { real: string | null; fixture: string | null } {
  return {
    // R632: a real sign-in stays in sessionStorage.
    real: win.sessionStorage.getItem(SESSION_STORAGE_KEY) ?? win.localStorage.getItem(SESSION_STORAGE_KEY),
    fixture: win.localStorage.getItem(FIXTURE_SESSION_KEY),
  };
}

// Emailed links

function base64url(text: string): string {
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/(?:==?)?$/, "");
}

/** An unsigned JWT for link tests; the client never verifies it. */
function unsignedJwt(email: string): string {
  const header = base64url(JSON.stringify({ alg: "none", typ: "JWT" }));
  const payload = base64url(
    JSON.stringify({ sub: "user-spec-14", email, role: "authenticated", exp: Math.floor(Date.now() / 1000) + 3600 }),
  );
  return `${header}.${payload}.unsigned`;
}

function tokenLink(type: string, accessToken: string): string {
  const params = new URLSearchParams({
    access_token: accessToken,
    refresh_token: "refresh-spec-14",
    expires_at: String(Math.floor(Date.now() / 1000) + 3600),
    expires_in: "3600",
    token_type: "bearer",
    type,
  });
  return `${routes.login()}#${params.toString()}`;
}

function errorLink(params: Record<string, string>, where: "fragment" | "query"): string {
  const encoded = new URLSearchParams(params).toString();
  return where === "fragment" ? `${routes.login()}#${encoded}` : `${routes.login()}?${encoded}`;
}

function expectScrubbed(secret: string): void {
  cy.location("hash").should("eq", "");
  cy.location("href").should("not.contain", secret);
}

describe("B37 the landing page", () => {
  it("B37 anonymous: the three doors link to /play, /collection and /shop, and the corner offers sign-in", () => {
    stubApi();
    cy.visit(LANDING);

    cy.get(byTestid(landingTestid.root)).should("be.visible");
    cy.get(byTestid(landingTestid.play)).should("be.visible").closest("a").should("have.attr", "href", routes.play());
    cy.get(byTestid(landingTestid.collection)).should("be.visible").closest("a").should("have.attr", "href", routes.collection());
    cy.get(byTestid(landingTestid.shop)).should("be.visible").closest("a").should("have.attr", "href", routes.shop());
    cy.get(byTestid(landingTestid.signIn)).should("be.visible");
    cy.get(byTestid(landingTestid.account)).should("not.exist");

    cy.get(byTestid(landingTestid.signIn)).click();
    cy.location("pathname").should("eq", routes.login());
    cy.get(byTestid(loginTestid.form)).should("be.visible");
  });

  it("B37 signed in: the corner offers landing-account and no sign-in", () => {
    stubApi({ me: "active" });
    visitSignedIn(LANDING);

    cy.get(byTestid(landingTestid.account)).should("be.visible");
    cy.get(byTestid(landingTestid.signIn)).should("not.exist");
  });

  it("B37 Collection while anonymous goes through the gate to /login", () => {
    stubApi();
    cy.visit(LANDING);
    cy.get(byTestid(landingTestid.collection)).click();
    cy.location("pathname").should("eq", routes.login());
  });

  it("B37 Play moves the URL to /play, whose hub an anonymous visitor sees with a way to sign in (R1578000)", () => {
    stubApi();
    cy.visit(LANDING);
    cy.get(byTestid(landingTestid.play)).click();
    cy.location("pathname").should("eq", routes.play());
    cy.get(byTestid(PLAY_SCREEN)).should("be.visible");
    cy.get(byTestid(PLAY_SIGN_IN)).should("be.visible");
    cy.get(byTestid(loginTestid.form)).should("not.exist");
  });
});

describe("#9591 a browser too old to run the client", () => {
  const OLD_BROWSER = byTestid("old-browser");

  /** The entry script's address, as `/`'s own HTML names it. */
  function entryAddress(): Cypress.Chainable<string> {
    return cy
      .request(LANDING)
      .its("body")
      .then((body: string) => {
        const src = /<script type="module"[^>]*\ssrc="([^"]+)"/.exec(body)?.[1] ?? "";
        expect(src, "the page's entry script").not.to.equal("");
        return cy.wrap(src);
      });
  }

  it("R9591000 a page whose entry script fails to parse says the browser is too old", () => {
    // The parse error is the point; this test alone lets it pass.
    cy.on("uncaught:exception", () => false);
    stubApi();
    entryAddress().then((entry) => {
      cy.intercept("GET", entry, { body: "const = ;", headers: { "content-type": "text/javascript" } }).as("entry");
    });
    cy.visit(LANDING);
    cy.wait("@entry");

    cy.get(OLD_BROWSER)
      .should("be.visible")
      .and("have.text", "Your browser is too old for JackiOh. Update it, or try another one.");
  });

  it("R9591000 a page whose entry script is slow never says so", () => {
    stubApi();
    cy.readFile("../apps/web/public/old-browser.js").then((source: string) => {
      const waitMs = Number(/var WAIT_MS = (\d+);/.exec(source)?.[1]);
      expect(waitMs, "old-browser.js's WAIT_MS").to.be.greaterThan(0);
      entryAddress().then((entry) => {
        // The entry arrives only after the script's whole wait.
        cy.intercept("GET", entry, (req) => {
          req.on("response", (res) => {
            res.setDelay(waitMs * 2);
          });
        }).as("entry");
      });
    });
    cy.visit(LANDING);
    cy.wait("@entry");

    cy.get(byTestid(landingTestid.root)).should("be.visible");
    cy.get(OLD_BROWSER).should("not.exist");
  });
});

// B22: a rate limit is a rate limit (R192)

describe("B22 a refused check", () => {
  function openCheck(api: Partial<Api>): void {
    stubTurnstile();
    stubApi({ me: "pending", ...api });
    visitSignedIn(routes.activate());
  }

  it("B22 R10423001 a rate limit shows the server's sentence and the wait, and holds Try again", () => {
    openCheck({ activate: "rateLimited" });

    cy.wait("@activate").its("request.body").should("deep.equal", { turnstileToken: TURNSTILE_PASS });
    cy.get(byTestid(activateTestid.error)).should("have.text", SERVER_RATE_SENTENCE);
    cy.get(byTestid(activateTestid.rateLimited)).should("be.visible");
    cy.get(byTestid(activateTestid.retry)).should("be.disabled");
    cy.get("@activate.all").should("have.length", 1);
  });

  it("B22 R10423001 a failed check says so with no wait, and only Try again sends another token", () => {
    openCheck({ activate: "invalid" });

    cy.wait("@activate");
    cy.get(byTestid(activateTestid.error)).should("have.text", CHECK_FAILED_SENTENCE);
    cy.get(byTestid(activateTestid.rateLimited)).should("not.exist");
    cy.get("@activate.all").should("have.length", 1);
    cy.get(byTestid(activateTestid.retry)).click();
    cy.wait("@activate");
  });
});

/** `navTestid.back` is in JSX, outside this bundle. */
const NAV_BACK = "nav-back";

describe("B23 the check's way out", () => {
  it("B23 offers back, the account's email and sign-out; sign-out clears both keys and lands on /", () => {
    stubTurnstile("never");
    stubApi({ me: "pending" });
    cy.visit(routes.activate(), {
      onBeforeLoad(win) {
        win.localStorage.setItem(FIXTURE_SESSION_KEY, JSON.stringify({ accessToken: TOKEN }));
        win.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
      },
    });
    cy.get(byTestid(activateTestid.widget)).should("be.visible");

    cy.get(byTestid(NAV_BACK)).should("be.visible");
    cy.get(byTestid(activateTestid.accountEmail)).should("have.text", EMAIL);
    cy.get(byTestid(activateTestid.signOut)).should("be.visible").click();

    cy.location("pathname").should("eq", LANDING);
    cy.get(byTestid(landingTestid.root)).should("be.visible");
    cy.get(byTestid(landingTestid.signIn)).should("be.visible");
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });
});

// Without a provider, a sign-in fails before any request; the screen must keep the form.

const PASSWORD = "e2e-spec14-password";

function submitSignIn(): void {
  cy.get(byTestid(loginTestid.email)).clear().type(EMAIL);
  cy.get(byTestid(loginTestid.password)).clear().type(PASSWORD, { log: false });
  cy.get(byTestid(loginTestid.submit)).click();
}

function expectStillSigningIn(): void {
  cy.get(byTestid(loginTestid.error)).should("be.visible").and("have.attr", "role", "alert");
  cy.get(byTestid(loginTestid.error)).invoke("text").should("not.be.empty");
  cy.location("pathname").should("eq", routes.login());
  cy.get(byTestid(loginTestid.form)).should("have.attr", "data-mode", "signIn");
  cy.get(byTestid(loginTestid.email)).should("have.value", EMAIL);
  cy.get(byTestid(loginTestid.password)).should("have.value", PASSWORD);
  cy.get(byTestid(loginTestid.submit)).should("be.enabled");
  cy.window().then((win) => {
    expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
  });
}

function storedValues(win: Window): string[] {
  const values: string[] = [];
  for (const storage of [win.sessionStorage, win.localStorage]) {
    for (let index = 0; index < storage.length; index += 1) {
      values.push(storage.getItem(storage.key(index) ?? "") ?? "");
    }
  }
  return values;
}

describe("#479 a failed sign-in stays on the sign-in screen", () => {
  it("#479 from the main menu: the sentence shows above the form, which keeps what was typed", () => {
    stubApi();
    forbidProvider();
    cy.visit(LANDING);
    cy.get(byTestid(landingTestid.signIn)).click();
    cy.location("pathname").should("eq", routes.login());

    submitSignIn();
    expectStillSigningIn();
  });

  it("#479 sent by a protected screen: a failure stays on the sign-in screen, which keeps no way back to that screen", () => {
    stubApi();
    forbidProvider();
    cy.visit(routes.deckbuilder());
    cy.location("pathname").should("eq", routes.login());

    submitSignIn();
    expectStillSigningIn();
    // A sign-in returns to the main menu, not its protected origin.
    cy.window().then((win) => {
      for (const value of storedValues(win)) expect(value).not.to.contain(routes.deckbuilder());
    });

    cy.get(byTestid(NAV_BACK)).click();
    cy.location("pathname").should("eq", LANDING);
    cy.get(byTestid(landingTestid.root)).should("be.visible");
  });
});

// B29, B30: emailed links (R193)

describe("B29 a confirmation link", () => {
  it("R193 B29 whose email matches the sign-up this browser started still signs nothing in: the player signs in with their password", () => {
    // A link is not proof that this browser owns the address.
    stubApi({ me: "pending" });
    forbidProvider();
    const jwt = unsignedJwt(EMAIL);

    cy.visit(tokenLink("signup", jwt), {
      onBeforeLoad() {
        rememberPendingEmail(EMAIL);
      },
    });

    cy.get(byTestid(loginTestid.confirmed)).should("be.visible");
    cy.location("pathname").should("eq", routes.login());
    cy.get(byTestid(loginTestid.password)).should("be.visible").and("have.value", "");
    expectScrubbed(jwt);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
      expect(win.sessionStorage.getItem(SESSION_STORAGE_KEY)).to.eq(null);
      expect(win.localStorage.getItem(SESSION_STORAGE_KEY)).to.eq(null);
    });
  });

  it("B29 with no sign-up remembered stores nothing, says the email is confirmed and fills in nothing", () => {
    stubApi();
    forbidProvider();
    const jwt = unsignedJwt(EMAIL);

    cy.visit(tokenLink("signup", jwt));

    cy.get(byTestid(loginTestid.confirmed)).should("be.visible");
    // A link could be anyone's; its address must not arm this browser's guard.
    cy.get(byTestid(loginTestid.email)).should("have.value", "");
    cy.location("pathname").should("eq", routes.login());
    expectScrubbed(jwt);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("B29 whose email differs from the remembered sign-up stores nothing (login CSRF)", () => {
    stubApi();
    forbidProvider();
    const jwt = unsignedJwt("attacker@jackioh.test");

    cy.visit(tokenLink("signup", jwt), {
      onBeforeLoad() {
        rememberPendingEmail(EMAIL);
      },
    });

    cy.get(byTestid(loginTestid.confirmed)).should("be.visible");
    cy.location("pathname").should("eq", routes.login());
    expectScrubbed(jwt);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("R193 a token whose payload names the remembered address, but which the server says is another account's, stores nothing", () => {
    const api = stubApi();
    forbidProvider();
    // The readable, unverified payload claims the victim's address.
    const jwt = unsignedJwt(EMAIL);
    api.accounts[jwt] = "attacker@jackioh.test";

    cy.visit(tokenLink("signup", jwt), {
      onBeforeLoad() {
        rememberPendingEmail(EMAIL);
      },
    });

    cy.get(byTestid(loginTestid.confirmed)).should("be.visible");
    cy.location("pathname").should("eq", routes.login());
    cy.get(byTestid(loginTestid.email)).should("have.value", "");
    expectScrubbed(jwt);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });
});

describe("B30 a recovery link and an expired link", () => {
  it("B30 a recovery link goes to /reset-password, shows the address, and keeps the session out of storage", () => {
    stubApi();
    forbidProvider();
    const jwt = unsignedJwt(EMAIL);

    // R193: only a reset this browser asked for is accepted.
    cy.visit(tokenLink("recovery", jwt), {
      onBeforeLoad() {
        rememberPendingReset(EMAIL);
      },
    });

    cy.location("pathname").should("eq", RESET_PASSWORD);
    cy.get(byTestid(resetTestid.email)).should("contain.text", EMAIL);
    expectScrubbed(jwt);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("R193 a recovery link this browser never asked for holds nothing until the player types the address it was sent to", () => {
    stubApi();
    forbidProvider();
    const jwt = unsignedJwt("attacker@jackioh.test");

    cy.visit(tokenLink("recovery", jwt));

    cy.get(byTestid(loginTestid.recoveryClaim)).should("be.visible");
    cy.get(byTestid(loginTestid.form)).should("have.attr", "data-mode", "claimReset");
    cy.get(byTestid(loginTestid.email)).should("have.value", "");
    cy.location("pathname").should("eq", routes.login());
    expectScrubbed(jwt);

    cy.get(byTestid(loginTestid.email)).type(EMAIL);
    cy.get(byTestid(loginTestid.submit)).click();
    cy.get(byTestid(loginTestid.emailError)).should("be.visible");
    cy.location("pathname").should("eq", routes.login());
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("R193 a reset asked for on another device works here once the player types its address", () => {
    stubApi();
    forbidProvider();
    const jwt = unsignedJwt(EMAIL);

    cy.visit(tokenLink("recovery", jwt));

    cy.get(byTestid(loginTestid.recoveryClaim)).should("be.visible");
    cy.get(byTestid(loginTestid.email)).type(EMAIL.toUpperCase());
    cy.get(byTestid(loginTestid.submit)).click();
    cy.location("pathname").should("eq", RESET_PASSWORD);
    cy.get(byTestid(resetTestid.email)).should("contain.text", EMAIL);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  for (const where of ["fragment", "query"] as const) {
    it(`B30 an otp_expired link in the ${where} shows the link error, resend and forgot, and never the provider's text`, () => {
      stubApi();
      forbidProvider();

      cy.visit(
        errorLink({ error: "access_denied", error_code: "otp_expired", error_description: PROVIDER_TEXT }, where),
      );

      cy.get(byTestid(loginTestid.linkError)).should("be.visible");
      cy.get(byTestid(loginTestid.resend)).should("be.visible");
      cy.get(byTestid(loginTestid.forgot)).should("be.visible");
      cy.get("body").should("not.contain.text", "PROVIDER-SAYS-7f3a");
      cy.location("pathname").should("eq", routes.login());
      cy.location("hash").should("eq", "");
      cy.location("search").should("eq", "");
    });
  }

  it("B30 another link error shows the same link error, and markup in its description is never rendered", () => {
    stubApi();
    forbidProvider();

    cy.visit(
      errorLink(
        {
          error: "server_error",
          error_code: "unexpected_failure",
          error_description: '<img src="x" data-spec14="xss" onerror="window.__spec14Xss = true">',
        },
        "fragment",
      ),
    );

    cy.get(byTestid(loginTestid.linkError)).should("be.visible");
    cy.get('[data-spec14="xss"]').should("not.exist");
    cy.get("body").should("not.contain.text", "onerror");
    cy.window().should("not.have.property", "__spec14Xss");
    cy.location("hash").should("eq", "");
  });

  it("B30 the forgot action beside a link error opens the forgot form", () => {
    stubApi();
    forbidProvider();
    cy.visit(errorLink({ error: "access_denied", error_code: "otp_expired" }, "fragment"));

    cy.get(byTestid(loginTestid.forgot)).click();

    cy.get(byTestid(loginTestid.form)).should("have.attr", "data-mode", "forgot");
  });
});

describe("B31 the reset screen", () => {
  function openWithRecoveryLink(): void {
    stubApi();
    forbidProvider();
    cy.visit(tokenLink("recovery", unsignedJwt(EMAIL)), {
      onBeforeLoad() {
        rememberPendingReset(EMAIL);
      },
    });
    cy.location("pathname").should("eq", RESET_PASSWORD);
    cy.get(byTestid(resetTestid.form)).should("be.visible");
  }

  it("B31 refuses a password shorter than AUTH_PASSWORD_MIN_LENGTH without sending it", () => {
    openWithRecoveryLink();
    const short = "p".repeat(AUTH_PASSWORD_MIN_LENGTH - 1);

    cy.get(byTestid(resetTestid.password)).type(short);
    cy.get(byTestid(resetTestid.confirm)).type(short);
    cy.get(byTestid(resetTestid.submit)).click();

    cy.get(byTestid(resetTestid.passwordError)).should("be.visible");
    cy.get(byTestid(resetTestid.password)).should("have.attr", "aria-invalid", "true");
    cy.location("pathname").should("eq", RESET_PASSWORD);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("B31 refuses a confirmation that does not match, without sending it", () => {
    openWithRecoveryLink();
    const password = "p".repeat(AUTH_PASSWORD_MIN_LENGTH + 4);

    cy.get(byTestid(resetTestid.password)).type(password);
    cy.get(byTestid(resetTestid.confirm)).type(`${password}x`);
    cy.get(byTestid(resetTestid.submit)).click();

    cy.get(byTestid(resetTestid.confirmError)).should("be.visible");
    cy.location("pathname").should("eq", RESET_PASSWORD);
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  it("B31 the new password can be shown and hidden", () => {
    openWithRecoveryLink();
    cy.get(byTestid(resetTestid.password)).should("have.attr", "type", "password");
    cy.get(byTestid(resetTestid.togglePassword)).click();
    cy.get(byTestid(resetTestid.password)).should("have.attr", "type", "text");
    cy.get(byTestid(resetTestid.togglePassword)).click();
    cy.get(byTestid(resetTestid.password)).should("have.attr", "type", "password");
  });

  it("B31 without a recovery session it shows reset-no-link; request-new opens the forgot form", () => {
    stubApi();
    cy.visit(RESET_PASSWORD);

    cy.get(byTestid(resetTestid.noLink)).should("be.visible");
    cy.get(byTestid(resetTestid.form)).should("not.exist");
    cy.get(byTestid(resetTestid.requestNew)).click();

    cy.location("pathname").should("eq", routes.login());
    cy.get(byTestid(loginTestid.form)).should("have.attr", "data-mode", "forgot");
  });

  it("B31 without a recovery session, back-to-sign-in goes to /login", () => {
    stubApi();
    cy.visit(RESET_PASSWORD);

    cy.get(byTestid(resetTestid.backToSignIn)).click();

    cy.location("pathname").should("eq", routes.login());
    cy.get(byTestid(loginTestid.form)).should("be.visible");
  });
});

describe("B40 the shell's exits", () => {
  it("B40 the gate's error panel offers retry, home and sign-out; retry opens the gate once /api/auth/me answers", () => {
    stubTurnstile("never");
    const api = stubApi({ me: "failing" });
    visitSignedIn(routes.activate());

    cy.get(byTestid(shellTestid.error)).should("be.visible");
    cy.get(byTestid(shellTestid.retry)).should("be.visible");
    cy.get(byTestid(shellTestid.home)).should("be.visible");
    cy.get(byTestid(shellTestid.signOut)).should("be.visible");

    cy.then(() => {
      api.me = "pending";
    });
    cy.get(byTestid(shellTestid.retry)).click();

    cy.get(byTestid(activateTestid.widget)).should("be.visible");
    cy.get(byTestid(shellTestid.error)).should("not.exist");
    cy.location("pathname").should("eq", routes.activate());
  });

  it("B40 gate-home on the error panel goes to the landing page", () => {
    stubApi({ me: "failing" });
    visitSignedIn(routes.deckbuilder());

    cy.get(byTestid(shellTestid.home)).click();

    cy.location("pathname").should("eq", LANDING);
    cy.get(byTestid(landingTestid.root)).should("be.visible");
  });

  it("B40 the banned panel offers home and sign-out; sign-out clears the session and loads /", () => {
    stubApi({ me: "banned" });
    visitSignedIn(routes.deckbuilder());

    cy.get(byTestid(shellTestid.home)).should("be.visible");
    cy.get(byTestid(shellTestid.signOut)).should("be.visible").click();

    cy.location("pathname").should("eq", LANDING);
    cy.get(byTestid(landingTestid.root)).should("be.visible");
    cy.get(byTestid(landingTestid.signIn)).should("be.visible");
    cy.window().then((win) => {
      expect(sessionKeysIn(win)).to.deep.equal({ real: null, fixture: null });
    });
  });

  /**
   * R3127000: the client's 404 at `path`, drawn over whatever the page held before the entry script started: the
   * glitched real path, the lost card, three ways out, and none of the static fallback (`not-found-static`); its
   * way home leads to the landing page.
   */
  function expectNotFoundPlay(path: string): void {
    cy.get(byTestid(shellTestid.notFound)).should("be.visible").and("contain.text", "That page doesn't exist.");
    cy.get(byTestid(shellTestid.notFoundStatic)).should("not.exist");
    cy.get(byTestid(NOT_FOUND.path)).should("have.text", path);
    cy.get(byTestid(NOT_FOUND.lost)).should("exist");
    cy.get(byTestid(NOT_FOUND.ways)).should("be.visible");
    for (const way of NOT_FOUND.wayKeys) cy.get(byTestid(`${NOT_FOUND.way}${way}`)).should("exist");
    cy.get(byTestid(shellTestid.notFoundHome)).click();

    cy.location("pathname").should("eq", LANDING);
    cy.get(byTestid(landingTestid.root)).should("be.visible");
  }

  it("B40 the 404 panel says so in a player's words and offers a way home", () => {
    stubApi();
    cy.visit("/no-such-screen");

    expectNotFoundPlay("/no-such-screen");
  });

  it("R3127000 the built 404.html starts the client, which draws its 404 with the real path", () => {
    stubApi();
    cy.visit("/404.html");

    expectNotFoundPlay("/404.html");
  });
});
