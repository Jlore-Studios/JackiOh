// Refuses a production or staging web build that cannot sign in or reach the server, before it is deployed.
//
//   node apps/web/scripts/check-production-bundle.mjs [--staging] [dist]      (dist defaults to apps/web/dist)
//
// The client reads four public settings at BUILD time (apps/web/.env.example): a bundle built
// without the two Supabase ones answers every sign-in with "Sign-in isn't available on this site right
// now" (src/net/auth.ts), and one built without the two server ones calls localhost:8787. Nothing at
// run time can repair either, so promote-production.yml runs this between the build and the deploy,
// and deploy-staging.yml runs it with --staging.
//
// It resolves the settings exactly as the build did: `build`'s with Vite's own loadEnv over apps/web
// (apps/web/.env.production, overridden by any VITE_ variable in the environment); `build:staging`'s
// (--staging) the same, with apps/web/.env.staging's values over the file's, read with the parser
// Node's --env-file uses, and any VITE_ variable the environment already held over both. It requires
// each one, and requires each value to appear in the bundle's JavaScript. It also requires the files
// Cloudflare serves from the assets root (wrangler.jsonc, public/_redirects and _headers), and the
// CSP the build wrote into _headers to let the page reach Supabase and the server's sockets. A VITE_
// variable in the environment that differs from the committed file's is refused too: one held
// staging's publishable key, so production's pages could not sign in (2026-11-04).
// #3127, R3127000: 404.html, which Cloudflare serves with a 404 status, is the client's own page: it must
// load index.html's entry script, ask not to be indexed and name no canonical address. #3183: and no file
// may come near Cloudflare Workers' cap on one asset, nor ship the engine uncompressed (check-assets.mjs).
// And no JavaScript file may hold what only a development build carries (DEV_ONLY): the Cypress handles on
// `window` (`__jackioh`, BUILD M5-T3) and the e2e suite's storage keys (`jackioh.e2e.session`, R632), each
// behind `import.meta.env.MODE !== "production"`, which Vite folds away in this build.
//
// Exits 1, listing every problem, when anything is missing or present that must not be.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseEnv } from "node:util";

import { loadEnv } from "vite";

import { assetProblems } from "./check-assets.mjs";

const WEB = fileURLToPath(new URL("..", import.meta.url));
const args = process.argv.slice(2);
const staging = args.includes("--staging");
const dist = args.find((arg) => !arg.startsWith("--")) ?? join(WEB, "dist");
const file = staging ? ".env.staging" : ".env.production";

const AMPLIFY = ["VITE_AMPLIFY_BACKEND_URL", "VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY"];
const SERVED = ["index.html", "404.html", "_redirects", "_headers", "sitemap.xml", "almanac/index.html"];
/** The module script Vite's build puts in index.html: the client's entry. */
const ENTRY = /<script\b[^>]*\btype="module"[^>]*\bsrc="([^"]+)"/u;
/**
 * What only a development build's JavaScript holds: `__jackioh` starts every Cypress handle on `window`
 * (`__jackiohPractice`, `__jackiohE2E`, …) and `jackioh.e2e.` every e2e storage key. A plain `vite build` held
 * neither on 2026-12-15.
 */
const DEV_ONLY = ["__jackioh", "jackioh.e2e."];

const preset = Object.fromEntries(Object.entries(process.env).filter(([name]) => name.startsWith("VITE_")));
const env = {
  ...loadEnv("production", WEB, "VITE_"),
  ...(staging ? parseEnv(readFileSync(join(WEB, file), "utf8")) : {}),
  ...preset,
};
const problems = [];
/** R9324005: the sign-in service the build uses: Amplify's once either of its settings is there, which then needs both. */
const SIGN_IN = AMPLIFY.some((name) => (env[name] ?? "") !== "") ? AMPLIFY : ["VITE_SUPABASE_URL", "VITE_SUPABASE_PUBLISHABLE_KEY"];
const REQUIRED = [...SIGN_IN, "VITE_SERVER_HTTP_URL", "VITE_SERVER_WS_URL"];

// The committed file's own values, which an override in the build's environment must not contradict.
const committed = parseEnv(readFileSync(join(WEB, file), "utf8"));
for (const [name, value] of Object.entries(preset)) {
  if (committed[name] !== undefined && committed[name] !== value) {
    problems.push(
      `${name} in the build's environment differs from apps/web/${file}'s: remove the override, or change the file`,
    );
  }
}

for (const served of SERVED) {
  if (!existsSync(join(dist, served))) problems.push(`${served} is missing from ${dist}`);
}

// R3127000: static-pages.ts writes 404.html from index.html; a 404 that lost the entry script, or that
// crawlers may index or that names a canonical address, is not that page. A missing file is reported above.
const page = (name) => (existsSync(join(dist, name)) ? readFileSync(join(dist, name), "utf8") : "");
const entry = ENTRY.exec(page("index.html"))?.[1];
const notFound = page("404.html");
if (entry === undefined) {
  if (existsSync(join(dist, "index.html"))) problems.push("index.html loads no module script");
} else if (notFound !== "" && !notFound.includes(`src="${entry}"`)) {
  problems.push(`404.html does not load the client's entry script (${entry})`);
}
if (notFound !== "" && !notFound.includes('<meta name="robots" content="noindex" />')) problems.push("404.html is not noindex");
if (/rel="canonical"/u.test(notFound)) problems.push("404.html names a canonical address");

const assets = join(dist, "assets");
const scripts = existsSync(assets) ? readdirSync(assets).filter((name) => name.endsWith(".js")) : [];
if (scripts.length === 0) problems.push(`no JavaScript in ${assets}`);
const sources = scripts.map((name) => ({ name, text: readFileSync(join(assets, name), "utf8") }));
const bundle = sources.map(({ text }) => text).join("\n");

for (const name of REQUIRED) {
  const value = env[name];
  if (value === undefined || value.length === 0) {
    problems.push(`${name} is not set: add it to apps/web/${file} (it is public) or to the build's environment`);
  } else if (!bundle.includes(value)) {
    problems.push(`${name} is set but its value is not in the bundle: the build did not read it`);
  }
}

// A development handle or e2e key in a bundle means a MODE test no longer folds away.
for (const marker of DEV_ONLY) {
  const holders = sources.filter(({ text }) => text.includes(marker)).map(({ name }) => name).sort();
  if (holders.length > 0) {
    problems.push(`${marker} is in ${holders.join(", ")}: only a development build may carry it`);
  }
}

// static-pages.ts fills the CSP's connect-src in for the build; a page it does not allow to reach
// its sign-in service or the sockets cannot sign in or play.
const headers = existsSync(join(dist, "_headers")) ? readFileSync(join(dist, "_headers"), "utf8") : "";
const connect = (/connect-src ([^;]+)/u.exec(headers)?.[1] ?? "").split(" ");
for (const name of [SIGN_IN[0], "VITE_SERVER_WS_URL"]) {
  const value = env[name];
  if (headers === "" || value === undefined || value.length === 0) continue;
  const origin = new URL(value).origin;
  if (!connect.includes(origin)) problems.push(`_headers' connect-src does not allow ${origin} (${name})`);
}
const left = /%[A-Z][A-Z0-9_]*%/u.exec(headers)?.[0];
if (left !== undefined) problems.push(`_headers still holds ${left}, which the build did not fill`);

// #3183: what `wrangler deploy` would refuse (a file over Workers' cap on one asset), or an uncompressed module.
if (existsSync(dist)) problems.push(...assetProblems(dist));

if (problems.length > 0) {
  console.error(`check-production-bundle: this build must not be deployed (${problems.length} problem(s)):`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log(
  `check-production-bundle: ${dist} carries all ${REQUIRED.length} settings of apps/web/${file}, the ${SERVED.length} served files and a CSP that reaches them, and no development handle`,
);
