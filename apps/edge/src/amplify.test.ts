// Holds infra/amplify/amplify.jsonc, Amplify's sign-in settings, to the server's and the pages' (#9324).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import { AUTH_PASSWORD_MAX_LENGTH, AUTH_PASSWORD_MIN_LENGTH } from "../../web/src/wire/serverConfig.ts";
import { ROBLOX_PROFILE_PATH } from "./roblox.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const read = (path: string): string => readFileSync(join(ROOT, path), "utf8");

interface Site {
  vars: { JLORE_LOGIN_URL: string };
}

interface Auth {
  trustedOrigins: string[];
  emailAndPassword: Record<string, unknown>;
  emailVerification: Record<string, unknown>;
  user?: { changeEmail?: Record<string, unknown> };
  account: { accountLinking: Record<string, unknown> };
  plugins: { emailOtp: Record<string, unknown>; twoFactor?: unknown; genericOAuth?: { providers: Record<string, unknown>[] } };
  socialProviders: { google?: { clientId: string } };
  platform: { customEmail: { smtp: Record<string, unknown> } };
}

type WaysIn = Pick<Auth, "emailAndPassword" | "plugins" | "user" | "account"> & { socialProviders: object };

const source = read("infra/amplify/amplify.jsonc");
const config = JSON5.parse(source) as {
  deploy?: unknown;
  backend?: { auth?: unknown };
  env: Record<string, { backend?: { auth: Auth } }>;
};

const wrangler = JSON5.parse(read("wrangler.jsonc")) as Site & { env: { staging: Site } };

/** The Jlore Studios login a site signs its players in through, or "" while it has its own sign-in (R10222000). */
const LOGINS: Record<string, string> = {
  production: wrangler.vars.JLORE_LOGIN_URL,
  staging: wrangler.env.staging.vars.JLORE_LOGIN_URL,
};

const PAGES: Record<string, string> = {
  production: "https://jackioh.com",
  staging: "https://staging.jackioh.com",
};

/** Each site's own Roblox app: its page there lists that site's backend as the one return address. */
const ROBLOX_APPS: Record<string, string> = {
  production: "4541366497264561706",
  staging: "8516697895454711891",
};

/** What besides the Jlore Studios login still opens an account, or could take one away from it (R10222008). */
function otherWaysIn({ emailAndPassword, plugins, user, account, socialProviders }: WaysIn): string[] {
  const settings = { emailAndPassword, emailOtp: plugins.emailOtp, changeEmail: user?.changeEmail };
  return [
    // Left out, a setting is Amplify's to decide.
    ...Object.entries(settings).flatMap(([name, setting]) => (setting?.["enabled"] === false ? [] : [name])),
    // A plugin we don't know may be a way in of its own, such as a mailed link or a passkey.
    ...Object.keys(plugins).filter((name) => name !== "emailOtp" && name !== "genericOAuth"),
    ...(account.accountLinking["allowDifferentEmails"] === undefined ? [] : ["allowDifferentEmails"]),
    ...Object.keys(socialProviders),
    ...(plugins.genericOAuth?.providers ?? []).map(({ providerId }) => String(providerId)).filter((id) => id !== "jlore"),
  ];
}

describe("infra/amplify/amplify.jsonc", () => {
  it("#9324 has no settings an environment could inherit by accident", () => {
    expect(config.backend).toEqual({});
    expect(config.env.staging?.backend).toBeDefined();
    expect(config.env.production?.backend).toBeDefined();
  });

  it("#9324 deploys a placeholder page, without which Amplify refuses the backend", () => {
    expect(config.deploy).toEqual({ install: "true", build: "true", output_directory: "public" });
  });

  it("#5726 names each secret and never holds one", () => {
    const secrets = [...source.matchAll(/"(?:clientSecret|username|password)":\s*"([^"]*)"/gu)].map((match) => match[1]);
    expect(secrets.length).toBeGreaterThan(0);
    for (const secret of secrets) expect(secret).toMatch(/^\$\{env:[A-Z_]+\}$/u);
  });

  for (const [name, { backend }] of Object.entries(config.env)) {
    if (backend === undefined) continue;
    const { auth } = backend;
    const login = LOGINS[name];

    it(`#9324 ${name} trusts its own page and no other`, () => {
      expect(auth.trustedOrigins).toEqual([PAGES[name]]);
    });

    it(`#2629 ${name} joins no account by an unconfirmed address, and asks for no second step of Amplify's`, () => {
      // A provider trusted here could join an account by an address it never confirmed.
      expect(auth.account.accountLinking).toEqual({ enabled: true });
      // R9324002: Amplify's own second step would hold back a session our server never hears about.
      expect(auth.plugins.twoFactor).toBeUndefined();
    });

    it(`#9324 ${name} mails as jackioh.com through Amazon SES, over TLS, with SES's own login`, () => {
      expect(auth.platform.customEmail.smtp).toEqual({
        host: "email-smtp.us-east-2.amazonaws.com",
        port: 465,
        username: "${env:SES_SMTP_USERNAME}",
        password: "${env:SES_SMTP_PASSWORD}",
        from: "JackiOh <no-reply@jackioh.com>",
      });
    });

    if (login !== "") {
      it(`R10222000 ${name} signs in through the Jlore Studios login its server and its pages name`, () => {
        expect(auth.plugins.genericOAuth?.providers).toEqual([
          {
            providerId: "jlore",
            name: "Jlore Studios",
            clientId: "jackioh",
            clientSecret: "${env:JLORE_CLIENT_SECRET}",
            discoveryUrl: `${login}/api/auth/.well-known/openid-configuration`,
            scopes: ["openid", "profile", "email"],
          },
        ]);
      });
      continue;
    }

    it(`#2629 ${name} keeps the password and address rules the server and the pages state`, () => {
      expect(auth.emailAndPassword).toEqual({
        enabled: true,
        requireEmailVerification: true,
        minPasswordLength: AUTH_PASSWORD_MIN_LENGTH,
        maxPasswordLength: AUTH_PASSWORD_MAX_LENGTH,
      });
      expect(auth.plugins.emailOtp.disableSignUp).toBe(true);
    });

    it(`R9324004 ${name} asks our Worker who a Roblox player is, and never mails one at sign-up`, () => {
      expect(auth.emailVerification).toEqual({ sendOnSignUp: false, sendOnSignIn: true });
      const providers = auth.plugins.genericOAuth?.providers ?? [];
      expect(providers).toHaveLength(1);
      expect(providers[0]).toMatchObject({
        providerId: "roblox",
        clientId: ROBLOX_APPS[name],
        // R9324011: production's, for either backend.
        userInfoUrl: `${PAGES["production"]}${ROBLOX_PROFILE_PATH}`,
        scopes: ["openid", "profile"],
      });
    });

    it(`R666 ${name}'s page offers only the providers its backend has`, () => {
      const offered = /^VITE_AUTH_OAUTH_PROVIDERS=(.+)$/mu.exec(read(`apps/web/.env.${name}`))?.[1]?.split(",") ?? [];
      const custom = (auth.plugins.genericOAuth?.providers ?? []).map(({ providerId }) => `custom:${String(providerId)}`);
      expect(offered).toContain("google");
      for (const provider of offered) expect([...Object.keys(auth.socialProviders), ...custom]).toContain(provider);
    });

    it(`#9324 ${name} uses the Google client its page draws the button with`, () => {
      const page = /^VITE_GOOGLE_CLIENT_ID=(.+)$/mu.exec(read(`apps/web/.env.${name}`))?.[1];
      expect(auth.socialProviders.google?.clientId).toBe(page);
    });
  }

  it("R10222008 a site that uses the Jlore Studios login leaves no other way in open at Amplify", () => {
    for (const [name, login] of Object.entries(LOGINS)) {
      const auth = config.env[name]?.backend?.auth;
      if (auth === undefined) throw new Error(`${name} has no backend`);
      const open = otherWaysIn(auth);
      if (login !== "") expect(open, name).toEqual([]);
      else expect(open, name).toEqual(["emailAndPassword", "emailOtp", "changeEmail", "google", "roblox"]);
    }
    const off = { enabled: false };
    const plugins = { emailOtp: off, genericOAuth: { providers: [{ providerId: "jlore" }] } };
    const account = { accountLinking: { enabled: true } };
    const only = { emailAndPassword: off, user: { changeEmail: off }, socialProviders: {}, plugins, account };
    expect(otherWaysIn(only)).toEqual([]);
    expect(otherWaysIn({ ...only, user: {} })).toEqual(["changeEmail"]);
    const more = { ...plugins, magicLink: { enabled: true } };
    expect(otherWaysIn({ ...only, plugins: more })).toEqual(["magicLink"]);
    const linking = { accountLinking: { enabled: true, allowDifferentEmails: true } };
    expect(otherWaysIn({ ...only, account: linking })).toEqual(["allowDifferentEmails"]);
  });

  it("R9324011 a backend asks only addresses that answer with no sign-in, and Access opens none for it", () => {
    // Amplify's backend carries no Access identity, so an address Access guards would send it to a sign-in page.
    const { access } = JSON.parse(read("infra/cloudflare.json")) as { access: { applications: { domain: string }[] } };
    const guarded = new Set(access.applications.map(({ domain }) => domain.split("/")[0]));
    expect(guarded).toContain(new URL(PAGES["staging"] ?? "").host);
    const asked = Object.values(config.env)
      .flatMap(({ backend }) => backend?.auth.plugins.genericOAuth?.providers ?? [])
      .map((provider) => new URL(String(provider["userInfoUrl"] ?? provider["discoveryUrl"])));
    expect(asked.length).toBeGreaterThan(0);
    for (const { host } of asked) expect(guarded).not.toContain(host);
    expect(access.applications.map(({ domain }) => domain).filter((domain) => domain.endsWith(ROBLOX_PROFILE_PATH))).toEqual([]);
  });
});
