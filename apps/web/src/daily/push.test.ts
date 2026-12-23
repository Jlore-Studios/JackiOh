// #3727: this device's push subscription, through the real module; the browser's push and `Notification` are stubbed.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { DAILY_PUSH_ENDPOINT_KEY } from "./config.ts";
import { PushRefused, disablePush, enablePush, forgetPushOnSignOut, pushOnHere } from "./push.ts";

const ENDPOINT = "https://push.example.test/device-1";
const VAPID = "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U";
const OK: Reply = { status: 200, body: null };
const FAILED: Reply = { status: 500, body: { error: { code: "internal", message: "internal" } } };

type FakeSubscription = { endpoint: string; toJSON: () => PushSubscriptionJSON; unsubscribe: ReturnType<typeof vi.fn> };

/** `held`: the subscription it keeps, null when none. */
function stubBrowser(permission: NotificationPermission = "granted") {
  const browser = {
    held: null as FakeSubscription | null,
    subscribe: vi.fn(async () => {
      browser.held = {
        endpoint: ENDPOINT,
        toJSON: () => ({ endpoint: ENDPOINT, keys: { p256dh: "p256dh-1", auth: "auth-1" } }),
        unsubscribe: vi.fn(async () => {
          browser.held = null;
          return true;
        }),
      };
      return browser.held;
    }),
    requestPermission: vi.fn(async () => permission),
  };
  const worker = { pushManager: { getSubscription: async () => browser.held, subscribe: browser.subscribe } };
  Object.defineProperty(window.navigator, "serviceWorker", {
    configurable: true,
    value: { register: vi.fn(async () => worker), ready: Promise.resolve(worker), getRegistration: vi.fn(async () => worker) },
  });
  vi.stubGlobal("PushManager", class {});
  vi.stubGlobal("Notification", { permission: "default", requestPermission: browser.requestPermission });
  return browser;
}

/** Answers from `replies`, in turn, then 200. */
function serve(replies: Reply[] = []): StubServer {
  const queue = [...replies];
  return stubServer((call) => (call.path === "/api/daily/push" ? (queue.shift() ?? OK) : undefined));
}

beforeEach(() => {
  window.localStorage.clear();
  signIn("tok-push");
});

afterEach(() => {
  Reflect.deleteProperty(window.navigator, "serviceWorker");
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("#3727 this device's push subscription", () => {
  it("#3727 turning push on asks permission, subscribes, sends the subscription and keeps its endpoint", async () => {
    const browser = stubBrowser();
    const server = serve();
    await enablePush(VAPID);

    expect(browser.requestPermission).toHaveBeenCalledTimes(1);
    expect(browser.subscribe).toHaveBeenCalledTimes(1);
    expect(server.to("POST", "/api/daily/push").map((call) => call.body)).toEqual([
      { endpoint: ENDPOINT, keys: { p256dh: "p256dh-1", auth: "auth-1" } },
    ]);
    expect(window.localStorage.getItem(DAILY_PUSH_ENDPOINT_KEY)).toBe(ENDPOINT);
    await expect(pushOnHere()).resolves.toBe(true);
  });

  it("#3727 a refused permission throws PushRefused and sends nothing", async () => {
    const browser = stubBrowser("denied");
    const server = serve();

    await expect(enablePush(VAPID)).rejects.toBeInstanceOf(PushRefused);
    expect(browser.subscribe).not.toHaveBeenCalled();
    expect(server.calls).toEqual([]);
    await expect(pushOnHere()).resolves.toBe(false);
  });

  it("#3727 a failed send keeps no endpoint and a retry reuses the subscription", async () => {
    const browser = stubBrowser();
    const server = serve([FAILED]);

    await expect(enablePush(VAPID)).rejects.toThrow();
    expect(window.localStorage.getItem(DAILY_PUSH_ENDPOINT_KEY)).toBeNull();
    await expect(pushOnHere()).resolves.toBe(false);
    await enablePush(VAPID);

    expect(browser.subscribe).toHaveBeenCalledTimes(1);
    expect(server.to("POST", "/api/daily/push")).toHaveLength(2);
    await expect(pushOnHere()).resolves.toBe(true);
  });

  it("#3727 turning push off deletes at the server, forgets the endpoint and unsubscribes", async () => {
    const browser = stubBrowser();
    const server = serve();
    await enablePush(VAPID);
    const held = browser.held;
    await disablePush();

    expect(server.to("DELETE", "/api/daily/push").map((call) => call.body)).toEqual([{ endpoint: ENDPOINT }]);
    expect(window.localStorage.getItem(DAILY_PUSH_ENDPOINT_KEY)).toBeNull();
    expect(held?.unsubscribe).toHaveBeenCalledTimes(1);
    await expect(pushOnHere()).resolves.toBe(false);
  });

  it("#3727 a failed delete leaves push on", async () => {
    const browser = stubBrowser();
    serve([OK, FAILED]);
    await enablePush(VAPID);

    await expect(disablePush()).rejects.toThrow();
    expect(browser.held?.unsubscribe).not.toHaveBeenCalled();
    await expect(pushOnHere()).resolves.toBe(true);
  });

  it("#3727 signing out deletes this device's subscription with keepalive and the session's token", async () => {
    const browser = stubBrowser();
    const server = serve();
    await enablePush(VAPID);
    const held = browser.held;
    forgetPushOnSignOut()("tok-leaving");

    expect(window.localStorage.getItem(DAILY_PUSH_ENDPOINT_KEY)).toBeNull();
    await vi.waitFor(() => {
      expect(held?.unsubscribe).toHaveBeenCalledTimes(1);
    });
    const [deleted] = server.to("DELETE", "/api/daily/push");
    expect(deleted?.headers["authorization"]).toBe("Bearer tok-leaving");
    expect(deleted?.keepalive).toBe(true);
    expect(deleted?.body).toEqual({ endpoint: ENDPOINT });
  });

  // #8870, implicit-states §26 PU17: §9.13's "signing out deletes the device's own first".
  it("#8870 signing out deletes a subscription whose answer never came back, and unsubscribes", async () => {
    const browser = stubBrowser();
    // The server kept it; the answer the browser got is a failure.
    const server = serve([FAILED]);
    await expect(enablePush(VAPID)).rejects.toThrow();
    expect(window.localStorage.getItem(DAILY_PUSH_ENDPOINT_KEY)).toBeNull();
    const held = browser.held;
    forgetPushOnSignOut()("tok-leaving");

    await vi.waitFor(() => {
      expect(server.to("DELETE", "/api/daily/push").map((call) => call.body)).toEqual([{ endpoint: ENDPOINT }]);
    });
    expect(server.to("DELETE", "/api/daily/push")[0]?.headers["authorization"]).toBe("Bearer tok-leaving");
    expect(held?.unsubscribe).toHaveBeenCalledTimes(1);
  });

  it("#8870 signing out of a browser with no subscription sends nothing", async () => {
    stubBrowser();
    const server = serve();
    forgetPushOnSignOut()("tok-leaving");
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(server.calls).toEqual([]);
  });

  it("#3727 a subscription the browser dropped reads off", async () => {
    const browser = stubBrowser();
    serve();
    await enablePush(VAPID);
    browser.held = null;

    await expect(pushOnHere()).resolves.toBe(false);
  });
});
