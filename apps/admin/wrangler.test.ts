// @vitest-environment node
// Holds apps/admin/wrangler.jsonc to what the dashboard's deploy expects of it, in both environments.

import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import { AWAKE_PATH, FORWARDED } from "./worker/routes.ts";

const ADMIN = dirname(fileURLToPath(import.meta.url));
const ROOT = join(ADMIN, "../..");

interface WorkerConfig {
  name: string;
  main?: string;
  workers_dev: boolean;
  preview_urls: boolean;
  observability: { enabled: boolean };
  assets: { directory: string; not_found_handling: string; run_worker_first: string[] };
  services: { binding: string; service: string; entrypoint?: string }[];
  routes?: unknown;
  route?: unknown;
  vars?: unknown;
}

const config = JSON5.parse(readFileSync(join(ADMIN, "wrangler.jsonc"), "utf8")) as WorkerConfig & {
  env: Record<string, WorkerConfig>;
};

/** The site's own Workers, by environment (the repository's wrangler.jsonc). */
const site = JSON5.parse(readFileSync(join(ROOT, "wrangler.jsonc"), "utf8")) as { name: string; env: { staging: { name: string } } };

/** What Cloudflare should hold for the zone (#8591): each Worker's custom domain and the Access application on it. */
const cloudflare = JSON.parse(readFileSync(join(ROOT, "infra/cloudflare.json"), "utf8")) as {
  workers_custom_domains: { domains: { hostname: string; service: string }[] };
  access: { applications: { domain: string }[] };
};

const ENVIRONMENTS = [
  { label: "production", worker: config, name: "jackioh-admin", siteWorker: site.name },
  { label: "staging", worker: config.env.staging, name: "jackioh-admin-staging", siteWorker: site.env.staging.name },
] as const;

describe("apps/admin/wrangler.jsonc", () => {
  it("runs the Worker in worker/index.ts, and names no environment but staging", () => {
    expect(config.main).toBe("./worker/index.ts");
    expect(existsSync(join(ADMIN, config.main ?? ""))).toBe(true);
    expect(Object.keys(config.env)).toEqual(["staging"]);
  });

  it("#6022: the site's Worker exports the Admin entrypoint SITE binds, and answers the same awake path", () => {
    const edge = (file: string): string => readFileSync(join(ROOT, "apps/edge/src", file), "utf8");
    expect(edge("index.ts")).toMatch(/^export class Admin extends WorkerEntrypoint<Env> \{$/mu);
    expect(edge("routing.ts")).toContain(`export const AWAKE_PATH = "${AWAKE_PATH}";`);
  });

  it("binds production to jackioh and staging to jackioh-staging, the site's own Workers", () => {
    expect(site.name).toBe("jackioh");
    expect(site.env.staging.name).toBe("jackioh-staging");
  });
});

describe.each(ENVIRONMENTS)("apps/admin/wrangler.jsonc, $label", ({ worker, name, siteWorker }) => {
  it("is its own Worker", () => {
    expect(worker?.name).toBe(name);
  });

  it("has no workers.dev or preview address, which would be a way around Access", () => {
    expect(worker?.workers_dev).toBe(false);
    expect(worker?.preview_urls).toBe(false);
  });

  it("names no route or custom domain: infra/cloudflare.json owns the hostname and its Access application", () => {
    expect(worker).not.toHaveProperty("routes");
    expect(worker).not.toHaveProperty("route");
    const domains = cloudflare.workers_custom_domains.domains.filter((domain) => domain.service === name);
    expect(domains).toHaveLength(1);
    const hostname = domains[0]?.hostname;
    expect(cloudflare.access.applications.filter((app) => app.domain === hostname)).toHaveLength(1);
  });

  it("holds no settings: the server's are the site's Worker's", () => {
    expect(worker).not.toHaveProperty("vars");
  });

  it("logs to Workers observability", () => {
    expect(worker?.observability).toEqual({ enabled: true });
  });

  it("serves the dashboard's build as a single-page app and runs the Worker for /api/* alone", () => {
    expect(worker?.assets).toEqual({
      directory: "./dist",
      not_found_handling: "single-page-application",
      run_worker_first: ["/api/*"],
    });
  });

  it("binds SITE to its environment's site Worker's Admin entrypoint (#6022), and nothing else", () => {
    expect(worker?.services).toEqual([{ binding: "SITE", service: siteWorker, entrypoint: "Admin" }]);
  });

  it("runs the Worker for every path it hands on", () => {
    const prefixes = (worker?.assets.run_worker_first ?? []).map((pattern) => pattern.replace(/\*$/u, ""));
    for (const route of FORWARDED) {
      const path = "prefix" in route ? route.prefix : route.path;
      expect(
        prefixes.some((prefix) => path.startsWith(prefix)),
        path,
      ).toBe(true);
    }
  });
});
