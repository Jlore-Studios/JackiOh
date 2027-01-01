// Online-game follow (§9.5, R765); `/api/auth/me` decides it (rule 7; R259). Queue follow is per-tab
// storage; a storage failure means no follow, never a failed queue.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";

import {
  LIVE_GAME_POLL_SECONDS,
  QUEUE_ENDED_AFTER_READS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
import { FORMAT_ALL, isFormatPick, type FormatPick } from "@jackioh/shared";
import { announceBotGamePaid, announceGamePaid } from "../economy/wallet.ts";
import { ApiRequestError, ApiUnreachableError, getMe, isQueueMode, type MeResponse, type QueueMode } from "./api.ts";
import { pageWake, pollWhileVisible } from "../game/net.ts";
import { callWithRenewal, type Account } from "./gate.ts";
import { paths } from "./navigate.ts";
import { useFoundNavigation } from "./useFoundNavigation.ts";
import { steadyInterval } from "./steadyInterval.ts";
import { noteCasualGame } from "./casualGame.ts";
import { isDeviceKey, readGuest } from "./guest.ts";
import { readSession } from "./session.ts";
import { getStored, removeStored, sessionStorageOrNull, setStored } from "./storage.ts";
import { attempt } from "./errors.ts";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;

/** R3792000: account reads of a wait failing in a row (the server unreachable, or answering 5xx, R3846000) before the screen says so; at SERIES_POLL_SECONDS apart it is inside the server's ticket timeout (R897000). */
export const LOBBY_UNREACHABLE_AFTER_READS = 3;

/** R3846000: the first status of an answer that says the server was not reached: in production the edge Worker answers for a server that is down with a 500, 502, 503 or 504 (`apps/edge/src/index.ts`, `containerFetch`). */
export const FIRST_UNREACHABLE_STATUS = 500;

/** R3846000: a read that did not reach the game server: a transport failure or timeout, or the edge's 5xx answer for a server that is down. A 4xx proves the server was reached. */
export function isUnreachableRead(cause: unknown): boolean {
  return (
    cause instanceof ApiUnreachableError ||
    (cause instanceof ApiRequestError && cause.status >= FIRST_UNREACHABLE_STATUS)
  );
}

export const MATCH_FOUND_STATUS = "Match found! Taking you to your game…";

/** R330: wire mode `bo3` is Conquest (R3728002). */
export const MODE_LABEL: Readonly<Record<QueueMode, string>> = {
  bo1: "Best of 1",
  bo3: "Conquest",
  random: "All random",
  jlards: "Jlore Jlards",
};

/** A running match, a Conquest series between games, a live co-op game (R1566000) or one of Battlegrounds (R9256005). */
export type LiveGame = {
  kind: "match" | "series" | "duos" | "battlegrounds";
  id: string;
  path: string;
  /** R6371000: the format the found pairing was queued in, when this tab queued it (the server names none). */
  format?: FormatPick;
};

/** R8982000: the player's bot is in an online game: nowhere to go, for the player cannot join it. */
export type BotGame = { kind: "bot"; name: string };

/** What the menus' banner tells of. */
export type BannerGame = LiveGame | BotGame;

/** The board, else the series screen, else nowhere. A co-op game is no pairing (R1566000). */
export function liveGameOf(me: { currentMatchId: string | null; currentSeriesId?: string | null }): LiveGame | null {
  if (typeof me.currentMatchId === "string" && me.currentMatchId.length > 0) {
    return { kind: "match", id: me.currentMatchId, path: paths.match(me.currentMatchId) };
  }
  if (typeof me.currentSeriesId === "string" && me.currentSeriesId.length > 0) {
    return { kind: "series", id: me.currentSeriesId, path: paths.series(me.currentSeriesId) };
  }
  return null;
}

/** R9256005: the live Battlegrounds game the player still plays in. */
export function battlegroundsGameOf(me: { currentBattlegroundsGameId?: string | null }): LiveGame | null {
  const id = me.currentBattlegroundsGameId;
  return typeof id === "string" && id.length > 0 ? { kind: "battlegrounds", id, path: paths.battlegroundsGame(id) } : null;
}

/** The game the menus' banner tells of: `liveGameOf`'s, else the live co-op game (§13.8) or Battlegrounds', else the bot's (R8982000). */
export function bannerGameOf(me: {
  currentMatchId: string | null;
  currentSeriesId?: string | null;
  currentDuosMatchId?: string | null;
  currentBattlegroundsGameId?: string | null;
  botGame?: { name: string };
}): BannerGame | null {
  const game = liveGameOf(me);
  if (game !== null) return game;
  if (typeof me.currentDuosMatchId === "string" && me.currentDuosMatchId.length > 0) {
    return { kind: "duos", id: me.currentDuosMatchId, path: paths.duos(me.currentDuosMatchId) };
  }
  const battlegrounds = battlegroundsGameOf(me);
  if (battlegrounds !== null) return battlegrounds;
  return me.botGame === undefined ? null : { kind: "bot", name: me.botGame.name };
}

/** Tells one banner game from another; the server names no id for a bot's. */
function bannerKeyOf(game: BannerGame): string {
  return game.kind === "bot" ? `bot ${game.name}` : game.path;
}

/** R765, R3207001: re-read every `LIVE_GAME_POLL_SECONDS` while there is one. */
export function useLiveGame(account: Account, read: (token: string) => Promise<MeResponse> = getMe): BannerGame | null {
  const token = account.kind === "ready" ? account.token : null;
  const me = account.kind === "ready" ? account.me : null;
  /** Pair a re-read with its account read so a fresh account read wins. */
  const [polled, setPolled] = useState<{ after: MeResponse; game: BannerGame | null } | null>(null);
  const reader = useRef(read);
  useLayoutEffect(() => {
    reader.current = read;
  }, [read]);

  const game = me === null ? null : polled !== null && polled.after === me ? polled.game : bannerGameOf(me);
  const watched = game === null ? null : bannerKeyOf(game);

  // R5489000: once a read no longer names the last game, it has paid: `announceGamePaid` once per id
  // (a series leaving announces nothing, as a forfeit between games pays nothing). R8982000: a bot's game pays
  // its player too.
  const last = useRef<{ token: string; game: BannerGame | null } | null>(null);
  useEffect(() => {
    if (token === null) {
      last.current = null;
      return;
    }
    if (last.current === null) {
      last.current = { token, game };
      return;
    }
    if (last.current.token !== token) {
      last.current = { token, game };
      return;
    }
    const previous = last.current.game;
    last.current = { token, game };
    if (previous === null) return;
    if (previous.kind === "bot") {
      if (game === null || bannerKeyOf(game) !== bannerKeyOf(previous)) announceBotGamePaid();
      return;
    }
    if (game !== null && game.kind !== "bot" && game.id === previous.id) return;
    if (previous.kind === "series") return;
    announceGamePaid(previous.id);
  }, [token, game]);

  useEffect(() => {
    if (token === null || me === null || watched === null) return;
    let canceled = false;
    // A wake while a read is out would only repeat it.
    let reading = false;
    const check = (): void => {
      if (reading) return;
      reading = true;
      attempt(() => reader.current(token))
        .then(
          (next) => {
            if (!canceled) setPolled({ after: me, game: bannerGameOf(next) });
          },
          () => undefined,
        )
        .finally(() => {
          reading = false;
        });
    };
    // R3205000: nothing expires, so a hidden tab reads nothing; showing it or reconnecting reads at once.
    const stopPolling = pollWhileVisible(check, LIVE_GAME_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      canceled = true;
      stopPolling();
    };
  }, [token, me, watched]);

  return game;
}

export const QUEUE_STORAGE_KEY = "jackioh.play.queued";

/** R3729001: epoch ms, for the banner's clock. */
export const QUEUE_SINCE_KEY = "jackioh.play.queuedSince";

/** R6371000: the Format pick this tab queued with, for the banner; absent reads "all". */
export const QUEUE_FORMAT_KEY = "jackioh.play.queuedFormat";

/** Fired for this tab's writes, which `storage` events do not cover. */
const QUEUE_CHANGED = "jackioh:queue-changed";

/** What this tab may wait in: one of the card game's queues, or Battlegrounds' ranked one. One ticket spans them (R9257000). */
export type WaitingIn = QueueMode | "battlegrounds";

/** The queues whose doors (`/battlegrounds`, `/jlards`) leave the wait's reads to `useQueueFollow`. */
type DoorQueue = "battlegrounds" | "jlards";

function isDoorQueue(mode: WaitingIn): mode is DoorQueue {
  return mode === "battlegrounds" || mode === "jlards";
}

/** R9262002: the wait of a tab whose storage is blocked, in a door's queue alone. */
let unstored: DoorQueue | null = null;

export function readWaiting(): WaitingIn | null {
  const raw = getStored(QUEUE_STORAGE_KEY, sessionStorageOrNull());
  return isQueueMode(raw) || raw === "battlegrounds" ? raw : unstored;
}

/** The card game's queue this tab waits in. */
export function readQueued(): QueueMode | null {
  const waiting = readWaiting();
  return waiting === "battlegrounds" ? null : waiting;
}

/** R6371000: the pick this tab's ticket carries, "all" when none was kept. The server names no ticket's format. */
export function readQueuedFormat(): FormatPick {
  const raw = getStored(QUEUE_FORMAT_KEY, sessionStorageOrNull());
  return isFormatPick(raw) ? raw : FORMAT_ALL;
}

function changed(): void {
  window.dispatchEvent(new Event(QUEUE_CHANGED));
}

/** R3729001: when this tab queued, or null. */
export function readQueuedSince(): number | null {
  const raw = getStored(QUEUE_SINCE_KEY, sessionStorageOrNull());
  if (raw === null || !/^\d+$/u.test(raw)) return null;
  const since = Number(raw);
  return Number.isSafeInteger(since) ? since : null;
}

/**
 * R9565000: the pressed-Leave mark, set while a Leave answered `cancelled: false` waits to learn what became of
 * its ticket. Null when unset; each mark is its own number, so a read knows whether it began after this one. In
 * memory, not storage: the banner remounts on every screen, and a reload loses only the wording.
 */
let leaveMark: number | null = null;
let leaveMarks = 0;

export function readLeaveMark(): number | null {
  return leaveMark;
}

/** R9565000: the server canceled nothing, so the wait goes on until it finds the game or ends as left. */
export function markLeaveTooLate(): void {
  leaveMarks += 1;
  leaveMark = leaveMarks;
  changed();
}

/**
 * R9565000: an account read that still names an open ticket, so this account queued again (another tab or
 * device) and Leave is pressable again. `markAtStart` is `readLeaveMark()` from before the read went out: one
 * already in flight when the mark was set may carry the older answer, and clears nothing.
 */
export function settleLeaveMark(markAtStart: number | null, queued: boolean | undefined): void {
  if (queued !== true || markAtStart === null || markAtStart !== leaveMark) return;
  leaveMark = null;
  changed();
}

/** R765, R3729001 */
export function rememberQueued(mode: WaitingIn, now: number = Date.now(), format: FormatPick = FORMAT_ALL): void {
  // Blocked storage: only `/play` follows the queue (R765).
  const store = sessionStorageOrNull();
  setStored(QUEUE_STORAGE_KEY, mode, store);
  unstored = isDoorQueue(mode) && getStored(QUEUE_STORAGE_KEY, store) !== mode ? mode : null;
  ended = false;
  setStored(QUEUE_FORMAT_KEY, format, store);
  setStored(QUEUE_SINCE_KEY, String(Math.trunc(now)), store);
  leaveMark = null;
  unreachableReads = 0;
  queueUnreachable = false;
  changed();
}

/** Whether the last wait ended with its ticket gone (R897000), which the door says; not kept past the page. */
let ended = false;

/** R3792000: consecutive account reads of the follow that could not reach the server. */
let unreachableReads = 0;

/** R3792000: whether the follow's wait has failed unreachable `LOBBY_UNREACHABLE_AFTER_READS` times in a row. */
let queueUnreachable = false;

function readQueueUnreachable(): boolean {
  return queueUnreachable;
}

function setQueueUnreachable(value: boolean): void {
  if (value === queueUnreachable) return;
  queueUnreachable = value;
  changed();
}

/** R3792000: whether the queue follow's wait cannot reach the server; false on `/play` for a card-game wait, which the lobby watches for itself. */
export function useQueueUnreachable(): boolean {
  return useSyncExternalStore(subscribeQueued, readQueueUnreachable, readQueueUnreachable);
}

export function queueEnded(): boolean {
  return ended;
}

export function forgetQueued(expired = false): void {
  const store = sessionStorageOrNull();
  unstored = null;
  ended = expired;
  removeStored(QUEUE_STORAGE_KEY, store);
  removeStored(QUEUE_SINCE_KEY, store);
  removeStored(QUEUE_FORMAT_KEY, store);
  leaveMark = null;
  unreachableReads = 0;
  queueUnreachable = false;
  changed();
}

function subscribeQueued(onChange: () => void): () => void {
  window.addEventListener(QUEUE_CHANGED, onChange);
  return () => {
    window.removeEventListener(QUEUE_CHANGED, onChange);
  };
}

export function useQueued(): QueueMode | null {
  return useSyncExternalStore(subscribeQueued, readQueued, readQueued);
}

/** R9565000: whether a pressed Leave is waiting on its ticket's fate; Leave is disabled while it is. */
export function useLeaveTooLate(): boolean {
  return useSyncExternalStore(subscribeQueued, readLeaveMark, readLeaveMark) !== null;
}

export function useWaiting(): WaitingIn | null {
  return useSyncExternalStore(subscribeQueued, readWaiting, readWaiting);
}

/**
 * One poll read's verdict for a queue-ticket wait (R897000): `gone` is an explicit
 * `queued: false` of a wait this tab remembers; `live` is `queued: true`, an older server naming
 * nothing (`undefined` never ends a wait), or a pairing the screen follows; `ignore` is a read that
 * says nothing about the ticket (a failed read, or a wait already over). The caller classifies each
 * read and keeps its own follow-up; this hook only counts.
 */
export type QueueTicketRead = "gone" | "live" | "ignore";

/**
 * R765, R897000, R3205000: the ticket-keeping wait both queue screens share. Polls `tick` every
 * `SERIES_POLL_SECONDS` (R8986000: on a worker's ticks), in a hidden tab too (its reads keep the ticket alive against
 * `QUEUE_TICKET_STALE_MS`, R897000), counts explicit `gone` reads in a row, and calls `onEnded`
 * once `QUEUE_ENDED_AFTER_READS` of them meet. A `live` read starts the row over; an `ignore`
 * read leaves it, so a failed read between two gone ones does not break the row. The count belongs
 * to one wait: it starts at zero, and `onEnded` fires once per wait. `isCurrent` is false once the
 * wait stopped (unmounted or inactive), as today's `canceled` flags are: a late answer leaves
 * decided follow-ups alone.
 */
export function useQueueTicketWait(
  active: boolean,
  tick: (isCurrent: () => boolean) => Promise<QueueTicketRead>,
  onEnded: () => void,
): void {
  const ticker = useRef(tick);
  useLayoutEffect(() => {
    ticker.current = tick;
  }, [tick]);
  const ender = useRef(onEnded);
  useLayoutEffect(() => {
    ender.current = onEnded;
  }, [onEnded]);
  /** R897000: consecutive reads saying the ticket is gone. */
  const endedReads = useRef(0);
  const fired = useRef(false);

  useEffect(() => {
    if (!active) return;
    // R897000: each wait counts from zero.
    endedReads.current = 0;
    fired.current = false;
    let canceled = false;
    // A wake while a read is out would only repeat it.
    let reading = false;
    const check = (): void => {
      if (reading) return;
      reading = true;
      attempt(() => ticker.current(() => !canceled))
        .then(
          (read) => {
            if (canceled || fired.current) return;
            if (read === "gone") {
              endedReads.current += 1;
              if (endedReads.current >= QUEUE_ENDED_AFTER_READS) {
                endedReads.current = 0;
                fired.current = true;
                ender.current();
              }
            } else if (read === "live") {
              endedReads.current = 0;
            }
            // `ignore` (a failed read) leaves the row.
          },
          () => undefined,
        )
        .finally(() => {
          reading = false;
        });
    };
    check();
    // R3205000: the wait keeps running in a hidden tab; its reads keep the ticket alive (R897000).
    // R8986000: on a worker's ticks, which hiding the tab does not slow.
    const stopTicks = steadyInterval(check, SERIES_POLL_SECONDS * MS_PER_SECOND);
    const stopWake = pageWake(check);
    return () => {
      canceled = true;
      stopWake();
      stopTicks();
    };
  }, [active]);
}

/**
 * R765: queued away from `/play`, follow the account until it names a game, then announce and go.
 * R897000: `QUEUE_ENDED_AFTER_READS` reads of `queued: false` end the wait. R1754000: unsaved work may
 * hold the move; the banner still offers it.
 */
export function useQueueFollow(path: string, read: (token: string) => Promise<MeResponse> = getMe): LiveGame | null {
  const queued = useWaiting();
  const [found, setFound] = useState<LiveGame | null>(null);
  const reader = useRef(read);
  useLayoutEffect(() => {
    reader.current = read;
  }, [read]);
  // `/play` watches its own queues; Battlegrounds' door leaves its to this.
  const watching = queued !== null && (path !== paths.play || queued === "battlegrounds") && found === null;

  // R3792000: a notice the follow raises, cleared when the wait stops, not only on an answer.
  useEffect(() => {
    if (!watching) {
      unreachableReads = 0;
      setQueueUnreachable(false);
    }
    return () => {
      unreachableReads = 0;
      setQueueUnreachable(false);
    };
  }, [watching]);

  useQueueTicketWait(
    watching,
    (isCurrent) => {
      const token = readSession()?.accessToken ?? readGuest()?.key;
      if (token === undefined) {
        forgetQueued();
        return Promise.resolve<QueueTicketRead>("ignore");
      }
      const mark = readLeaveMark();
      return attempt(() => callWithRenewal(token, (bearer) => reader.current(bearer))).then(
        (answer) => {
          if (!isCurrent()) return "ignore" as QueueTicketRead;
          // R3792000: an answer of any kind proves the server was reached.
          unreachableReads = 0;
          setQueueUnreachable(false);
          if (answer.kind !== "ok") {
            if (answer.kind === "signedOut") {
              forgetQueued();
              return "live" as QueueTicketRead;
            }
            return "ignore" as QueueTicketRead;
          }
          const battlegrounds = readWaiting() === "battlegrounds";
          const game = liveGameOf(answer.value) ?? (battlegrounds ? battlegroundsGameOf(answer.value) : null);
          if (game !== null) {
            const format = readQueued() === "random" ? readQueuedFormat() : FORMAT_ALL;
            forgetQueued();
            if (isDeviceKey(token) && game.kind === "match") noteCasualGame(game.id);
            setFound(format === FORMAT_ALL ? game : { ...game, format });
            return "live" as QueueTicketRead;
          }
          // `undefined` (an older server) never ends a wait.
          const kept = battlegrounds ? answer.value.battlegroundsQueued : answer.value.queued;
          settleLeaveMark(mark, kept);
          return (kept === false ? "gone" : "live") as QueueTicketRead;
        },
        (cause: unknown) => {
          if (!isCurrent()) return "ignore" as QueueTicketRead;
          if (isUnreachableRead(cause)) {
            unreachableReads += 1;
            if (unreachableReads >= LOBBY_UNREACHABLE_AFTER_READS) setQueueUnreachable(true);
          } else {
            // The server answered (a refusal: 4xx): reached, so the count starts again.
            unreachableReads = 0;
            setQueueUnreachable(false);
          }
          return "ignore" as QueueTicketRead;
        },
      );
    },
    () => {
      // R9565000: a wait that ends after a pressed Leave was left, not expired (Battlegrounds' door says which).
      forgetQueued(readLeaveMark() === null);
    },
  );

  // The beat so the "found" status paints before the move (§9.4): one navigation per path.
  const clearFound = useCallback((): void => {
    setFound(null);
  }, []);
  useFoundNavigation(found?.path ?? null, clearFound);

  return found;
}
