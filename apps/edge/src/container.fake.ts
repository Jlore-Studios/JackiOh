// #6002: a fake `Container` that keeps @cloudflare/containers 0.3.7's idle timer and in-flight count as the
// library does (`renewActivityTimeout`, `decrementInflight`, `containerFetch`'s body and socket relays, and the
// alarm's `isActivityExpired`), so a test can say when the container stops. `FakeSocket` stands in for
// Cloudflare's `WebSocket`, `WebSocketPair` for its pair. #6076: `watched` is an answer whose body says how it
// ended. Stryker leaves it out.

import type { SocketRuntime } from "./activity.ts";

type Listener = (event: { data?: unknown; code?: number; reason?: string }) => void;

/** One end of a socket pair: what one end sends or closes, the other hears, at once. */
export class FakeSocket {
  peer: FakeSocket | undefined;
  closed = false;
  readonly received: unknown[] = [];
  private readonly listeners = new Map<string, Listener[]>();

  accept(): void {
    // Nothing to do: a fake end delivers from the start.
  }

  addEventListener(type: string, listener: Listener): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }

  send(data: unknown): void {
    if (this.closed) throw new Error("socket closed");
    this.peer?.hear("message", { data });
  }

  close(code = 1000, reason = ""): void {
    if (this.closed) throw new Error("socket closed");
    this.closed = true;
    this.peer?.hear("close", { code, reason });
  }

  private hear(type: string, event: { data?: unknown; code?: number; reason?: string }): void {
    if (type === "message") this.received.push(event.data);
    if (type === "close") {
      if (this.closed) return;
      this.closed = true;
    }
    for (const listener of this.listeners.get(type) ?? []) listener(event);
  }
}

export function fakePair(): [FakeSocket, FakeSocket] {
  const one = new FakeSocket();
  const two = new FakeSocket();
  one.peer = two;
  two.peer = one;
  return [one, two];
}

/** A 101 answer carrying a socket: Node's `Response` refuses status 101. */
export function socketAnswer(socket: FakeSocket): Response {
  return { status: 101, headers: new Headers(), body: null, webSocket: socket } as unknown as Response;
}

export const FAKE_SOCKETS: SocketRuntime = {
  pair: () => fakePair() as unknown as [WebSocket, WebSocket],
  answer: (_status, webSocket) => socketAnswer(webSocket as unknown as FakeSocket),
};

/** #6076: how a `watched` answer's body ended: read to its end, cancelled, or still open (unread, the library's count kept). */
export type BodyEnd = "read" | "cancelled" | "open";

/**
 * #6076: an answer whose body says how it ended. It gives a chunk only to a reader that asks (no read-ahead),
 * so it reads as "read" only once somebody took the whole body through every pipe in between.
 */
export function watched(text: string, init?: ResponseInit): { answer: Response; ended: () => BodyEnd } {
  let ended: BodyEnd = "open";
  let sent = false;
  const body = new ReadableStream<Uint8Array>(
    {
      pull(controller) {
        if (sent) {
          ended = "read";
          controller.close();
          return;
        }
        sent = true;
        controller.enqueue(new TextEncoder().encode(text));
      },
      cancel() {
        ended = "cancelled";
      },
    },
    { highWaterMark: 0 },
  );
  return { answer: new Response(body, init), ended: () => ended };
}

interface FakeCtx {
  container: { running: boolean };
  storage: unknown;
  waitUntil: (promise: Promise<unknown>) => void;
}

const SECONDS = /^(\d+)([smh])$/u;
const UNIT_SECONDS: Record<string, number> = { s: 1, m: 60, h: 3600 };

function seconds(expression: string | number): number {
  if (typeof expression === "number") return expression;
  const match = SECONDS.exec(expression);
  if (match?.[1] === undefined || match[2] === undefined) throw new Error(`bad time ${expression}`);
  return Number(match[1]) * (UNIT_SECONDS[match[2]] ?? 0);
}

/** The container library's `Container`, reduced to its idle timer, its count and what a test needs to drive it. */
export class FakeContainer {
  sleepAfter: string | number = "10m";
  defaultPort: number | undefined;
  envVars: Record<string, string> = {};
  /** The library's private count and deadline, kept the same way. */
  inflightRequests = 0;
  sleepAfterMs = 0;
  /** When each stop happened. */
  readonly stops: number[] = [];
  /** The container's answer to each request it is handed; a socket answer is `socketAnswer(end)`. */
  answer: (request: Request) => Promise<Response> = () => Promise.resolve(new Response("ok"));
  /** Set to hold the boot until it resolves. */
  booting: Promise<void> | undefined;

  constructor(
    protected ctx: FakeCtx,
    protected env: unknown,
  ) {}

  renewActivityTimeout(): void {
    this.sleepAfterMs = Date.now() + seconds(this.sleepAfter) * 1000;
  }

  private decrementInflight(): void {
    this.inflightRequests = Math.max(0, this.inflightRequests - 1);
    if (this.inflightRequests === 0) this.renewActivityTimeout();
  }

  getState(): Promise<{ status: string }> {
    return Promise.resolve({ status: this.ctx.container.running ? "healthy" : "stopped" });
  }

  async onStart(): Promise<void> {
    // The subclass's.
  }

  async startAndWaitForPorts(options?: { cancellationOptions?: { abort?: AbortSignal } }): Promise<void> {
    const signal = options?.cancellationOptions?.abort;
    this.renewActivityTimeout();
    if (!this.ctx.container.running) {
      this.ctx.container.running = true;
      await this.onStart();
    }
    if (this.booting !== undefined) await this.booting;
    if (signal?.aborted === true) throw new Error("aborted");
    this.renewActivityTimeout();
  }

  async onActivityExpired(): Promise<void> {
    if (this.ctx.container.running) await this.stop();
  }

  stop(): Promise<void> {
    this.ctx.container.running = false;
    this.stops.push(Date.now());
    return Promise.resolve();
  }

  destroy(): Promise<void> {
    return this.stop();
  }

  fetch(request: Request): Promise<Response> {
    return this.containerFetch(request, this.defaultPort);
  }

  /** 0.3.7's `containerFetch`: counts the request in flight until its body is piped through or its socket closes. */
  async containerFetch(requestOrUrl: Request | string | URL, portOrInit?: number | RequestInit): Promise<Response> {
    const request =
      requestOrUrl instanceof Request
        ? requestOrUrl
        : new Request(requestOrUrl, typeof portOrInit === "object" ? portOrInit : undefined);
    if (!this.ctx.container.running || (await this.getState()).status !== "healthy") {
      try {
        await this.startAndWaitForPorts({ cancellationOptions: { abort: request.signal } });
      } catch (error) {
        return new Response(`Failed to start container: ${String(error)}`, { status: 500 });
      }
    }
    this.inflightRequests++;
    try {
      this.renewActivityTimeout();
      const res = await this.answer(request);
      const containerWs = (res as unknown as { webSocket?: FakeSocket }).webSocket;
      if (containerWs !== undefined) {
        const [client, server] = fakePair();
        let settled = false;
        const settle = (): void => {
          if (!settled) {
            settled = true;
            this.decrementInflight();
          }
        };
        const normal = (code?: number): number => (code === 1005 || code === 1006 ? 1000 : (code ?? 1000));
        server.addEventListener("message", (event) => {
          this.renewActivityTimeout();
          containerWs.send(event.data);
        });
        containerWs.addEventListener("message", (event) => {
          this.renewActivityTimeout();
          server.send(event.data);
        });
        server.addEventListener("close", (event) => {
          settle();
          if (!containerWs.closed) containerWs.close(normal(event.code), event.reason);
        });
        containerWs.addEventListener("close", (event) => {
          settle();
          if (!server.closed) server.close(normal(event.code), event.reason);
        });
        return socketAnswer(client);
      }
      if (res.body !== null) {
        const { readable, writable } = new TransformStream<Uint8Array, Uint8Array>();
        const settle = (): void => {
          this.decrementInflight();
        };
        res.body.pipeTo(writable).then(settle, settle);
        return new Response(readable, res);
      }
      this.decrementInflight();
      return res;
    } catch (error) {
      this.decrementInflight();
      return new Response(`Error proxying request to container: ${String(error)}`, { status: 500 });
    }
  }

  /** The library's alarm while the container runs (every three minutes, or at the deadline). */
  async alarm(): Promise<void> {
    if (!this.ctx.container.running) return;
    if (this.inflightRequests > 0) {
      this.renewActivityTimeout();
      return;
    }
    if (this.sleepAfterMs <= Date.now()) {
      await this.onActivityExpired();
      this.renewActivityTimeout();
    }
  }
}
