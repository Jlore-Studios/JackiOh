// Online-game follow (§9.5, R765); `/api/auth/me` decides it (rule 7; R259). Queue follow is per-tab
// storage; a storage failure means no follow, never a failed queue.

import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";

import {
  LIVE_GAME_POLL_SECONDS,
  MATCH_FOUND_NAV_DELAY_MS,
  QUEUE_ENDED_AFTER_READS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
import { FORMAT_ALL, isFormatPick, type FormatPick } from "@jackioh/shared";
import { announceGamePaid } from "../economy/wallet.ts";
import { getMe, isQueueMode, type MeResponse, type QueueMode } from "./api.ts";
import { pageWake, pollWhileVisible } from "../game/net.ts";
import { callWithRenewal, type Account } from "./gate.ts";
import { navigate, paths } from "./navigate.ts";
import { readSession } from "./session.ts";
import { getStored, removeStored, sessionStorageOrNull, setStored } from "./storage.ts";
import { attempt } from "./errors.ts";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;

export const MATCH_FOUND_STATUS = "Match found! Taking you to your game…";

/** R330: wire mode `bo3` is Conquest (R3728002). */
export const MODE_LABEL: Readonly<Record<QueueMode, string>> = {
  bo1: "Best of 1",
  bo3: "Conquest",
  random: "All random",
};

/** A running match, a Conquest series between games, or a live co-op game (R1566000). */
export type LiveGame = {
  kind: "match" | "series" | "duos";
  id: string;
  path: string;
  /** R6371000: the format the found pairing was queued in, when this tab queued it (the server names none). */
  format?: FormatPick;
};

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

/** The game the menus' banner offers: `liveGameOf`'s, else the live co-op game (§13.8). */
export function bannerGameOf(me: {
  currentMatchId: string | null;
  currentSeriesId?: string | null;
  currentDuosMatchId?: string | null;
}): LiveGame | null {
  const game = liveGameOf(me);
  if (game !== null) return game;
  if (typeof me.currentDuosMatchId === "string" && me.currentDuosMatchId.length > 0) {
    return { kind: "duos", id: me.currentDuosMatchId, path: paths.duos(me.currentDuosMatchId) };
  }
  return null;
}

/** R765, R3207001: re-read every `LIVE_GAME_POLL_SECONDS` while there is one. */
export function useLiveGame(account: Account, read: (token: string) => Promise<MeResponse> = getMe): LiveGame | null {
  const token = account.kind === "ready" ? account.token : null;
  const me = account.kind === "ready" ? account.me : null;
  /** Pair a re-read with its account read so a fresh account read wins. */
  const [polled, setPolled] = useState<{ after: MeResponse; game: LiveGame | null } | null>(null);
  const reader = useRef(read);
  useLayoutEffect(() => {
    reader.current = read;
  }, [read]);

  const game = me === null ? null : polled !== null && polled.after === me ? polled.game : bannerGameOf(me);
  const watched = game?.path ?? null;

  // R5489000: once a read no longer names the last game, it has paid: `announceGamePaid` once per id
  // (a series leaving announces nothing, as a forfeit between games pays nothing).
  const last = useRef<{ token: string; game: LiveGame | null } | null>(null);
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
    if (game !== null && game.id === previous.id) return;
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

export function readQueued(): QueueMode | null {
  const raw = getStored(QUEUE_STORAGE_KEY, sessionStorageOrNull());
  return isQueueMode(raw) ? raw : null;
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

/** R765, R3729001 */
export function rememberQueued(mode: QueueMode, now: number = Date.now(), format: FormatPick = FORMAT_ALL): void {
  // Blocked storage: only `/play` follows the queue (R765).
  const store = sessionStorageOrNull();
  setStored(QUEUE_STORAGE_KEY, mode, store);
  setStored(QUEUE_FORMAT_KEY, format, store);
  setStored(QUEUE_SINCE_KEY, String(Math.trunc(now)), store);
  changed();
}

export function forgetQueued(): void {
  const store = sessionStorageOrNull();
  removeStored(QUEUE_STORAGE_KEY, store);
  removeStored(QUEUE_SINCE_KEY, store);
  removeStored(QUEUE_FORMAT_KEY, store);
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

/**
 * R765: queued away from `/play`, follow the account until it names a game, then announce and go.
 * R897000: `QUEUE_ENDED_AFTER_READS` reads of `queued: false` end the wait. R1754000: unsaved work may
 * hold the move; the banner still offers it.
 */
export function useQueueFollow(path: string, read: (token: string) => Promise<MeResponse> = getMe): LiveGame | null {
  const queued = useQueued();
  const [found, setFound] = useState<LiveGame | null>(null);
  const reader = useRef(read);
  useLayoutEffect(() => {
    reader.current = read;
  }, [read]);
  const watching = queued !== null && path !== paths.play && found === null;
  /** R897000 */
  const endedReads = useRef(0);

  useEffect(() => {
    if (!watching) return;
    // R897000: each wait counts from zero.
    endedReads.current = 0;
    let canceled = false;
    let reading = false;
    const check = (): void => {
      if (reading) return;
      const session = readSession();
      if (session === null) {
        forgetQueued();
        return;
      }
      reading = true;
      attempt(() => callWithRenewal(session.accessToken, (token) => reader.current(token)))
        .then(
          (answer) => {
            if (canceled) return;
            if (answer.kind !== "ok") {
              if (answer.kind === "signedOut") {
                endedReads.current = 0;
                forgetQueued();
              }
              return;
            }
            const game = liveGameOf(answer.value);
            if (game !== null) {
              endedReads.current = 0;
              const format = readQueued() === "random" ? readQueuedFormat() : FORMAT_ALL;
              forgetQueued();
              setFound(format === FORMAT_ALL ? game : { ...game, format });
              return;
            }
            // `undefined` (an older server) never ends a wait.
            if (answer.value.queued === false) {
              endedReads.current += 1;
              if (endedReads.current >= QUEUE_ENDED_AFTER_READS) {
                endedReads.current = 0;
                forgetQueued();
              }
            } else {
              endedReads.current = 0;
            }
          },
          () => undefined,
        )
        .finally(() => {
          reading = false;
        });
    };
    check();
    // R3205000: the queue follow keeps running in a hidden tab; its reads keep the ticket alive (R897000).
    const handle = setInterval(check, SERIES_POLL_SECONDS * MS_PER_SECOND);
    const stopWake = pageWake(check);
    return () => {
      canceled = true;
      stopWake();
      clearInterval(handle);
    };
  }, [watching]);

  useEffect(() => {
    if (found === null) return;
    const timer = setTimeout(() => {
      setFound(null);
      navigate(found.path);
    }, MATCH_FOUND_NAV_DELAY_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [found]);

  return found;
}
