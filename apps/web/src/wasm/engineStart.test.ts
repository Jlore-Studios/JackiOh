// R9647000: when the boot starts the engine, over the real loader with its `fetch` stubbed, so what is counted is
// downloads. Each test is a new page: fresh modules, and the listeners the boot adds taken off after it.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { at } from "../test/stubServer.ts";

type Start = typeof import("./engineStart.ts");
type Fetch = (input: URL, init?: RequestInit) => Promise<Response>;

const loadSceneData = vi.fn(() => Promise.resolve());
const loadFlavourAfter = vi.fn();

let frames: FrameRequestCallback[] = [];
let idle: { run: () => void; timeout: number | undefined }[] = [];
let fetched = vi.fn<Fetch>();
let added: [EventTarget, Parameters<EventTarget["addEventListener"]>][] = [];
let readyState: DocumentReadyState = "complete";

function frame(): void {
  for (const run of frames.splice(0)) run(0);
}

function goIdle(): void {
  for (const { run } of idle.splice(0)) run();
}

const flush = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

async function boot(path: string, drawn: Promise<void> = Promise.resolve()): Promise<Start> {
  at(path);
  const start = await import("./engineStart.ts");
  start.startEngineAtBoot(drawn);
  await flush();
  return start;
}

/** The module's downloads, each by its Fetch Priority. */
function priorities(): unknown[] {
  return fetched.mock.calls.map(([, init]) => init?.priority);
}

beforeEach(() => {
  vi.resetModules();
  frames = [];
  idle = [];
  added = [];
  readyState = "complete";
  loadSceneData.mockClear();
  loadFlavourAfter.mockClear();
  // Held open, so no test needs a module to compile.
  fetched = vi.fn<Fetch>(() => new Promise<Response>(() => undefined));
  vi.stubGlobal("fetch", fetched);
  vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => frames.push(run));
  vi.stubGlobal("requestIdleCallback", (run: () => void, options?: IdleRequestOptions) => idle.push({ run, timeout: options?.timeout }));
  vi.spyOn(document, "readyState", "get").mockImplementation(() => readyState);
  const add = window.addEventListener.bind(window);
  vi.spyOn(window, "addEventListener").mockImplementation((...args: Parameters<EventTarget["addEventListener"]>) => {
    added.push([window, args]);
    add(...(args as Parameters<typeof add>));
  });
  vi.doMock("../cards/art/sceneLoader.ts", () => ({ loadSceneData }));
  vi.doMock("../cards/flavour.ts", () => ({ loadFlavourAfter }));
});

afterEach(() => {
  for (const [target, args] of added) target.removeEventListener(...args);
  document.body.innerHTML = "";
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  at("/");
});

describe("R9647000 the engine's start on /", () => {
  it.each(["/", "/zh-cn"])("R9647000 %s starts no download before it has painted and gone idle", async (path) => {
    readyState = "interactive";
    let draw: () => void = () => undefined;
    const start = await boot(path, new Promise<void>((resolve) => (draw = resolve)));

    window.dispatchEvent(new Event("load"));
    expect(frames, "nothing is drawn yet: its language is still loading").toHaveLength(0);
    draw();
    await flush();
    expect(frames, "drawn, but the page has not loaded").toHaveLength(0);
    readyState = "complete";
    window.dispatchEvent(new Event("load"));
    frame();
    expect(idle, "one frame in, the first paint is not out").toHaveLength(0);
    frame();
    expect(idle.map((ask) => ask.timeout)).toEqual([start.ENGINE_IDLE_TIMEOUT_MS]);
    expect(fetched).not.toHaveBeenCalled();
    expect(loadSceneData).not.toHaveBeenCalled();

    goIdle();
    expect(priorities()).toEqual(["low"]);
    expect(String(fetched.mock.calls[0]?.[0])).toContain("jackioh_wasm_bg.wasm.br");
    expect(loadSceneData).toHaveBeenCalledTimes(1);
  });

  it("R9647000 a browser with no requestIdleCallback waits a moment after the paint instead", async () => {
    vi.stubGlobal("requestIdleCallback", undefined);
    const start = await boot("/");
    // The timer alone: the frames are the stub's.
    vi.useFakeTimers({ toFake: ["setTimeout"] });
    try {
      frame();
      frame();
      vi.advanceTimersByTime(start.ENGINE_IDLE_FALLBACK_MS - 1);
      expect(fetched).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(priorities()).toEqual(["low"]);
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["a press anywhere", () => document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }))],
    ["a key", () => window.dispatchEvent(new Event("keydown"))],
    ["a pointer on a link", () => document.querySelector("a span")?.dispatchEvent(new Event("pointerover", { bubbles: true }))],
    ["the focus on a button", () => document.querySelector("button")?.dispatchEvent(new Event("focusin", { bubbles: true }))],
  ])("R9647000 a press, a key, or a pointer or focus on a link starts it at once, under Save-Data too: %s", async (_name, act) => {
    vi.stubGlobal("navigator", { ...window.navigator, connection: { saveData: true } });
    document.body.innerHTML = '<p>words</p><a href="/play"><span>Play</span></a><button>Go</button>';
    await boot("/");
    document.querySelector("p")?.dispatchEvent(new Event("pointerover", { bubbles: true }));
    expect(fetched, "a pointer over the words is no intent").not.toHaveBeenCalled();

    act();
    expect(priorities()).toEqual(["auto"]);
    expect(loadSceneData).toHaveBeenCalledTimes(1);

    act();
    frame();
    frame();
    goIdle();
    expect(fetched, "one download in all").toHaveBeenCalledTimes(1);
  });

  it("R9647000 leaving / starts what another route's boot starts", async () => {
    await boot("/");
    const { landingHold } = await import("./bootHold.ts");
    const { navigate } = await import("../net/navigate.ts");
    navigate("/?from=mail");
    expect(fetched, "still on /").not.toHaveBeenCalled();
    expect(landingHold.held()).toBe(true);

    navigate("/login");
    expect(priorities()).toEqual(["auto"]);
    expect(loadSceneData).toHaveBeenCalledTimes(1);
    expect(loadFlavourAfter).toHaveBeenCalledTimes(1);
    expect(landingHold.held()).toBe(false);
  });

  it("R9647000 the engine's start leaves the flavour lines for a visitor who opens a card or leaves", async () => {
    await boot("/");
    frame();
    frame();
    goIdle();
    expect(fetched).toHaveBeenCalledTimes(1);
    expect(loadFlavourAfter).not.toHaveBeenCalled();
  });
});

describe("R9647000 every other route", () => {
  it.each(["/play", "/login", "/almanac", "/zh-cn/almanac", "/nowhere"])("R9647000 every other route starts the engine at boot: %s", async (path) => {
    await boot(path, new Promise<void>(() => undefined));
    expect(priorities()).toEqual(["low"]);
    expect(loadSceneData).toHaveBeenCalledTimes(1);
    expect(loadFlavourAfter).toHaveBeenCalledTimes(1);
    const { engineHold, landingHold } = await import("./bootHold.ts");
    expect([engineHold.held(), landingHold.held()]).toEqual([false, false]);
  });
});
