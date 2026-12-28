// B37: Worker mode uses the module worker; the in-thread host must match `createPracticeDriver(...).handle`.

import { afterEach, describe, expect, it, vi } from "vitest";

import { AI_GATE_BUDGET } from "@jackioh/ai";

import { createPracticeDriver } from "./driver.ts";
import type { PracticeDriverEnv } from "./driver.ts";
import { createPracticeHost } from "./host.ts";
import { reloadPage, UPDATE_RELOAD_KEY } from "../net/update.ts";
import { stubDeployedBuild } from "../test/practiceWorker.ts";
import type {
  PracticeRequest,
  PracticeRequestBody,
  PracticeResponse,
  PracticeStartConfig,
} from "./protocol.ts";

const ENV: PracticeDriverEnv = { now: () => 0, dev: true, budget: AI_GATE_BUDGET };

const CONFIG: PracticeStartConfig = { seed: "host-b37", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } };

vi.mock("../net/update.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  reloadPage: vi.fn(),
}));

type Listener = (event: MessageEvent) => void;

class SpyWorker {
  static instances: SpyWorker[] = [];

  onmessage: Listener | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onmessageerror: ((event: unknown) => void) | null = null;
  readonly posted: unknown[] = [];
  terminated = false;
  private readonly listeners = new Map<string, Set<Listener>>();

  constructor(
    readonly url: string | URL,
    readonly options?: { type?: string; name?: string },
  ) {
    SpyWorker.instances.push(this);
  }

  postMessage(message: unknown): void {
    this.posted.push(message);
  }

  terminate(): void {
    this.terminated = true;
  }

  addEventListener(type: string, listener: Listener): void {
    const set = this.listeners.get(type) ?? new Set<Listener>();
    set.add(listener);
    this.listeners.set(type, set);
  }

  removeEventListener(type: string, listener: Listener): void {
    this.listeners.get(type)?.delete(listener);
  }

  emit(data: unknown): void {
    const event = { data } as MessageEvent;
    this.onmessage?.(event);
    for (const listener of this.listeners.get("message") ?? []) listener(event);
  }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 20; i += 1) await Promise.resolve();
}

function onlyWorker(): SpyWorker {
  expect(SpyWorker.instances).toHaveLength(1);
  const worker = SpyWorker.instances[0];
  if (worker === undefined) throw new Error("no worker was built");
  return worker;
}

/** Past every read and claim already under way. */
async function macrotasks(): Promise<void> {
  for (let i = 0; i < 5; i += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

/** A missing chunk's plain `error` event. */
const GONE = { preventDefault(): void {} };

afterEach(() => {
  SpyWorker.instances = [];
  vi.mocked(reloadPage).mockClear();
  vi.unstubAllGlobals();
});

describe("B37 with a Worker constructor, the host is a module worker", () => {
  it("B37 builds exactly one module Worker from practice.worker", () => {
    vi.stubGlobal("Worker", SpyWorker);
    const host = createPracticeHost();

    const worker = onlyWorker();
    expect(String(worker.url)).toMatch(/practice\.worker/);
    expect(worker.options).toMatchObject({ type: "module" });
    host.dispose();
  });

  it("B37 posts each request with an id of its own and resolves it with the worker's answer", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    const host = createPracticeHost();
    const worker = onlyWorker();

    const first = host.request({ type: "start", config: CONFIG });
    const second = host.request({ type: "debug" });
    await flush();
    // #6128: the engine's handoff goes first.
    const requests = (): unknown[] => worker.posted.slice(1);
    expect(requests()[0]).toEqual({ id: expect.any(Number), type: "start", config: CONFIG });
    const a = requests()[0] as PracticeRequest;

    const failed: PracticeResponse = { id: a.id, type: "failed", message: "deck 2 holds 3 cards" };
    worker.emit(failed);
    await expect(first).resolves.toEqual(failed);

    await flush();
    expect(requests()).toHaveLength(2);
    expect(requests()[1]).toEqual({ id: expect.any(Number), type: "debug" });
    const b = requests()[1] as PracticeRequest;
    expect(b.id).not.toBe(a.id);
    const alsoFailed: PracticeResponse = { id: b.id, type: "failed", message: "no game has started" };
    worker.emit(alsoFailed);
    await expect(second).resolves.toEqual(alsoFailed);
    host.dispose();
  });

  it("#6128 hands the worker the page's compiled module before any request, and null when the page holds none", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    const wasm = await import("../wasm/index.ts");
    // test/setup.ts loads the module from bytes, so the page holds no compiled module.
    expect(wasm.compiledWasm()).toBeNull();
    const host = createPracticeHost();
    void host.request({ type: "debug" });
    await flush();
    const worker = onlyWorker();
    expect(worker.posted[0]).toEqual({ type: "engine", module: null });
    expect(worker.posted[1]).toEqual({ id: expect.any(Number), type: "debug" });
    host.dispose();
  });

  it("B37 a worker error fails every waiting request, with the script's message or a reload hint", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    const crashed = createPracticeHost();
    const pending = crashed.request({ type: "debug" });
    await flush();
    onlyWorker().onerror?.({ message: "Uncaught RuntimeError: unreachable", preventDefault() {} });
    await expect(pending).resolves.toMatchObject({
      type: "failed",
      message: "the practice worker failed: Uncaught RuntimeError: unreachable",
    });
    crashed.dispose();
    SpyWorker.instances = [];

    // A plain Event has no message; avoid rendering "undefined".
    const unloaded = createPracticeHost();
    const first = unloaded.request({ type: "debug" });
    await flush();
    onlyWorker().onerror?.({ preventDefault() {} });
    await expect(first).resolves.toMatchObject({
      type: "failed",
      message: "the practice worker couldn't start: reload the page (the site may have just been updated)",
    });
    await expect(unloaded.request({ type: "debug" })).resolves.toMatchObject({ type: "failed" });
    unloaded.dispose();
  });

  it("R8807000 a worker that never starts fails a resume unmarked", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    const host = createPracticeHost();
    const first = host.request({ type: "resume", config: CONFIG });
    await flush();
    onlyWorker().onerror?.({ preventDefault() {} });
    // Exactly these fields: no `refused`, so the page keeps the game.
    await expect(first).resolves.toStrictEqual({ id: expect.any(Number), type: "failed", message: expect.any(String), unloaded: true });
    await expect(host.request({ type: "resume", config: CONFIG })).resolves.not.toHaveProperty("refused");
    host.dispose();
  });

  it("R9589000 a worker that fails to load on an outdated build reloads the page once and answers nothing", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    stubDeployedBuild("stale");
    const host = createPracticeHost();
    const answered = vi.fn();
    void host.request({ type: "resume", config: CONFIG }).then(answered);
    onlyWorker().onerror?.(GONE);
    onlyWorker().onerror?.(GONE);
    void host.request({ type: "debug" }).then(answered);
    await vi.waitFor(() => {
      expect(reloadPage).toHaveBeenCalledTimes(1);
    });
    void host.request({ type: "debug" }).then(answered);
    await macrotasks();
    expect(answered).not.toHaveBeenCalled();
    expect(fetch).toHaveBeenCalledTimes(1);

    // This tab has reloaded for that build, so the next host's failure is answered.
    SpyWorker.instances = [];
    const again = createPracticeHost();
    const failed = again.request({ type: "debug" });
    onlyWorker().onerror?.(GONE);
    await expect(failed).resolves.toMatchObject({ type: "failed", unloaded: true });
    expect(reloadPage).toHaveBeenCalledTimes(1);
    again.dispose();
    host.dispose();
    await macrotasks();
    expect(answered).toHaveBeenCalledTimes(3);
  });

  it("R9589000 on the current build a worker that fails to load fails every request, marked unloaded, and reloads nothing", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    stubDeployedBuild("current");
    const host = createPracticeHost();
    const first = host.request({ type: "resume", config: CONFIG });
    const second = host.request({ type: "debug" });
    onlyWorker().onerror?.(GONE);
    const marked = { type: "failed", message: expect.stringContaining("reload the page"), unloaded: true };
    await expect(first).resolves.toMatchObject(marked);
    await expect(second).resolves.toMatchObject(marked);
    await expect(host.request({ type: "debug" })).resolves.toMatchObject(marked);
    expect(reloadPage).not.toHaveBeenCalled();
    host.dispose();
  });

  it("R9589000 a host closed while the deployed version is read reloads nothing and spends no entry", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    stubDeployedBuild("stale");
    let serve: (response: Response) => void = () => undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise<Response>((resolve) => {
            serve = resolve;
          }),
      ),
    );
    const host = createPracticeHost();
    const pending = host.request({ type: "debug" });
    onlyWorker().onerror?.(GONE);
    host.dispose();
    await expect(pending).resolves.toStrictEqual({ id: expect.any(Number), type: "failed", message: "the practice game was closed" });
    serve(new Response(JSON.stringify({ entry: "/assets/index-next.js" }), { status: 200 }));
    await macrotasks();
    expect(reloadPage).not.toHaveBeenCalled();
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();
    await expect(host.request({ type: "debug" })).resolves.toMatchObject({ message: "the practice game was closed" });
  });

  it("R9589000 a worker that fails after it has answered reloads nothing", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    stubDeployedBuild("stale");
    const host = createPracticeHost();
    const first = host.request({ type: "debug" });
    const worker = onlyWorker();
    worker.emit({ id: 1, type: "failed", message: "no game has started" } satisfies PracticeResponse);
    await first;
    const second = host.request({ type: "debug" });
    worker.onerror?.(GONE);
    await expect(second).resolves.toStrictEqual({ id: expect.any(Number), type: "failed", message: expect.any(String) });
    await macrotasks();
    expect(fetch).not.toHaveBeenCalled();
    expect(reloadPage).not.toHaveBeenCalled();
    host.dispose();
  });

  it("B37 dispose terminates the worker", () => {
    vi.stubGlobal("Worker", SpyWorker);
    const host = createPracticeHost();
    const worker = onlyWorker();
    expect(worker.terminated).toBe(false);
    host.dispose();
    expect(worker.terminated).toBe(true);
  });

  it("B37 forceInThread builds no Worker even when one exists", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    const host = createPracticeHost({ forceInThread: true, env: ENV });
    expect(SpyWorker.instances).toHaveLength(0);

    const response = await host.request({ type: "aiStep" });
    expect(response.type).toBe("failed");
    host.dispose();
  });
});

/** The only allowed difference between host and direct-core responses. */
function withoutId(response: PracticeResponse): Record<string, unknown> {
  const copy: Record<string, unknown> = { ...response };
  delete copy.id;
  return copy;
}

function direct(bodies: readonly PracticeRequestBody[]): PracticeResponse[] {
  const core = createPracticeDriver(ENV);
  return bodies.map((body, index) => core.handle({ id: index + 1, ...body } as PracticeRequest));
}

describe("B37 without a Worker, the host answers exactly as the core does", () => {
  it("B37 with no Worker constructor it builds none and answers from this thread", async () => {
    vi.stubGlobal("Worker", undefined);
    const host = createPracticeHost({ env: ENV });
    const response = await host.request({ type: "start", config: CONFIG });
    expect(response.type).toBe("started");
    expect(SpyWorker.instances).toHaveLength(0);
    host.dispose();
  });

  it("B37 a request sequence gets the same answers, in the same order, as createPracticeDriver(...).handle", { timeout: 120_000 }, async () => {
    vi.stubGlobal("Worker", undefined);

    // R9 keeps the human mulligan whole; R265 opens both mulligans at once.
    const probe = createPracticeDriver(ENV).handle({ id: 1, type: "start", config: CONFIG });
    if (probe.type !== "started") throw new Error(`the core refused to start: ${JSON.stringify(probe)}`);
    const pending = probe.snapshot.view.pending;
    if (pending === null || !pending.forYou) throw new Error("the human's own mulligan is open from the start (R265)");
    const keep = pending.options.map((option) => option.key);

    const bodies: PracticeRequestBody[] = [
      { type: "act", action: { type: "endTurn" } }, // before start: failed
      { type: "start", config: CONFIG },
      { type: "act", action: { type: "endTurn" } }, // refused: the mulligan is open
      { type: "act", action: { type: "mulligan", keep } },
      { type: "aiStep" },
      { type: "aiStep" },
      { type: "debug" },
    ];

    const host = createPracticeHost({ forceInThread: true, env: ENV });
    const order: number[] = [];
    const answers = await Promise.all(
      bodies.map((body, index) =>
        host.request(body).then((response) => {
          order.push(index);
          return response;
        }),
      ),
    );
    host.dispose();

    expect(order).toEqual(bodies.map((_, index) => index));
    const expected = direct(bodies);
    expect(answers.map(withoutId)).toEqual(expected.map(withoutId));
    expect(new Set(answers.map((response) => response.id)).size).toBe(bodies.length);

    expect(answers.map((response) => response.type)).toEqual([
      "failed",
      "started",
      "snapshot",
      "snapshot",
      "snapshot",
      "snapshot",
      "debug",
    ]);
    const refused = answers[2];
    expect(refused?.type === "snapshot" ? refused.snapshot.error : null).toEqual(expect.any(String));
  });

  it("B37 a non-dev env passes through: debug is refused in-thread exactly as the core refuses it", async () => {
    vi.stubGlobal("Worker", undefined);
    const env: PracticeDriverEnv = { ...ENV, dev: false };
    const bodies: PracticeRequestBody[] = [{ type: "start", config: CONFIG }, { type: "debug" }];

    const host = createPracticeHost({ forceInThread: true, env });
    const answers: PracticeResponse[] = [];
    for (const body of bodies) answers.push(await host.request(body));
    host.dispose();

    const core = createPracticeDriver(env);
    const expected = bodies.map((body, index) => core.handle({ id: index + 1, ...body } as PracticeRequest));
    expect(answers.map((response) => response.type)).toEqual(["started", "failed"]);
    expect(answers.map(withoutId)).toEqual(expected.map(withoutId));
  });

  it("B37 a start the core refuses is refused the same way in-thread", async () => {
    vi.stubGlobal("Worker", undefined);
    const bad: PracticeRequestBody = {
      type: "start",
      config: { ...CONFIG, deck: { kind: "saved", index: 1, cards: ["core-001"] } },
    };
    const host = createPracticeHost({ forceInThread: true, env: ENV });
    const response = await host.request(bad);
    host.dispose();

    expect(response.type).toBe("failed");
    const [expected] = direct([bad]);
    if (expected === undefined) throw new Error("the core answered nothing");
    expect(withoutId(response)).toEqual(withoutId(expected));
  });
});
