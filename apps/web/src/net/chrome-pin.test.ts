// @vitest-environment node
// e2e/support/chrome-pin.ts: the Chrome for Testing pin retries its fetches, and a pin that cannot be set up stops
// the run instead of keeping the broken Chrome (#5178), and it replaces Chrome 159 as it does 158 (box-ci-1's image).

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const PIN = join(HERE, "../../../../e2e/support/chrome-pin.ts");

interface Browser {
  name: string;
  family: string;
  channel: string;
  displayName: string;
  version: string;
  majorVersion: number;
  path: string;
  isHeaded: boolean;
  isHeadless: boolean;
}

interface PinModule {
  PINNED_CHROME_MILESTONE: string;
  BROKEN_CHROME_MAJORS: readonly number[];
  CFT_ATTEMPTS: number;
  CFT_RETRY_DELAY_MS: number;
  pinChrome: (browsers: Browser[], repoRoot: string, env?: Record<string, string>) => Promise<Browser[]>;
}

/** Google Chrome of the given major, as Cypress finds it on the runner. */
function googleChrome(version: string): Browser {
  return {
    name: "chrome",
    family: "chromium",
    channel: "stable",
    displayName: "Chrome",
    version,
    majorVersion: Number.parseInt(version, 10),
    path: "/usr/bin/google-chrome",
    isHeaded: true,
    isHeadless: false,
  };
}

/** A Chrome of a major the pin replaces. */
const BROKEN = googleChrome("158.0.8127.36");

/** The Chrome the private copy's runner box-ci-1 ships, on which every e2e spec failed at its start. */
const CHROME_159 = googleChrome("159.0.8164.2");

/** The build the stubbed index lists for the pinned milestone. */
const PINNED_VERSION = "154.0.8037.92";

/** The environment of a CI run, which wants the pin. */
const ON_CI = { CI: "true" };

describe.runIf(process.platform === "linux" && process.arch === "x64")("chrome-pin", () => {
  let pin: PinModule;
  let root: string;
  let binary: string;

  beforeAll(async () => {
    pin = (await import(pathToFileURL(PIN).href)) as PinModule;
  });

  beforeEach(() => {
    vi.useFakeTimers();
    root = mkdtempSync(join(tmpdir(), "jackioh-chrome-pin-"));
    // The build already unpacked, so only the index is fetched.
    binary = join(root, ".cache", "chrome-for-testing", PINNED_VERSION, "chrome-linux64", "chrome");
    mkdirSync(dirname(binary), { recursive: true });
    writeFileSync(binary, "");
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    rmSync(root, { recursive: true, force: true });
  });

  function index(): Response {
    return new Response(
      JSON.stringify({
        milestones: {
          [pin.PINNED_CHROME_MILESTONE]: {
            version: PINNED_VERSION,
            downloads: { chrome: [{ platform: "linux64", url: "https://example.invalid/chrome-linux64.zip" }] },
          },
        },
      }),
    );
  }

  it("#5178 a fetch that fails once is tried again, and the run gets Chrome for Testing", async () => {
    const fetchMock = vi.fn().mockRejectedValueOnce(new TypeError("fetch failed")).mockResolvedValueOnce(index());
    vi.stubGlobal("fetch", fetchMock);
    const pinned = pin.pinChrome([BROKEN], root, ON_CI);
    await vi.advanceTimersByTimeAsync(pin.CFT_RETRY_DELAY_MS);
    const browsers = await pinned;
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(browsers).toHaveLength(1);
    expect(browsers[0]?.path).toBe(binary);
    expect(browsers[0]?.displayName).toBe("Chrome for Testing");
    expect(browsers[0]?.majorVersion).toBe(Number(pin.PINNED_CHROME_MILESTONE));
  });

  it("Chrome 159 is replaced by Chrome for Testing, as 158 is", async () => {
    expect(pin.BROKEN_CHROME_MAJORS).toContain(158);
    expect(pin.BROKEN_CHROME_MAJORS).toContain(159);
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(index()));
    const browsers = await pin.pinChrome([CHROME_159], root, ON_CI);
    expect(browsers).toHaveLength(1);
    expect(browsers[0]?.name).toBe("chrome");
    expect(browsers[0]?.path).toBe(binary);
    expect(browsers[0]?.majorVersion).toBe(Number(pin.PINNED_CHROME_MILESTONE));
  });

  it("a Chrome of a major not listed is left as Cypress found it", async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);
    const good = googleChrome("157.0.8100.1");
    expect(pin.BROKEN_CHROME_MAJORS).not.toContain(good.majorVersion);
    expect(await pin.pinChrome([good], root, ON_CI)).toEqual([good]);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("#5178 a pin that cannot be set up stops the run with the reason, rather than keep the broken Chrome", async () => {
    const fetchMock = vi.fn().mockRejectedValue(new TypeError("fetch failed"));
    vi.stubGlobal("fetch", fetchMock);
    const settled = expect(pin.pinChrome([BROKEN], root, ON_CI)).rejects.toThrow(
      `Chrome for Testing ${pin.PINNED_CHROME_MILESTONE} could not be set up`,
    );
    await vi.advanceTimersByTimeAsync(pin.CFT_RETRY_DELAY_MS * (pin.CFT_ATTEMPTS - 1));
    await settled;
    expect(fetchMock).toHaveBeenCalledTimes(pin.CFT_ATTEMPTS);
  });
});
