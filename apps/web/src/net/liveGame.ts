// Client-side online-game follow (SPEC §9.5, R765); the server's `/api/auth/me` decides it (CLAUDE.md rule 7;
// `currentSeriesId`, R259). Queue follow is per-tab session storage; a storage failure means no follow, never a failed queue.

import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";

import {
  LIVE_GAME_POLL_SECONDS,
  MATCH_FOUND_NAV_DELAY_MS,
  QUEUE_ENDED_AFTER_READS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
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

/** What a screen says the moment a pairing lands, before it takes the player there. */
export const MATCH_FOUND_STATUS = "Match found! Taking you to your game…";

/** R330 calls wire mode `bo3` Conquest. `/play` names its modes by it, and the shell's queue banner (R3728002). */
export const MODE_LABEL: Readonly<Record<QueueMode, string>> = {
  bo1: "Best of 1",
  bo3: "Conquest",
  random: "All random",
};

/** A running match, a Conquest series between games, or a live co-op game (R1566000). */
export type LiveGame = { kind: "match" | "series" | "duos"; id: string; path: string };

/**
 * The board, else (between a series' games) the series screen, else nowhere. A co-op game is no
 * pairing (R1566000): what a queue or the hub follows leaves it out.
 */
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

/** R765, R3207001: the live game `account` names (a co-op one included), read again every `LIVE_GAME_POLL_SECONDS` while there is one. */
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

  // R5489000: the game this hook last returned for the signed-in account. When a later account read no
  // longer names it — no game, another match, or the series screen between Conquest games — the game has
  // paid (a series forfeited between games pays nothing, so a series-kind game leaving announces nothing),
  // and the menus read the wallet, the ranks and the proficiency again (`announceGamePaid`, once per id).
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
    // A wake while a read is out would only repeat it; each effect run counts its own.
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
    // R3205000: the banner holds no place the server expires, so a hidden tab reads nothing; a throttled
    // tab's interval stalls, and showing the tab (or the network coming back) reads the account again at once.
    const stopPolling = pollWhileVisible(check, LIVE_GAME_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      canceled = true;
      stopPolling();
    };
  }, [token, me, watched]);

  return game;
}

/** Where this tab remembers the mode it queued in, while it waits to be paired. */
export const QUEUE_STORAGE_KEY = "jackioh.play.queued";

/** R3729001: where this tab remembers when it queued, in epoch milliseconds, for the banner's clock. */
export const QUEUE_SINCE_KEY = "jackioh.play.queuedSince";

/** Fired for this tab's writes, which `storage` events do not cover. */
const QUEUE_CHANGED = "jackioh:queue-changed";

/** The mode this tab is queued in, or null. */
export function readQueued(): QueueMode | null {
  const raw = getStored(QUEUE_STORAGE_KEY, sessionStorageOrNull());
  return isQueueMode(raw) ? raw : null;
}

function changed(): void {
  window.dispatchEvent(new Event(QUEUE_CHANGED));
}

/** R3729001: the moment this tab queued (`QUEUE_SINCE_KEY`), or null when none is kept or the value is no moment. */
export function readQueuedSince(): number | null {
  const raw = getStored(QUEUE_SINCE_KEY, sessionStorageOrNull());
  if (raw === null || !/^\d+$/u.test(raw)) return null;
  const since = Number(raw);
  return Number.isSafeInteger(since) ? since : null;
}

/** R765: remember this tab's queue, and when it began (R3729001), so a pairing can follow it. */
export function rememberQueued(mode: QueueMode, now: number = Date.now()): void {
  // Blocked storage: only `/play` follows the queue (R765).
  const store = sessionStorageOrNull();
  setStored(QUEUE_STORAGE_KEY, mode, store);
  setStored(QUEUE_SINCE_KEY, String(Math.trunc(now)), store);
  changed();
}

export function forgetQueued(): void {
  const store = sessionStorageOrNull();
  removeStored(QUEUE_STORAGE_KEY, store);
  removeStored(QUEUE_SINCE_KEY, store);
  changed();
}

function subscribeQueued(onChange: () => void): () => void {
  window.addEventListener(QUEUE_CHANGED, onChange);
  return () => {
    window.removeEventListener(QUEUE_CHANGED, onChange);
  };
}

/** The mode this tab is queued in, re-rendering the caller whenever it changes. */
export function useQueued(): QueueMode | null {
  return useSyncExternalStore(subscribeQueued, readQueued, readQueued);
}

/**
 * R765: while this tab is queued and away from `/play`, follow the account until it names a game, then
 * forget the queue and announce the pairing for `MATCH_FOUND_NAV_DELAY_MS` before going there. R897000:
 * `QUEUE_ENDED_AFTER_READS` reads in a row of `queued: false` forget the queue, so an expired ticket ends
 * the wait. R1754000: unsaved work may hold the move; nothing waits on it, and the banner still offers it.
 */
export function useQueueFollow(path: string, read: (token: string) => Promise<MeResponse> = getMe): LiveGame | null {
  const queued = useQueued();
  const [found, setFound] = useState<LiveGame | null>(null);
  const reader = useRef(read);
  useLayoutEffect(() => {
    reader.current = read;
  }, [read]);
  const watching = queued !== null && path !== paths.play && found === null;
  /** R897000: consecutive reads saying the ticket is gone. */
  const endedReads = useRef(0);

  useEffect(() => {
    if (!watching) return;
    // R897000: each wait counts its own reads in a row from nothing, as /play's watch does.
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
              forgetQueued();
              setFound(game);
              return;
            }
            // Explicit `false` only: `undefined` (an older server, or a test stub) never ends a wait.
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
