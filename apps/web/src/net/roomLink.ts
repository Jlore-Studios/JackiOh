// Room (§9.5, R767), co-op (R2094000) and lobby (R3730006) links, all opening `/lobby/:code`; the server
// validates the mode (R264, rule 7). At boot the link moves to per-tab storage (R632) to survive sign-in
// and the invite page. Sign-in keeps only code and mode (B35); no storage means no link. The first load holds this
// file: a link found in a message, shared or kept by a screen is `roomLinkShare.ts`'s.

import { useEffect } from "react";
import { canonicalCode } from "@jackioh/shared";
import { ROOM_CODE_FORMAT } from "@jackioh/server-config";
import { isQueueMode, type QueueMode } from "./api.ts";
import type { Account } from "./gate.ts";
import { currentPath, lobbyCodeOf, navigate, paths, stripTrailingSlashes } from "./navigate.ts";
import { getStored, readStoredJson, removeStored, sessionStorageOrNull, setStored } from "./storage.ts";

const ROOM_PARAM = "room";
const MODE_PARAM = "mode";
const COOP_PARAM = "coop";

export const ROOM_LINK_STORAGE_KEY = "jackioh.play.roomLink";

export type RoomLink = { code: string; mode: QueueMode | null };

export function roomLinkPath(code: string, mode: QueueMode): string {
  const query = new URLSearchParams({ [ROOM_PARAM]: code, [MODE_PARAM]: mode });
  return `${paths.play}?${query.toString()}`;
}

/** R3730006 */
export function lobbyLinkPath(code: string): string {
  return paths.lobby(code);
}

/** R3730006: canonical, or null. */
export function lobbyCodeOfPath(pathname: string): string | null {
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

export function forgetBattlegroundsLink(): void {
  removeStored(BATTLEGROUNDS_LINK_STORAGE_KEY, sessionStorageOrNull());
}

/** Where the link kept in this tab goes. */
function keptLobbyPath(): string | null {
  const code = readRoomLink()?.code ?? readCoopLink();
  if (code !== null) return paths.lobby(code);
  const kept = canonicalCode(getStored(BATTLEGROUNDS_LINK_STORAGE_KEY, sessionStorageOrNull()) ?? "", ROOM_CODE_FORMAT);
  return kept === null ? null : paths.battlegroundsLobby(kept);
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
    forgetBattlegroundsLink();
    if (currentPath() !== path) navigate(path, { replace: true });
  }, [active]);
}
