// The Jlore wallet as every screen of the tab shows it (#1659, part of #1651; §14.1, §14.3). Rule 7: the
// server owns the balance; this keeps the last answer for this session's token, never a sum, and a failed read
// leaves what was known. R3206000: reads go through `getWallet`'s window (`READ_CACHE_FRESH_MS`); a paid result
// drops what the payout changed, reads at once and has the owned cosmetics read again (R4780000).

import { useEffect, useSyncExternalStore } from "react";

import { forgetOwnedCosmetics } from "../cards/ownedFullArt.ts";
import { reloadOwnProficiency } from "../cards/proficiencySync.ts";
import { forgetPaidReads, getWallet } from "../net/api.ts";
import { attempt } from "../net/errors.ts";
import { readSession } from "../net/session.ts";
import { isRecord } from "../wire/json.ts";

/** Fired by `announceWallet`; its `detail` is the balance a server answer gave, or absent. */
const WALLET_CHANGED = "jackioh:wallet-changed";

/** `net/navigate.ts` fires it after every `navigate`; the store reads again unless still fresh (R3206000). */
const NAVIGATED = "jackioh:navigated";

/** The last answer, and the session token it was the answer for: another token never sees it. */
let known: { token: string; jlore: number } | null = null;

/** The token a read is out for, and which read it is: only the latest read, or a newer answer, wins. */
let inflight: string | null = null;
let latest = 0;

const listeners = new Set<() => void>();

function subscribe(onChange: () => void): () => void {
  listeners.add(onChange);
  return () => {
    listeners.delete(onChange);
  };
}

function remember(token: string, jlore: number): void {
  latest += 1;
  inflight = null;
  if (known?.token === token && known.jlore === jlore) return;
  known = { token, jlore };
  for (const listener of [...listeners]) listener();
}

/** `again` replaces a read already out, which a later change may have outdated (R3206000: fresh sends none). */
function read(token: string, again: boolean): void {
  if (!again && inflight === token) return;
  latest += 1;
  const mine = latest;
  inflight = token;
  const failed = (): void => {
    if (mine === latest) inflight = null;
  };
  // An answer that is not a balance is a failed read, as a refusal is.
  attempt(() => getWallet(token)).then((answer: unknown) => {
    if (!isRecord(answer) || typeof answer.jlore !== "number" || !Number.isFinite(answer.jlore)) return failed();
    if (mine === latest) remember(token, answer.jlore);
  }, failed);
}

/**
 * With `jlore`, a server answer's balance, shown at once; with none (a level or quest paid), each pill reads
 * again. R3206000: the kept reads the payout changed are dropped first (`forgetPaidReads`), or that read would
 * be answered from the balance kept before it, and the owned cosmetics are read again (`forgetOwnedCosmetics`,
 * R4780000).
 */
export function announceWallet(jlore?: number): void {
  if (typeof window === "undefined") return;
  if (typeof jlore !== "number" || !Number.isFinite(jlore)) {
    const token = readSession()?.accessToken;
    if (token !== undefined) forgetPaidReads(token);
    // R4780000: a Fleet level the game reached paid a cosmetic (R3335001): the mounted providers read what the
    // account owns again, after the kept read above is dropped.
    forgetOwnedCosmetics();
  }
  window.dispatchEvent(new CustomEvent<number | undefined>(WALLET_CHANGED, { detail: jlore }));
}

/**
 * The games whose pay the menus already announced, by id, so two banners (or a board and a menu) announce once
 * per page (R5489000).
 */
const announcedGameIds = new Set<string>();

/**
 * R5489000: a game that paid and is gone from the account read (a series forfeited between games pays nothing,
 * so `net/liveGame.ts` never announces one): the wallet (R4977000) and card proficiency (`reloadOwnProficiency`,
 * R5231000) read again, once per game.
 */
export function announceGamePaid(gameId: string): void {
  if (announcedGameIds.has(gameId)) return;
  announcedGameIds.add(gameId);
  announceWallet();
  reloadOwnProficiency();
}

/**
 * R5489000, R8982000: a game the player's bot was in is gone from the account read, and it paid the account. The
 * read names no id for it, so nothing is remembered: each one that ends reads the wallet and proficiency again.
 */
export function announceBotGamePaid(): void {
  announceWallet();
  reloadOwnProficiency();
}

/**
 * R5489000: hears every wallet announcement (`announceWallet`'s `WALLET_CHANGED`, with a balance or
 * without), so the Play screen reads both ladders' ranks again once a game has paid. Answers the function
 * that stops hearing it.
 */
export function onWalletAnnounced(listener: () => void): () => void {
  window.addEventListener(WALLET_CHANGED, listener);
  return () => {
    window.removeEventListener(WALLET_CHANGED, listener);
  };
}

export function useWallet(token: string | null): number | null {
  const jlore = useSyncExternalStore(
    subscribe,
    () => (known !== null && known.token === token ? known.jlore : null),
    () => null,
  );

  useEffect(() => {
    if (token === null) return;
    read(token, false);
    const again = (): void => {
      read(token, true);
    };
    const onChanged = (event: Event): void => {
      const detail: unknown = (event as CustomEvent<unknown>).detail;
      if (typeof detail === "number" && Number.isFinite(detail)) remember(token, detail);
      else again();
    };
    const onVisible = (): void => {
      if (document.visibilityState === "visible") again();
    };
    window.addEventListener(NAVIGATED, again);
    window.addEventListener(WALLET_CHANGED, onChanged);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.removeEventListener(NAVIGATED, again);
      window.removeEventListener(WALLET_CHANGED, onChanged);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [token]);

  return jlore;
}

export function __resetWalletForTests(): void {
  known = null;
  inflight = null;
  latest += 1;
  announcedGameIds.clear();
}
