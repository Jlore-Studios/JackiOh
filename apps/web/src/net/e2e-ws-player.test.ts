// @vitest-environment node
// e2e/support/tasks/wsPlayer.ts, the specs' second player: every action's nonce is new to its match, across a
// reconnect too. The host answers a seat's repeated nonce with its first ack and applies nothing (§9.3, R4013000),
// so a repeat loses the concede by which `reset` ends the game a spec leaves behind (#9246).

import { createRequire } from "node:module";
import type { AddressInfo, Server } from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

const E2E = join(dirname(fileURLToPath(import.meta.url)), "../../../../e2e");

type Command = { action: string; name?: string; url?: string; matchId?: string; body?: Record<string, unknown> };
type WsPlayer = (command: Command) => Promise<{ ok: boolean; error?: string }>;
type Received = { type: string; action?: { type: string; nonce: string } };

/** As much of `ws`, which only e2e/ depends on, as the stub reads. */
type StubSocket = { on: (event: "message", heard: (data: Buffer) => void) => void; send: (text: string) => void };
type StubServer = Pick<Server, "address" | "close"> & {
  on: (event: "connection", met: (socket: StubSocket) => void) => void;
  once: (event: "listening", ready: () => void) => void;
};

const { WebSocketServer } = createRequire(join(E2E, "package.json"))("ws") as {
  WebSocketServer: new (options: { port: number; host: string }) => StubServer;
};
// Loaded by path, so e2e's types stay out of the web's typecheck.
const { wsPlayer } = (await import(/* @vite-ignore */ join(E2E, "support/tasks/wsPlayer.ts"))) as { wsPlayer: WsPlayer };

let server: StubServer;
let actions: { type: string; nonce: string }[];

beforeEach(async () => {
  actions = [];
  server = new WebSocketServer({ port: 0, host: "127.0.0.1" });
  server.on("connection", (socket) => {
    socket.on("message", (data) => {
      const { type, action } = JSON.parse(data.toString()) as Received;
      if (type === "hello") socket.send(JSON.stringify({ type: "view", view: { result: null } }));
      if (action === undefined) return;
      actions.push({ type: action.type, nonce: action.nonce });
      socket.send(JSON.stringify({ type: "ack", nonce: action.nonce, seq: actions.length }));
    });
  });
  await new Promise<void>((ready) => server.once("listening", ready));
});

afterEach(async () => {
  await wsPlayer({ action: "reset" });
  await new Promise<void>((closed) => server.close(() => closed()));
});

describe("#9246 the e2e second player's nonces", () => {
  it("#9246 a seat that reconnects under the same name never reuses a nonce", async () => {
    const { port } = server.address() as AddressInfo;
    const seat = { name: "seat-two", url: `ws://127.0.0.1:${String(port)}`, matchId: "m-1" };
    const did = async (command: Command): Promise<void> => {
      expect(await wsPlayer(command)).toMatchObject({ ok: true });
    };

    await did({ action: "connect", ...seat });
    await did({ action: "send", name: seat.name, body: { type: "mulligan", keep: [] } });
    await did({ action: "disconnect", name: seat.name });
    await did({ action: "connect", ...seat });
    await did({ action: "reset" });

    expect(actions.map((action) => action.type)).toEqual(["mulligan", "concede"]);
    expect(new Set(actions.map((action) => action.nonce)).size, "each action has a nonce of its own").toBe(actions.length);
  });
});
