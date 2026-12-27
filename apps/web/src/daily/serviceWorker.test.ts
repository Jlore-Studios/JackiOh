// #9523: the real public/sw.js, run in a stubbed worker scope: what a push shows and what a tap opens.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

import { describe, expect, it, vi } from "vitest";

const SOURCE = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../public/sw.js"), "utf8");
const ORIGIN = "https://jackioh.example.test";
const ICON = "/apple-touch-icon.png";

type Listener = (event: object) => void;

function tab(path: string) {
  return { url: ORIGIN + path, focus: vi.fn(async () => undefined), navigate: vi.fn(async () => undefined) };
}

function loadWorker(tabs: ReturnType<typeof tab>[] = []) {
  const listeners = new Map<string, Listener>();
  const showNotification = vi.fn(async (_title: string, _options: object) => undefined);
  const openWindow = vi.fn(async (_url: string) => undefined);
  runInNewContext(SOURCE, {
    addEventListener: (type: string, listener: Listener) => listeners.set(type, listener),
    location: { origin: ORIGIN },
    registration: { showNotification },
    clients: { matchAll: async () => tabs, openWindow },
  });

  /** Fires `type`, then waits for what the handler gave `waitUntil`. */
  async function fire(type: string, event: object) {
    const waitUntil = vi.fn((_work: Promise<unknown>) => undefined);
    listeners.get(type)?.({ ...event, waitUntil });
    expect(waitUntil).toHaveBeenCalledTimes(1);
    await waitUntil.mock.calls[0]?.[0];
  }

  return {
    showNotification,
    openWindow,
    push: (data: { json: () => unknown } | null) => fire("push", { data }),
    async tap(data: { url: string } | null) {
      const close = vi.fn();
      await fire("notificationclick", { notification: { data, close } });
      expect(close).toHaveBeenCalledTimes(1);
    },
  };
}

function options(url: string, body: string) {
  return { body, icon: ICON, badge: ICON, tag: url, renotify: true, data: { url } };
}

describe("the daily games' service worker", () => {
  it("#9523 a push shows its title and body under its address as the tag, and alerts again over an unread one", async () => {
    const worker = loadWorker();

    await worker.push({ json: () => ({ title: "Your turn", body: "Turn 4", url: "/daily/game-1" }) });

    expect(worker.showNotification.mock.calls).toEqual([["Your turn", options("/daily/game-1", "Turn 4")]]);
  });

  it("#9523 a push that cannot be read still shows the site's name, opens /daily and alerts", async () => {
    const unreadable = [
      null,
      {
        json: () => {
          throw new SyntaxError("not JSON");
        },
      },
      { json: () => "Your turn" },
      { json: () => null },
    ];
    for (const data of unreadable) {
      const worker = loadWorker();

      await worker.push(data);

      expect(worker.showNotification.mock.calls).toEqual([["JackiOh", options("/daily", "")]]);
    }
  });

  it("#9523 a push whose address is on another site falls back to /daily", async () => {
    for (const url of ["https://evil.example/x", "//evil.example/x"]) {
      const worker = loadWorker();

      await worker.push({ json: () => ({ title: "Your turn", body: "Turn 4", url }) });

      expect(worker.showNotification.mock.calls).toEqual([["Your turn", options("/daily", "Turn 4")]]);
    }
  });

  it("#9523 a tap closes the alert and focuses the tab already at its address", async () => {
    const other = tab("/play");
    const game = tab("/daily/game-1");
    const worker = loadWorker([other, game]);

    await worker.tap({ url: "/daily/game-1" });

    expect(game.focus).toHaveBeenCalledTimes(1);
    expect(other.focus).not.toHaveBeenCalled();
    expect(worker.openWindow).not.toHaveBeenCalled();
  });

  it("#9523 a tap with no tab at the address opens one and moves no other", async () => {
    const other = tab("/play");
    const worker = loadWorker([other]);

    await worker.tap({ url: "/daily/game-1" });

    expect(worker.openWindow.mock.calls).toEqual([[`${ORIGIN}/daily/game-1`]]);
    expect(other.focus).not.toHaveBeenCalled();
    expect(other.navigate).not.toHaveBeenCalled();
  });

  it("#9523 a tap on an alert with no address, or one on another site, opens /daily", async () => {
    for (const data of [null, { url: "https://evil.example/x" }, { url: "//evil.example/x" }]) {
      const worker = loadWorker();

      await worker.tap(data);

      expect(worker.openWindow.mock.calls).toEqual([[`${ORIGIN}/daily`]]);
    }
  });
});
