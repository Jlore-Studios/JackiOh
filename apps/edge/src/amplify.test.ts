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

interface Auth {
  trustedOrigins: string[];
  emailAndPassword: Record<string, unknown>;
  emailVerification: Record<string, unknown>;
  account: { accountLinking: Record<string, unknown> };
  plugins: { emailOtp: Record<string, unknown>; twoFactor?: unknown; genericOAuth?: { providers: Record<string, unknown>[] } };
  socialProviders: { google: { clientId: string } };
}

const source = read("infra/amplify/amplify.jsonc");
const config = JSON5.parse(source) as {
  deploy?: unknown;
  backend?: { auth?: unknown };
  env: Record<string, { backend?: { auth: Auth } }>;
};

const PAGES: Record<string, string> = {
  production: "https://jackioh.com",
  staging: "https://staging.jackioh.com",
};

/** The sites whose backend holds a Roblox client secret. Amplify refuses a deploy that names a missing one. */
const WITH_ROBLOX = ["staging"];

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

    it(`#9324 ${name} trusts its own page and no other`, () => {
      expect(auth.trustedOrigins).toEqual([PAGES[name]]);
    });

    it(`#2629 ${name} keeps the password and address rules the server and the pages state`, () => {
      expect(auth.emailAndPassword).toEqual({
        enabled: true,
        requireEmailVerification: true,
        minPasswordLength: AUTH_PASSWORD_MIN_LENGTH,
        maxPasswordLength: AUTH_PASSWORD_MAX_LENGTH,
      });
      // A provider trusted here could join an account by an address it never confirmed.
      expect(auth.account.accountLinking).toEqual({ enabled: true });
      expect(auth.plugins.emailOtp.disableSignUp).toBe(true);
      // R9324002: Amplify's own second step would hold back a session our server never hears about.
      expect(auth.plugins.twoFactor).toBeUndefined();
    });

    it(`R9324004 ${name} asks our Worker who a Roblox player is, and never mails one at sign-up`, () => {
      expect(auth.emailVerification).toEqual({ sendOnSignUp: false, sendOnSignIn: true });
      const providers = auth.plugins.genericOAuth?.providers ?? [];
      expect(providers).toHaveLength(WITH_ROBLOX.includes(name) ? 1 : 0);
      if (providers.length === 0) return;
      expect(providers[0]).toMatchObject({
        providerId: "roblox",
        userInfoUrl: `${PAGES[name]}${ROBLOX_PROFILE_PATH}`,
        scopes: ["openid", "profile"],
      });
    });

    it(`#9324 ${name} uses the Google client its page draws the button with`, () => {
      const page = /^VITE_GOOGLE_CLIENT_ID=(.+)$/mu.exec(read(`apps/web/.env.${name}`))?.[1];
      expect(auth.socialProviders.google.clientId).toBe(page);
    });
  }

  it("#9820 staging's server-side callback paths answer with no sign-in", () => {
    // Amplify's backend fetches each staging userInfoUrl server-side during sign-in, carrying no Access
    // identity, so infra/cloudflare.json must let exactly that path through without a sign-in.
    // Cloudflare gives a policy its id when it is made: until then its application names it instead.
    interface AccessPolicy {
      id?: string;
      name: string;
      decision: string;
      include: unknown;
    }
    interface AccessApplication {
      domain: string;
      policies: string[];
    }
    const { access } = JSON.parse(read("infra/cloudflare.json")) as {
      access: { policies: AccessPolicy[]; applications: AccessApplication[] };
    };
    const providers = config.env.staging?.backend?.auth.plugins.genericOAuth?.providers ?? [];
    const urls = providers
      .map((provider) => provider["userInfoUrl"])
      .filter((value): value is string => typeof value === "string")
      .map((value) => new URL(value))
      .filter((url) => url.host === "staging.jackioh.com");
    expect(urls.length).toBeGreaterThan(0);
    for (const url of urls) {
      const domain = `${url.host}${url.pathname}`;
      const apps = access.applications.filter((app) => app.domain === domain);
      expect(apps, `infra/cloudflare.json's bypass application for ${domain}`).toHaveLength(1);
      expect(apps[0]?.policies).toHaveLength(1);
      const policies = access.policies.filter(({ id, name }) => (id ?? name) === apps[0]?.policies[0]);
      expect(policies, `the policy of ${domain}`).toHaveLength(1);
      expect(policies[0]?.decision).toBe("bypass");
      expect(policies[0]?.include).toEqual([{ everyone: {} }]);
    }
    // The Roblox answer is the single path, never a prefix of it.
    const roblox = urls.find((url) => url.pathname === ROBLOX_PROFILE_PATH);
    expect(roblox?.href).toBe(`${PAGES["staging"]}${ROBLOX_PROFILE_PATH}`);
    expect(`staging.jackioh.com${ROBLOX_PROFILE_PATH}`).toBe("staging.jackioh.com/api/auth/roblox-profile");
    expect(access.applications.map((app) => app.domain)).toContain(
      `staging.jackioh.com${ROBLOX_PROFILE_PATH}`,
    );
  });
});
