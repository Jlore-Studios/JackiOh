// Fills public/_headers' CSP `connect-src` with the build's own Supabase project (production's and
// staging's differ; a development build names none).

import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import type { Plugin } from "vite";

export const HEADERS_FILE = "_headers";

export const CONNECT_SRC_PLACEHOLDER = "%CONNECT_SRC%";

const PLACEHOLDER = /%[A-Z][A-Z0-9_]*%/u;

/** 'self' (the Worker's `/api/*`) and the origin of `VITE_SUPABASE_URL`, which src/auth.ts signs in against. */
export function connectSources(supabaseUrl: string | undefined): string {
  const sources = ["'self'"];
  if (supabaseUrl !== undefined && supabaseUrl.length > 0) sources.push(new URL(supabaseUrl).origin);
  return sources.join(" ");
}

/** Throws on a template without the placeholder, or one left unfilled. */
export function filledHeaders(template: string, supabaseUrl: string | undefined): string {
  if (!template.includes(CONNECT_SRC_PLACEHOLDER)) {
    throw new Error(`headers.ts: ${HEADERS_FILE} does not spell ${CONNECT_SRC_PLACEHOLDER}`);
  }
  const filled = template.replaceAll(CONNECT_SRC_PLACEHOLDER, connectSources(supabaseUrl));
  const left = PLACEHOLDER.exec(filled)?.[0];
  if (left !== undefined) throw new Error(`headers.ts: ${HEADERS_FILE} still holds ${left}, which nothing fills`);
  return filled;
}

export function securityHeaders(): Plugin {
  let outDir = "";
  let supabaseUrl: string | undefined;
  return {
    name: "jackioh-admin:security-headers",
    apply: "build",
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
      // Vite's loadEnv: the process's variable (staging's, via `build:staging`) wins over `.env.production`'s.
      const configured: unknown = config.env.VITE_SUPABASE_URL;
      supabaseUrl = typeof configured === "string" ? configured : undefined;
    },
    writeBundle() {
      const file = join(outDir, HEADERS_FILE);
      writeFileSync(file, filledHeaders(readFileSync(file, "utf8"), supabaseUrl));
    },
  };
}
