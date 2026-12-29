// The Chrome the Cypress run launches as `chrome` when the one Cypress found is a known-broken major. Node-side only:
// cypress.config.ts's setupNodeEvents calls `pinChrome`.
//
// Cypress 16 intercepts every request over the DevTools protocol (`Fetch.enable`). Chrome 155 made a reused request
// id fatal (Chromium CL 8359730), now and then killing the network service, fixed in 156 (CL 8411428,
// crbug.com/559770861). Chrome 158, on the runner image from 2026-11-25, fails every spec at its start under Cypress
// 16.1.0 with "* is not a valid URL" (#4952: runs 45682322780, 45698691753, 45694220631, 45691516527), and so did
// Chrome 159, which the private copy's runner box-ci-1 got when its image was rebuilt (JackiOh-Official runs
// 49260842448, 49383712873 and 49427522259: every e2e shard on box-ci-1 failed, every one on pc-ci-1 passed), until
// the smoke specs passed on it under Cypress 16.6.0 with the pin off, when it left the list. So on CI (or
// with E2E_CHROME_PIN=1) such an entry is replaced, keeping its name, by Chrome for Testing PINNED_CHROME_MILESTONE
// cached in .cache/, each fetch tried CFT_ATTEMPTS times; a pin that cannot be set up stops the run (#5178). Remove
// 158 from BROKEN_CHROME_MAJORS once e2e/package.json's Cypress runs the smoke specs on it; the file goes
// with the last.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The Google Chrome major that breaks under Cypress: 158 refuses one of its DevTools calls at every spec's start
 * ("* is not a valid URL"). (155's network service used to die under its DevTools interception, fixed in 156, and
 * left the list now the runners ship 156 and later; 159 refused the same DevTools call until the smoke specs passed
 * on it under Cypress 16.6.0 with the pin off, and left the list.)
 */
export const BROKEN_CHROME_MAJORS: readonly number[] = [158];

/** The Chrome for Testing milestone launched in their place: the last major this suite passed on. */
export const PINNED_CHROME_MILESTONE = "154";

/** Chrome for Testing's index of the newest build of every milestone, with its downloads. */
const CFT_MILESTONES_URL =
  "https://googlechromelabs.github.io/chrome-for-testing/latest-versions-per-milestone-with-downloads.json";

/**
 * How many times the pin fetches the milestone index, and then the browser's archive, before it gives up (#5178):
 * with a single try, one failed fetch left a whole run on the broken Chrome, and every spec of it failed.
 */
export const CFT_ATTEMPTS = 3;

/** The wait between two attempts. */
export const CFT_RETRY_DELAY_MS = 5_000;

/**
 * One attempt's bound, the body's download included: the archive (about 150 MB) arrives in seconds on a CI runner,
 * and CFT_ATTEMPTS timed-out attempts at each of the two fetches still leave a smoke shard (10 minutes) its specs.
 */
export const CFT_ATTEMPT_TIMEOUT_MS = 30_000;

/** The download for Linux x64, which is what CI runs, and the binary inside its archive. */
const CFT_PLATFORM = "linux64";
const CFT_BINARY = join("chrome-linux64", "chrome");

type Build = { version: string; url: string };

type MilestoneIndex = {
  milestones?: Record<string, { version?: unknown; downloads?: { chrome?: { platform?: unknown; url?: unknown }[] } }>;
};

function majorOf(browser: Cypress.Browser): number {
  return Number.parseInt(String(browser.majorVersion), 10);
}

/** E2E_CHROME_PIN=1 pins anywhere, 0 never; unset, only on CI, which GitHub marks with CI=true. */
function pinWanted(env: NodeJS.ProcessEnv): boolean {
  if (env.E2E_CHROME_PIN === "1") return true;
  if (env.E2E_CHROME_PIN === "0") return false;
  return env.CI === "true" || env.CI === "1";
}

/** A wait on the global timer, so a test's fake clock moves it (#1490). */
function pause(ms: number): Promise<void> {
  return new Promise((done) => {
    setTimeout(done, ms);
  });
}

/**
 * `attempt` until it resolves, at most CFT_ATTEMPTS times, CFT_RETRY_DELAY_MS apart, each attempt aborted after
 * CFT_ATTEMPT_TIMEOUT_MS. The last failure is thrown, naming `what`.
 */
async function retrying<T>(what: string, attempt: (signal: AbortSignal) => Promise<T>): Promise<T> {
  let last: unknown;
  for (let tried = 1; tried <= CFT_ATTEMPTS; tried += 1) {
    try {
      return await attempt(AbortSignal.timeout(CFT_ATTEMPT_TIMEOUT_MS));
    } catch (cause) {
      last = cause;
      if (tried < CFT_ATTEMPTS) await pause(CFT_RETRY_DELAY_MS);
    }
  }
  const reason = last instanceof Error ? last.message : String(last);
  throw new Error(`${what}: ${String(CFT_ATTEMPTS)} attempts failed, the last with ${reason}`, { cause: last });
}

async function pinnedBuild(): Promise<Build> {
  const index = await retrying(CFT_MILESTONES_URL, async (signal) => {
    const response = await fetch(CFT_MILESTONES_URL, { signal });
    if (!response.ok) throw new Error(`${CFT_MILESTONES_URL} answered ${String(response.status)}`);
    return (await response.json()) as MilestoneIndex;
  });
  const milestone = index.milestones?.[PINNED_CHROME_MILESTONE];
  const download = milestone?.downloads?.chrome?.find((entry) => entry.platform === CFT_PLATFORM);
  if (typeof milestone?.version !== "string" || typeof download?.url !== "string") {
    throw new Error(`the index lists no ${CFT_PLATFORM} build for milestone ${PINNED_CHROME_MILESTONE}`);
  }
  return { version: milestone.version, url: download.url };
}

/** The binary of `build`, downloaded and unpacked into `cacheDir` the first time it is asked for. */
async function installed(build: Build, cacheDir: string): Promise<string> {
  const home = join(cacheDir, build.version);
  const binary = join(home, CFT_BINARY);
  if (existsSync(binary)) return binary;
  mkdirSync(cacheDir, { recursive: true });
  // Unpacked beside its place and renamed into it, so a run stopped halfway, or a second run on the
  // same machine, never finds half a browser.
  const scratch = mkdtempSync(join(cacheDir, `.${build.version}-`));
  try {
    const bytes = await retrying(build.url, async (signal) => {
      const response = await fetch(build.url, { signal });
      if (!response.ok) throw new Error(`${build.url} answered ${String(response.status)}`);
      return Buffer.from(await response.arrayBuffer());
    });
    const archive = join(scratch, "chrome.zip");
    writeFileSync(archive, bytes);
    const unpacked = join(scratch, "unpacked");
    execFileSync("unzip", ["-q", archive, "-d", unpacked]);
    try {
      renameSync(unpacked, home);
    } catch (cause) {
      // Another run on this machine got there first.
      if (!existsSync(binary)) throw cause;
    }
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  return binary;
}

/**
 * `browsers` as Cypress found them, with a Google Chrome of a broken major pointed at Chrome for
 * Testing PINNED_CHROME_MILESTONE (unpacked under `repoRoot`/.cache) when the run wants the pin.
 */
export async function pinChrome(
  browsers: readonly Cypress.Browser[],
  repoRoot: string,
  env: NodeJS.ProcessEnv = process.env,
): Promise<Cypress.Browser[]> {
  const broken = browsers.filter((browser) => browser.name === "chrome" && BROKEN_CHROME_MAJORS.includes(majorOf(browser)));
  if (broken.length === 0) return [...browsers];
  const found = broken.map((browser) => browser.version).join(", ");
  if (!pinWanted(env)) {
    console.warn(
      `[e2e] Chrome ${found} breaks under Cypress (support/chrome-pin.ts); ` +
        `E2E_CHROME_PIN=1 runs Chrome for Testing ${PINNED_CHROME_MILESTONE} as \`chrome\` instead.`,
    );
    return [...browsers];
  }
  if (process.platform !== "linux" || process.arch !== "x64") {
    console.warn(`[e2e] Chrome for Testing is pinned for Linux x64 only; keeping Chrome ${found}.`);
    return [...browsers];
  }
  try {
    const build = await pinnedBuild();
    const path = await installed(build, join(repoRoot, ".cache", "chrome-for-testing"));
    console.log(`[e2e] Chrome ${found} is a broken major (support/chrome-pin.ts); \`chrome\` is Chrome for Testing ${build.version}, ${path}.`);
    return browsers.map((browser) =>
      broken.includes(browser)
        ? { ...browser, displayName: "Chrome for Testing", version: build.version, majorVersion: Number.parseInt(build.version, 10), path }
        : browser,
    );
  } catch (cause) {
    // #5178: the broken Chrome fails every spec, so the run stops here, saying why, rather than run them all on it.
    const reason = cause instanceof Error ? cause.message : String(cause);
    throw new Error(
      `[e2e] Chrome ${found} breaks under Cypress (support/chrome-pin.ts), and Chrome for Testing ${PINNED_CHROME_MILESTONE} could not be set up: ${reason}`,
      { cause },
    );
  }
}
