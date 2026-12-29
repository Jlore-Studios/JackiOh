// @vitest-environment node
// e2e/support/stallWatch.ts: a spec whose page never returns has its renderers killed, so it fails by name and
// the shard goes on (#9791, super run 52215491811; #9845 wires the e2e run to the same watch). The browser is a stub
// here; the limits are the module's own.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, beforeAll, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const E2E = join(HERE, "../../../../e2e");

type Handler = (...args: unknown[]) => unknown;

interface Watch {
  STALL_FLOOR_MS: number;
  STALL_WEIGHT_FACTOR: number;
  STALL_SAMPLE_MS: number;
  STALL_ASK_TIMEOUT_MS: number;
  STALL_MARK: string;
  STALL_WHERE: string;
  stallLimitMs: (spec: string, weight?: (name: string) => number) => number;
  watchForStalls: (on: (event: string, handler: Handler) => void, weight?: (name: string) => number) => void;
}

interface Shards {
  componentWeight: (spec: string) => number;
  specWeight: (spec: string) => number;
}

const LIGHT = "cypress/component/dungeon-tiles.cy.tsx";
const HEAVY = "card-diorama.cy.tsx";
/** The heaviest e2e spec by WEIGHTS (214 s when #9845 landed). */
const E2E_HEAVY = "36-meditative-play-through.cy.ts";
const PAGE_PID = 4242;
const PORT = "36181";
/** CPU seconds the stub's page has used at the first reading and at the second. */
const CPU_FIRST = 4;
const CPU_THEN = 4.06;

const BROWSER_URL = `ws://127.0.0.1:${PORT}/devtools/browser/x`;
const PAGE_URL = `ws://127.0.0.1:${PORT}/devtools/page/y`;
const STANDS = 'in "a test" at cy.click (visible)';

/** The browser's DevTools socket: it lists a page and a GPU process, unless `silent`. Its page's says where it stands, unless `pageSilent`. */
class BrowserSocket {
  static silent = false;
  static pageSilent = false;
  static asked = 0;
  onopen: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onmessage: ((message: { data: string }) => void) | null = null;
  readonly url: string;

  constructor(url: string) {
    this.url = url;
    queueMicrotask(() => this.onopen?.());
  }

  send(): void {
    if (this.url === PAGE_URL) {
      if (BrowserSocket.pageSilent) return;
      queueMicrotask(() => this.onmessage?.({ data: JSON.stringify({ id: 1, result: { result: { value: STANDS } } }) }));
      return;
    }
    if (BrowserSocket.silent) return;
    const cpuTime = BrowserSocket.asked === 0 ? CPU_FIRST : CPU_THEN;
    BrowserSocket.asked += 1;
    const processInfo = [
      { type: "renderer", id: PAGE_PID, cpuTime },
      { type: "GPU", id: PAGE_PID + 1, cpuTime },
    ];
    queueMicrotask(() => this.onmessage?.({ data: JSON.stringify({ id: 1, result: { processInfo } }) }));
  }

  close(): void {}
}

describe("the component specs' stall watch", () => {
  let watch: Watch;
  let shards: Shards;
  let kill: MockInstance<typeof process.kill>;
  let log: MockInstance<typeof console.log>;
  let fire: (event: string, ...args: unknown[]) => void;

  beforeAll(async () => {
    watch = (await import(pathToFileURL(join(E2E, "support/stallWatch.ts")).href)) as Watch;
    shards = (await import(pathToFileURL(join(E2E, "scripts/shard-specs.mjs")).href)) as Shards;
  });

  beforeEach(() => {
    vi.useFakeTimers();
    BrowserSocket.silent = false;
    BrowserSocket.pageSilent = false;
    BrowserSocket.asked = 0;
    vi.stubGlobal("WebSocket", BrowserSocket);
    vi.stubGlobal("fetch", async (url: string) =>
      Response.json(url.endsWith("/json/list") ? [{ type: "page", webSocketDebuggerUrl: PAGE_URL }, { type: "iframe" }] : { webSocketDebuggerUrl: BROWSER_URL }),
    );
    kill = vi.spyOn(process, "kill").mockReturnValue(true);
    log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    const handlers = new Map<string, Handler>();
    watch.watchForStalls((event, handler) => {
      handlers.set(event, handler);
    });
    fire = (event, ...args) => {
      handlers.get(event)?.(...args);
    };
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  const launch = (args: string[] = [`--remote-debugging-port=${PORT}`]): void => {
    fire("before:browser:launch", { name: "chrome" }, { args });
  };
  /** Longer than both readings and the wait between them. */
  const asking = (): number => watch.STALL_SAMPLE_MS + watch.STALL_ASK_TIMEOUT_MS;
  const printed = (): string => log.mock.calls.map(([line]) => String(line)).join("\n");

  it("#9791 a spec past its limit has its renderers killed and is named", async () => {
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS - 1);
    expect(kill).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1 + asking());
    expect(kill.mock.calls).toEqual([[PAGE_PID, "SIGKILL"]]);
    expect(printed().startsWith(`${watch.STALL_MARK} dungeon-tiles.cy.tsx did not end within`)).toBe(true);
    expect(printed()).toContain(`renderer ${String(PAGE_PID)} used 0.06 s`);
  });

  it("#10097 a stalled page says where it stands before it is killed", async () => {
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS + asking());
    // scripts/failures.py shows the last lines before the crash: the mark's, then this one.
    expect(printed().split("\n")[1]).toBe(`${watch.STALL_WHERE} a page that answers, ${STANDS}`);
    expect(kill).toHaveBeenCalledTimes(1);
  });

  it("#10097 a page that does not answer is killed all the same", async () => {
    BrowserSocket.pageSilent = true;
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS + asking() + watch.STALL_ASK_TIMEOUT_MS);
    expect(printed()).toContain(`${watch.STALL_WHERE} a page that does not answer`);
    expect(kill.mock.calls).toEqual([[PAGE_PID, "SIGKILL"]]);
  });

  it("#9791 a spec that ends in time is left alone", async () => {
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS - 1);
    fire("after:spec");
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS + asking());
    expect(kill).not.toHaveBeenCalled();
    expect(printed()).toBe("");
  });

  it("#9791 a spec that ends while the browser is asked spares the next spec's page", async () => {
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS + watch.STALL_SAMPLE_MS / 2);
    fire("after:spec");
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(asking());
    expect(BrowserSocket.asked, "the browser was being asked").toBeGreaterThan(0);
    expect(kill).not.toHaveBeenCalled();
  });

  it("#9791 a heavy spec's limit follows its weight, and a light one's is the floor", async () => {
    const heavyMs = watch.STALL_WEIGHT_FACTOR * shards.componentWeight(HEAVY) * 1_000;
    expect(heavyMs).toBeGreaterThan(watch.STALL_FLOOR_MS);
    launch();
    fire("before:spec", { relative: `cypress/component/${HEAVY}` });
    await vi.advanceTimersByTimeAsync(heavyMs - 1);
    expect(BrowserSocket.asked).toBe(0);
    await vi.advanceTimersByTimeAsync(1 + asking());
    expect(kill).toHaveBeenCalledTimes(1);
  });

  it("#9845 unlisted e2e spec gets the floor", () => {
    expect(shards.specWeight("99-never-added.cy.ts")).toBeLessThanOrEqual(watch.STALL_FLOOR_MS / watch.STALL_WEIGHT_FACTOR / 1_000);
    expect(watch.stallLimitMs("cypress/e2e/99-never-added.cy.ts", shards.specWeight)).toBe(watch.STALL_FLOOR_MS);
    expect(watch.stallLimitMs("99-never-added.cy.ts", shards.specWeight)).toBe(watch.STALL_FLOOR_MS);
  });

  it("#9845 heaviest e2e spec gets twice its measured weight", () => {
    const heavyMs = watch.STALL_WEIGHT_FACTOR * shards.specWeight(E2E_HEAVY) * 1_000;
    expect(heavyMs).toBeGreaterThan(watch.STALL_FLOOR_MS);
    expect(watch.stallLimitMs(`cypress/e2e/${E2E_HEAVY}`, shards.specWeight)).toBe(heavyMs);
  });

  it("#9791 a browser that cannot be asked is reported and nothing is killed", async () => {
    launch([]);
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS);
    expect(printed()).toContain("could not be killed: the browser has no DevTools port");
    fire("after:spec");

    BrowserSocket.silent = true;
    launch();
    fire("before:spec", { relative: LIGHT });
    await vi.advanceTimersByTimeAsync(watch.STALL_FLOOR_MS + asking());
    expect(printed()).toContain("could not be killed: the browser did not answer");
    expect(kill).not.toHaveBeenCalled();
  });
});
