// The driver runs in a module worker, or in-thread under jsdom (answering on a macrotask, as a worker would).
// Type-only imports keep the driver out of the page bundle. The WebAssembly engine and AI
// (docs/v0.3.0/SURFACE.md §10.3) load before the first request. A worker that never loaded on an outdated
// build reloads the page into the new one (R9589000).

import { compiledWasm, loadWasm } from "../wasm/index.ts";
import type { PracticeDriver, PracticeDriverEnv } from "./driver.ts";
import { defaultSaveStore } from "./saveStore.ts";
import type { PracticeEngineHandoff, PracticeRequest, PracticeRequestBody, PracticeResponse } from "./protocol.ts";
import { messageOf } from "../net/errors.ts";
import { claimUpdateReload, reloadPage } from "../net/update.ts";

export type PracticeHost = {
  request(body: PracticeRequestBody): Promise<PracticeResponse>;
  dispose(): void;
};

type PracticeHostOptions = {
  forceInThread?: boolean;
  env?: Partial<PracticeDriverEnv>;
};

const CLOSED_MESSAGE = "the practice game was closed";

function failed(id: number, message: string, unloaded = false): PracticeResponse {
  return { id, type: "failed", message, ...(unloaded ? { unloaded: true as const } : {}) };
}

function withId(body: PracticeRequestBody, id: number): PracticeRequest {
  return { ...body, id } as PracticeRequest;
}

export function createPracticeHost(options: PracticeHostOptions = {}): PracticeHost {
  if (typeof Worker === "function" && options.forceInThread !== true) return createWorkerHost();
  return createInThreadHost(options.env ?? {});
}

function createWorkerHost(): PracticeHost {
  // Vite recognizes this exact shape and bundles the worker as a separate chunk.
  const worker = new Worker(new URL("./practice.worker.ts", import.meta.url), { type: "module" });

  let nextId = 1;
  let broken: string | null = null;
  /** The worker has posted something, so a later error is not a failure to load. */
  let answered = false;
  /** R9589000: why the worker never loaded, from its first such error on. */
  let loadFailure: string | null = null;
  /** R9589000: `broken` is that failure, so its answers are marked `unloaded`. */
  let unloaded = false;
  const waiting = new Map<number, (response: PracticeResponse) => void>();

  function failAll(message: string): void {
    const entries = [...waiting.entries()];
    waiting.clear();
    for (const [id, resolve] of entries) resolve(failed(id, message, unloaded));
  }

  /**
   * R9589000: the build may have moved on and taken the worker's file with it. Requests wait while the deployed
   * version is read: a reload leaves them unanswered, so the loading screen stays up over it.
   */
  function failedToLoad(message: string): void {
    if (loadFailure !== null) return;
    loadFailure = message;
    void claimUpdateReload(() => broken !== CLOSED_MESSAGE).then((reloading) => {
      if (broken === CLOSED_MESSAGE) return;
      if (reloading) {
        reloadPage();
        return;
      }
      broken = message;
      unloaded = true;
      failAll(message);
    });
  }

  worker.onmessage = (event: MessageEvent<PracticeResponse>) => {
    answered = true;
    const response = event.data;
    const resolve = waiting.get(response.id);
    if (resolve === undefined) return;
    waiting.delete(response.id);
    resolve(response);
  };

  // A missing deployed chunk fires a plain Event, unlike a script ErrorEvent.
  worker.onerror = (event: Event) => {
    event.preventDefault();
    const detail = (event as Partial<ErrorEvent>).message;
    const message =
      typeof detail === "string" && detail !== ""
        ? `the practice worker failed: ${detail}`
        : "the practice worker couldn't start: reload the page (the site may have just been updated)";
    if (!answered) {
      failedToLoad(message);
      return;
    }
    broken = message;
    failAll(broken);
  };

  worker.onmessageerror = () => {
    broken = "the practice worker sent a message the page couldn't read";
    unloaded = false;
    failAll(broken);
  };

  handEngine(worker);

  return {
    request(body: PracticeRequestBody): Promise<PracticeResponse> {
      const id = nextId;
      nextId += 1;
      if (broken !== null) return Promise.resolve(failed(id, broken, unloaded));
      return new Promise<PracticeResponse>((resolve) => {
        waiting.set(id, resolve);
        try {
          worker.postMessage(withId(body, id));
        } catch (cause) {
          waiting.delete(id);
          resolve(failed(id, `the practice worker couldn't be reached: ${messageOf(cause)}`));
        }
      });
    },

    dispose(): void {
      if (broken === CLOSED_MESSAGE) return;
      broken = CLOSED_MESSAGE;
      unloaded = false;
      worker.terminate();
      failAll(CLOSED_MESSAGE);
    },
  };
}

/** #6128: the page's compiled module, first; null when it has none or the browser cannot clone it. */
function handEngine(worker: Worker): void {
  const module = compiledWasm();
  try {
    worker.postMessage({ type: "engine", module } satisfies PracticeEngineHandoff);
  } catch {
    worker.postMessage({ type: "engine", module: null } satisfies PracticeEngineHandoff);
  }
}

// The in-thread host for jsdom and browsers without module workers

function macrotask(): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, 0);
  });
}

function createInThreadHost(env: Partial<PracticeDriverEnv>): PracticeHost {
  let nextId = 1;
  let disposed = false;
  let core: Promise<PracticeDriver> | null = null;
  let chain: Promise<unknown> = Promise.resolve();

  function load(): Promise<PracticeDriver> {
    if (core === null) {
      // R668: an injected save store outlives the host.
      const saves = env.saves ?? defaultSaveStore();
      core = Promise.all([import("./driver.ts"), saves.ready, loadWasm()]).then(([mod]) =>
        mod.createPracticeDriver({
          now: () => Date.now(),
          dev: import.meta.env.MODE !== "production",
          ...env,
          saves,
        }),
      );
      // Retried by the next request rather than cached as a failure.
      core.catch(() => {
        core = null;
      });
    }
    return core;
  }

  async function answer(request: PracticeRequest): Promise<PracticeResponse> {
    await macrotask();
    if (disposed) return failed(request.id, CLOSED_MESSAGE);
    try {
      const loaded = await load();
      if (disposed) return failed(request.id, CLOSED_MESSAGE);
      return loaded.handle(request);
    } catch (cause) {
      return failed(request.id, `the practice engine didn't load: ${messageOf(cause)}`);
    }
  }

  return {
    request(body: PracticeRequestBody): Promise<PracticeResponse> {
      const request = withId(body, nextId);
      nextId += 1;
      const result = chain.then(() => answer(request));
      chain = result.catch(() => undefined);
      return result;
    },

    dispose(): void {
      disposed = true;
    },
  };
}
