// A spec whose page never returns fails by name, and the run goes on to the next spec (#9791, #9845). Node-side only:
// cypress.config.ts's e2e and component blocks call `watchForStalls`.
//
// Cypress's timeouts run inside the page, so a page whose main thread is blocked outlives them all: in super run
// 52215491811 dungeon-tiles.cy.tsx stopped in its first test and took its shard's 40 minutes with it. The watch runs
// beside the page instead. Past a spec's limit it kills that browser's renderers, which Cypress reports as a crashed
// renderer: it fails the spec, plays the next one and exits non-zero. The spec is never played again, which would hide
// the stall.

import { basename } from "node:path";

import { componentWeight } from "../scripts/shard-specs.mjs";

/** The least a spec may take before it counts as stalled: every spec of no listed weight ends within a minute. */
export const STALL_FLOOR_MS = 5 * 60_000;
/** A heavy spec may take this many times its measured weight; card-diorama, the heaviest, then still ends inside its job. */
export const STALL_WEIGHT_FACTOR = 2;
/** How long the renderers' CPU time is measured over, to tell a page that loops from one that waits. */
export const STALL_SAMPLE_MS = 1_000;
/** One question to the browser may take this long; a browser that answers nothing is left alone. */
export const STALL_ASK_TIMEOUT_MS = 5_000;
/** What the line under the watch's starts with: where each page stood before it was killed (#10097). */
export const STALL_WHERE = "[e2e] where it stood:";
/** What the watch's line starts with. scripts/failures.py (CY_STALLED) reads it. */
export const STALL_MARK = "[e2e] stalled:";

const DEBUGGING_PORT_FLAG = "--remote-debugging-port=";
const MS_PER_S = 1_000;

type ProcessInfo = { type: string; id: number; cpuTime: number };
type ProcessAnswer = { result?: { processInfo?: ProcessInfo[] } };

/**
 * How long a spec may run before it counts as stalled: the floor, or twice its measured weight,
 * whichever is longer. `weight` is the run's own table (`componentWeight`, or the e2e run's
 * `specWeight` from scripts/shard-specs.mjs, #9845); the spec path is reduced to its file name
 * first, since `specWeight` keys on the two-digit prefix (`spec.slice(0, 2)`).
 */
export function stallLimitMs(spec: string, weight: (name: string) => number = componentWeight): number {
  return Math.max(STALL_FLOOR_MS, STALL_WEIGHT_FACTOR * weight(basename(spec)) * MS_PER_S);
}

function pause(ms: number): Promise<void> {
  return new Promise((done) => {
    setTimeout(done, ms);
  });
}

/** The renderers of the browser behind `socket`, each with the CPU seconds it has used. */
function renderers(socket: WebSocket): Promise<ProcessInfo[]> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error("the browser did not answer"));
    }, STALL_ASK_TIMEOUT_MS);
    socket.onmessage = (message) => {
      clearTimeout(timer);
      const answer = JSON.parse(String(message.data)) as ProcessAnswer;
      resolve((answer.result?.processInfo ?? []).filter((info) => info.type === "renderer"));
    };
    socket.send(JSON.stringify({ id: 1, method: "SystemInfo.getProcessInfo" }));
  });
}

/** The DevTools socket of the browser itself, which answers while its page does not. */
async function browserSocket(port: string): Promise<WebSocket> {
  const response = await fetch(`http://127.0.0.1:${port}/json/version`, { signal: AbortSignal.timeout(STALL_ASK_TIMEOUT_MS) });
  const { webSocketDebuggerUrl } = (await response.json()) as { webSocketDebuggerUrl: string };
  return openSocket(webSocketDebuggerUrl);
}

function openSocket(url: string): Promise<WebSocket> {
  const socket = new WebSocket(url);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      socket.close();
      reject(new Error("the browser's DevTools socket did not open"));
    }, STALL_ASK_TIMEOUT_MS);
    socket.onopen = () => {
      clearTimeout(timer);
      resolve(socket);
    };
    socket.onerror = () => {
      clearTimeout(timer);
      reject(new Error("the browser's DevTools socket refused"));
    };
  });
}

/** Each renderer's pid and the CPU seconds it used over STALL_SAMPLE_MS. */
async function sampleRenderers(port: string): Promise<{ pid: number; busy: number }[]> {
  const socket = await browserSocket(port);
  try {
    const before = new Map((await renderers(socket)).map((info) => [info.id, info.cpuTime]));
    await pause(STALL_SAMPLE_MS);
    return (await renderers(socket)).map((info) => ({ pid: info.id, busy: info.cpuTime - (before.get(info.id) ?? 0) }));
  } finally {
    socket.close();
  }
}

/** Read in a page: the test and the Cypress command it is at, or its address where Cypress does not run. */
const WHERE = `(() => {
  const state = window.Cypress?.state;
  const command = state?.("current");
  if (!command) return "at " + location.pathname;
  return "in \\"" + state("runnable")?.title + "\\" at cy." + command.get("name") + " (" + document.visibilityState + ")";
})()`;

/** Where one page stands. A page that says so runs its script; one that does not is blocked. */
async function whereItStands(url: string): Promise<string> {
  const socket = await openSocket(url);
  try {
    return await new Promise((resolve) => {
      const timer = setTimeout(() => {
        resolve("a page that does not answer");
      }, STALL_ASK_TIMEOUT_MS);
      socket.onmessage = (message) => {
        clearTimeout(timer);
        const answer = JSON.parse(String(message.data)) as { result?: { result?: { value?: unknown } } };
        resolve(`a page that answers, ${String(answer.result?.result?.value)}`);
      };
      socket.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: WHERE, returnByValue: true } }));
    });
  } finally {
    socket.close();
  }
}

/** Where every page of the browser stands, in one line; it never throws, so the kill that follows never waits on it. */
export async function wherePagesStand(port: string): Promise<string> {
  try {
    const response = await fetch(`http://127.0.0.1:${port}/json/list`, { signal: AbortSignal.timeout(STALL_ASK_TIMEOUT_MS) });
    const targets = (await response.json()) as { type: string; webSocketDebuggerUrl?: string }[];
    const urls = targets.flatMap(({ type, webSocketDebuggerUrl }) => (type === "page" && webSocketDebuggerUrl !== undefined ? [webSocketDebuggerUrl] : []));
    return (await Promise.all(urls.map(whereItStands))).join("; ");
  } catch (cause) {
    return `unknown, ${cause instanceof Error ? cause.message : String(cause)}`;
  }
}

/**
 * Fails a spec that runs past its limit by killing the renderers of the browser it plays in.
 * `weight` is the run's own table: the component run's `componentWeight`, or the e2e run's
 * `specWeight` (#9845).
 */
export function watchForStalls(on: Cypress.PluginEvents, weight: (name: string) => number = componentWeight): void {
  let port: string | undefined;
  let timer: NodeJS.Timeout | undefined;
  /** Counts the specs begun and ended, so a spec that ends while the browser is asked spares the next one's page. */
  let turn = 0;

  async function stalled(spec: string, limitMs: number): Promise<void> {
    const mine = turn;
    const line = `${STALL_MARK} ${basename(spec)} did not end within ${String(limitMs / MS_PER_S)} s`;
    try {
      if (port === undefined) throw new Error("the browser has no DevTools port");
      const pages = await sampleRenderers(port);
      if (turn !== mine) return;
      if (pages.length === 0) throw new Error("the browser lists no renderer");
      const where = await wherePagesStand(port);
      if (turn !== mine) return;
      const used = pages.map(({ pid, busy }) => `${String(pid)} used ${busy.toFixed(2)} s`).join(", ");
      console.log(`${line}; killing its page (CPU over ${String(STALL_SAMPLE_MS / MS_PER_S)} s: renderer ${used})`);
      console.log(`${STALL_WHERE} ${where}`);
      for (const { pid } of pages) process.kill(pid, "SIGKILL");
    } catch (cause) {
      console.log(`${line}, and its page could not be killed: ${cause instanceof Error ? cause.message : String(cause)}`);
    }
  }

  on("before:browser:launch", (_browser, launchOptions) => {
    port = launchOptions.args.find((arg) => arg.startsWith(DEBUGGING_PORT_FLAG))?.slice(DEBUGGING_PORT_FLAG.length);
    return launchOptions;
  });
  on("before:spec", (spec) => {
    turn += 1;
    clearTimeout(timer);
    const limitMs = stallLimitMs(spec.relative, weight);
    timer = setTimeout(() => {
      void stalled(spec.relative, limitMs);
    }, limitMs);
    timer.unref();
  });
  on("after:spec", () => {
    turn += 1;
    clearTimeout(timer);
  });
}
