// Room (§9.5, R767), co-op (R2094000) and lobby (R3730006) links, all opening `/lobby/:code`; the server
// validates the mode (R264, rule 7). At boot the link moves to per-tab storage (R632) to survive sign-in
// and the invite page. Sign-in keeps only code and mode (B35); no storage means no link.

import { useEffect } from "react";
import { canonicalCode } from "@jackioh/shared";
import { ROOM_CODE_FORMAT } from "@jackioh/server-config";
import { t } from "../i18n/i18n.ts";
import { isQueueMode, type QueueMode } from "./api.ts";
import type { Account } from "./gate.ts";
import { battlegroundsOpenNow } from "./battlegroundsOpen.ts";
import { battlegroundsLobbyCodeOf, currentPath, lobbyCodeOf, navigate, paths, stripTrailingSlashes } from "./navigate.ts";
import { readStoredJson, removeStored, sessionStorageOrNull, setStored } from "./storage.ts";

const ROOM_PARAM = "room";
const MODE_PARAM = "mode";
const COOP_PARAM = "coop";

export const ROOM_LINK_STORAGE_KEY = "jackioh.play.roomLink";

export const ROOM_LINK_SHARE_TITLE = "Join my JackiOh lobby";

export type RoomLink = { code: string; mode: QueueMode | null };

export function roomLinkPath(code: string, mode: QueueMode): string {
  const query = new URLSearchParams({ [ROOM_PARAM]: code, [MODE_PARAM]: mode });
  return `${paths.play}?${query.toString()}`;
}

/** R3730006 */
export function lobbyLinkPath(code: string): string {
  return paths.lobby(code);
}

export function lobbyLinkUrl(code: string): string {
  return `${window.location.origin}${lobbyLinkPath(code)}`;
}

/** R3730006: canonical, or null. */
function lobbyCodeOfPath(pathname: string): string | null {
  const raw = lobbyCodeOf(stripTrailingSlashes(pathname) || "/");
  return raw === null ? null : canonicalCode(raw, ROOM_CODE_FORMAT);
}

/** R191: invalid room codes yield no link; unrecognized modes are only omitted hints. */
export function roomLinkOf(search: string): RoomLink | null {
  const params = new URLSearchParams(search);
  const raw = params.get(ROOM_PARAM);
  if (raw === null) return null;
  const code = canonicalCode(raw, ROOM_CODE_FORMAT);
  if (code === null) return null;
  const mode = params.get(MODE_PARAM);
  return { code, mode: isQueueMode(mode) ? mode : null };
}

/** Before routing: keep a `/play` link and drop only its room parameters; a lobby path's code too (R3730006). */
export function adoptRoomLink(): boolean {
  if (typeof window === "undefined") return false;
  const lobby = lobbyCodeOfPath(currentPath());
  if (lobby !== null) {
    setStored(ROOM_LINK_STORAGE_KEY, JSON.stringify({ code: lobby, mode: null }), sessionStorageOrNull());
    return true;
  }
  if (currentPath() !== paths.play) return false;
  const url = new URL(window.location.href);
  if (!url.searchParams.has(ROOM_PARAM)) return false;
  const link = roomLinkOf(url.search);
  url.searchParams.delete(ROOM_PARAM);
  url.searchParams.delete(MODE_PARAM);
  try {
    window.history.replaceState(null, "", `${url.pathname}${url.search}${url.hash}`);
  } catch {
    // A sandboxed frame may refuse; the link is still read and kept below.
  }
  if (link === null) return false;
  // Blocked or full storage: the link serves this page load but not a trip through sign-in.
  setStored(ROOM_LINK_STORAGE_KEY, JSON.stringify(link), sessionStorageOrNull());
  return true;
}

/** Consumes neither, so StrictMode gets the same result. */
export function readRoomLink(): RoomLink | null {
  adoptRoomLink();
  return readStoredJson<RoomLink | null>(
    ROOM_LINK_STORAGE_KEY,
    ({ code, mode }) => {
      const canonical = typeof code === "string" ? canonicalCode(code, ROOM_CODE_FORMAT) : null;
      if (canonical === null) return null;
      return { code: canonical, mode: isQueueMode(mode) ? mode : null };
    },
    () => null,
    sessionStorageOrNull(),
  );
}

export function forgetRoomLink(): void {
  removeStored(ROOM_LINK_STORAGE_KEY, sessionStorageOrNull());
}

export const COOP_LINK_STORAGE_KEY = "jackioh.together.coopLink";

/** R2094000: R767's twin, `/together?coop=<CODE>`. */
export function coopLinkPath(code: string): string {
  const query = new URLSearchParams({ [COOP_PARAM]: code });
  return `${paths.together}?${query.toString()}`;
}

/** R2094000, R191 */
export function coopLinkOf(search: string): string | null {
  const params = new URLSearchParams(search);
  const raw = params.get(COOP_PARAM);
  if (raw === null) return null;
  return canonicalCode(raw, ROOM_CODE_FORMAT);
}

/** R2094000: `adoptRoomLink`'s twin for a `/together` link. */
export function adoptCoopLink(): boolean {
  if (typeof window === "undefined") return false;
  if (currentPath() !== paths.together) return false;
  const url = new URL(window.location.href);
  if (!url.searchParams.has(COOP_PARAM)) return false;
  const code = coopLinkOf(url.search);
  url.searchParams.delete(COOP_PARAM);
  try {
    window.history.replaceState(null, "", `${url.pathname}${url.search}${url.hash}`);
  } catch {
    // A sandboxed frame may refuse; the link is still read and kept below.
  }
  if (code === null) return false;
  // Blocked or full storage: the link serves this page load but not a trip through sign-in.
  setStored(COOP_LINK_STORAGE_KEY, JSON.stringify({ code }), sessionStorageOrNull());
  return true;
}

/** R2094000: `readRoomLink`'s twin. */
export function readCoopLink(): string | null {
  adoptCoopLink();
  return readStoredJson<string | null>(
    COOP_LINK_STORAGE_KEY,
    ({ code }) => (typeof code === "string" ? canonicalCode(code, ROOM_CODE_FORMAT) : null),
    () => null,
    sessionStorageOrNull(),
  );
}

export function forgetCoopLink(): void {
  removeStored(COOP_LINK_STORAGE_KEY, sessionStorageOrNull());
}

export const BATTLEGROUNDS_LINK_STORAGE_KEY = "jackioh.battlegrounds.lobbyLink";

/** #9262: a custom lobby's code, kept through sign-in as R3730006 keeps a private lobby's. */
export function keepBattlegroundsLink(code: string): void {
  const canonical = canonicalCode(code, ROOM_CODE_FORMAT);
  if (canonical !== null) setStored(BATTLEGROUNDS_LINK_STORAGE_KEY, JSON.stringify({ code: canonical }), sessionStorageOrNull());
}

function readBattlegroundsLink(): string | null {
  return readStoredJson<string | null>(
    BATTLEGROUNDS_LINK_STORAGE_KEY,
    ({ code }) => (typeof code === "string" ? canonicalCode(code, ROOM_CODE_FORMAT) : null),
    () => null,
    sessionStorageOrNull(),
  );
}

/** Where the link kept in this tab goes: the newest kind of lobby link last, since only a visitor's is kept. */
function keptLobbyPath(): string | null {
  const code = readRoomLink()?.code ?? readCoopLink();
  if (code !== null) return paths.lobby(code);
  const battlegrounds = readBattlegroundsLink();
  return battlegrounds === null ? null : paths.battlegroundsLobby(battlegrounds);
}

/** R767, R2094000, R3730006: opens a kept link once, only for an active account; otherwise it waits. */
export function useKeptLinkOpensLobby(account: Account): void {
  const active = account.kind === "ready" && account.me.profile.status === "active";
  useEffect(() => {
    if (!active) return;
    const path = keptLobbyPath();
    if (path === null) return;
    forgetRoomLink();
    forgetCoopLink();
    removeStored(BATTLEGROUNDS_LINK_STORAGE_KEY, sessionStorageOrNull());
    if (currentPath() !== path) navigate(path, { replace: true });
  }, [active]);
}

/** Not `/[.,;:!?)\]]+$/`: another player's text could make it scan super-linearly (#4009). */
export function stripTrailingPunct(candidate: string): string {
  let end = candidate.length;
  while (end > 0 && ".,;:!?)]".includes(candidate.charAt(end - 1))) end--;
  return candidate.slice(0, end);
}

/** R2094000, R3730006: a message's first room link as a lobby path, never markup. */
export function findRoomLinkInText(text: string, origin: string): { path: string } | null {
  const candidates = text.match(/https?:\/\/[^\s"'<>]+|\/(?:play\?room=|together\?coop=|lobby\/|battlegrounds\/lobby\/)[^\s"'<>]*/g);
  if (candidates === null) return null;
  for (let candidate of candidates) {
    candidate = stripTrailingPunct(candidate);
    let url: URL;
    try {
      url = new URL(candidate, origin);
    } catch {
      continue;
    }
    if (url.origin !== origin) continue;
    const bare = stripTrailingSlashes(url.pathname) || "/";
    if (bare === paths.play) {
      const room = roomLinkOf(url.search);
      if (room !== null) return { path: lobbyLinkPath(room.code) };
    }
    if (bare === paths.together) {
      const coop = coopLinkOf(url.search);
      if (coop !== null) return { path: lobbyLinkPath(coop) };
    }
    const lobby = lobbyCodeOfPath(url.pathname);
    if (lobby !== null) return { path: lobbyLinkPath(lobby) };
    const battlegrounds = battlegroundsLobbyCodeOf(bare);
    const custom = battlegrounds === null || battlegroundsOpenNow() !== true ? null : canonicalCode(battlegrounds, ROOM_CODE_FORMAT);
    if (custom !== null) return { path: paths.battlegroundsLobby(custom) };
  }
  return null;
}

/** A declined share must not silently fall back to the clipboard. */
export async function sendRoomLink(url: string): Promise<"shared" | "copied"> {
  if (typeof navigator.share === "function") {
    await navigator.share({ title: t(ROOM_LINK_SHARE_TITLE), url });
    return "shared";
  }
  await navigator.clipboard.writeText(url);
  return "copied";
}
