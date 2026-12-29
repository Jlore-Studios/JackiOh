// The `/ws/battlegrounds` client (`crates/server/README.md`), filling the store the screens read, as the local game
// (`local.ts`) does. Rule 7: it sends what a screen asks and keeps the server's view, fight, clock and refusals. The
// connection is `game/gameSocket.ts`'s, as Duos' is; the game's id is the hello's alone.

import { useEffect, useMemo, useSyncExternalStore } from "react";

import type { BgAction, BgFightView, BgView } from "@jackioh/run";

import { cardsPicksOf, seatPicksOf, type SeatLoadout } from "../cards/loadouts.ts";
import { INITIAL_SOCKET_STATE, createGameSocket, type SocketSeams, type SocketState } from "../game/gameSocket.ts";
import { defaultTimers, isNumberOrNull, type SocketFactory, type SocketLike } from "../game/net.ts";
import { matchSocketUrl, serverSocketUrl } from "../net/api.ts";
import type { BgServerMessage } from "../wire/generated/BgServerMessage.ts";
import { COSMETIC_KINDS } from "../wire/generated/cosmetics.ts";
import { isRecord } from "../wire/json.ts";
import { SEEN_AGAIN_MS } from "./config.ts";
import type { BgRefusal, BgStore, BgTable } from "./store.ts";
import { PLAIN_LOADOUT } from "./wear.ts";

const BATTLEGROUNDS_PATH = "/ws/battlegrounds";

export function battlegroundsSocketUrl(base: string = matchSocketUrl()): string {
  return serverSocketUrl(BATTLEGROUNDS_PATH, base);
}

/** Shallow: the server shapes the view and the fight. Null for a frame this client does not know. */
export function parseBattlegroundsFrame(text: string): BgServerMessage | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isRecord(parsed)) return null;
  const known =
    (parsed.type === "view" && isRecord(parsed.view)) ||
    (parsed.type === "fight" && isRecord(parsed.fight)) ||
    (parsed.type === "clock" && typeof parsed.now === "number" && isNumberOrNull(parsed.deadline)) ||
    (parsed.type === "loadouts" && Array.isArray(parsed.seats)) ||
    (parsed.type === "cardLoadouts" && typeof parsed.seat === "number" && Array.isArray(parsed.cards)) ||
    (parsed.type === "ack" && typeof parsed.nonce === "string") ||
    (parsed.type === "error" && typeof parsed.code === "string" && typeof parsed.message === "string");
  return known ? (parsed as unknown as BgServerMessage) : null;
}

/** Null until the server's first view. */
export type OnlineSnapshot = SocketState & { table: BgTable | null };

export type OnlineGame = Omit<BgStore, "table"> & {
  snapshot: () => OnlineSnapshot;
  connect: () => void;
  close: () => void;
  setToken: (token: string) => void;
};

export type OnlineGameOptions = SocketSeams & { gameId: string; baseUrl?: string };

const INITIAL: OnlineSnapshot = { ...INITIAL_SOCKET_STATE, table: null };

export function createOnlineGame(options: OnlineGameOptions): OnlineGame {
  const now = options.now ?? Date.now;
  const timers = options.timers ?? defaultTimers;
  const listeners = new Set<() => void>();
  let snapshot = INITIAL;
  let refusals = 0;
  /** The round whose fight has been seen, and the socket that said so: another one says it again. */
  let seen: { round: number; on: SocketLike | null } | null = null;
  let sayingAgain: unknown = null;
  /** R9962001: what the seats wear, which comes before the first view. */
  let loadouts: readonly SeatLoadout[] | null = null;

  const socket = createGameSocket({
    ...options,
    url: options.baseUrl ?? battlegroundsSocketUrl(),
    hello: { gameId: options.gameId },
    onText: (text) => {
      const frame = parseBattlegroundsFrame(text);
      if (frame !== null) handle(frame);
    },
    state: () => snapshot,
    patch: (next) => {
      patch(next);
    },
    words: { signedOut: "Sign in again to play.", refused: "the server refused this Battlegrounds socket" },
  });

  /** The table's refusal is the socket's error. */
  function refusalAfter({ error }: Partial<SocketState>, before: BgRefusal | null): BgRefusal | null {
    if (error === undefined) return before;
    if (error === null) return null;
    refusals += 1;
    return { text: error, count: refusals };
  }

  function patch(next: Partial<SocketState>, table: Partial<BgTable> = {}): void {
    const before = snapshot.table;
    const refusal = refusalAfter(next, before?.refusal ?? null);
    const changed = Object.keys(table).length > 0 || refusal !== before?.refusal;
    snapshot = { ...snapshot, ...next, table: before === null || !changed ? before : { ...before, ...table, refusal } };
    for (const listener of [...listeners]) listener();
  }

  function show(view: BgView): void {
    const next = socket.viewed();
    const before = snapshot.table;
    if (before === null) snapshot = { ...snapshot, table: { view, deadline: null, fight: null, refusal: null, loadouts } };
    // A phase's clock and fight come after its view.
    const moved = before === null || before.view.phase !== view.phase || before.view.round !== view.round;
    patch(next, { view, ...(moved ? { deadline: null, fight: null } : {}) });
    if (seen !== null && view.phase === "combat" && view.round === seen.round && !view.own.ready && socket.live() !== seen.on) saySeen(view);
  }

  function fought(fight: BgFightView): void {
    const { table } = snapshot;
    if (table !== null && table.view.phase === "combat" && table.view.round === fight.round) patch({}, { fight });
  }

  /** Each socket is told again, so a seat that wears what it did keeps its object, its cards' picks with it. */
  function dressed(seats: readonly unknown[]): void {
    loadouts = seats.map((raw, seat) => {
      const picks = seatPicksOf(raw) ?? PLAIN_LOADOUT.seat;
      const held = loadouts?.[seat];
      return held !== undefined && COSMETIC_KINDS.every((kind) => held.seat[kind] === picks[kind]) ? held : { seat: picks, cards: held?.cards ?? {} };
    });
    patch({}, { loadouts });
  }

  function cardsDressed(seat: number, cards: readonly unknown[]): void {
    if (loadouts?.[seat] === undefined) return;
    loadouts = loadouts.map((held, at) => (at === seat ? { ...held, cards: { ...held.cards, ...cardsPicksOf(cards) } } : held));
    patch({}, { loadouts });
  }

  function handle(frame: BgServerMessage): void {
    switch (frame.type) {
      case "loadouts":
        dressed(frame.seats);
        return;
      case "cardLoadouts":
        cardsDressed(frame.seat, frame.cards);
        return;
      case "view":
        show(frame.view);
        return;
      case "fight":
        fought(frame.fight);
        return;
      case "clock":
        // The server's clock may be off this device's, so its deadline is told by what is left.
        patch({}, { deadline: frame.deadline === null ? null : now() + frame.deadline - frame.now });
        return;
      case "ack":
        socket.acked(frame.nonce);
        return;
      case "error":
        socket.refused(frame);
        if (frame.code === "rate_limited") saySeenAgain();
    }
  }

  function act(action: BgAction): void {
    socket.sendAction({ action });
  }

  function saySeen(view: BgView): void {
    seen = { round: view.round, on: socket.live() };
    // Down, the next socket's first view says it again, and the phase's clock runs out without it.
    if (seen.on !== null) act({ type: "ready", round: view.round, phase: view.phase });
  }

  /** Nothing on screen says it a second time, and the lobby would wait for the phase's clock. */
  function saySeenAgain(): void {
    timers.clearTimeout(sayingAgain);
    sayingAgain = timers.setTimeout(() => {
      const view = snapshot.table?.view;
      if (view?.phase === "combat" && view.round === seen?.round && !view.own.ready) saySeen(view);
    }, SEEN_AGAIN_MS);
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    snapshot: () => snapshot,
    act,
    next: () => {
      const view = snapshot.table?.view;
      if (view?.phase === "combat") saySeen(view);
    },
    connect: socket.connect,
    close: () => {
      timers.clearTimeout(sayingAgain);
      socket.close();
    },
    setToken: socket.setToken,
  };
}

export type OnlineGameResult = OnlineSnapshot & {
  connect: () => void;
  /** Null until there is a view to draw. */
  store: BgStore | null;
};

/** `token` is the bearer the gate resolved; each renewal reaches the socket (R194, R1115000). */
export function useOnlineGame(gameId: string, token: string, socketFactory?: SocketFactory): OnlineGameResult {
  const game = useMemo(() => createOnlineGame({ gameId, ...(socketFactory === undefined ? {} : { socketFactory }) }), [gameId, socketFactory]);
  // Before connect, so the first socket carries the gate's token.
  useEffect(() => {
    game.setToken(token);
  }, [game, token]);
  useEffect(() => {
    game.connect();
    return () => {
      game.close();
    };
  }, [game]);
  const snapshot = useSyncExternalStore(game.subscribe, game.snapshot, game.snapshot);
  const { table } = snapshot;
  const ready = table !== null;
  const store = useMemo((): BgStore | null => {
    if (!ready) return null;
    const tableNow = (): BgTable => {
      const current = game.snapshot().table;
      if (current === null) throw new Error("a Battlegrounds table was read before its first view");
      return current;
    };
    return { subscribe: game.subscribe, table: tableNow, act: game.act, next: game.next };
  }, [game, ready]);
  return { ...snapshot, connect: game.connect, store };
}
