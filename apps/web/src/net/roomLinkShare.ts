// The half of lobby links that only a screen loaded on demand calls (`roomLink.ts` has the rest): one found in a
// message, one shared, and a Battlegrounds lobby's kept through sign-in.

import { canonicalCode } from "@jackioh/shared";
import { ROOM_CODE_FORMAT } from "@jackioh/server-config";

import { t } from "../i18n/i18n.ts";
import { battlegroundsOpenNow } from "./battlegroundsOpen.ts";
import { battlegroundsLobbyCodeOf, paths, stripTrailingSlashes } from "./navigate.ts";
import { BATTLEGROUNDS_LINK_STORAGE_KEY, coopLinkOf, lobbyCodeOfPath, lobbyLinkPath, roomLinkOf } from "./roomLink.ts";
import { sessionStorageOrNull, setStored } from "./storage.ts";

export const ROOM_LINK_SHARE_TITLE = "Join my JackiOh lobby";

export function lobbyLinkUrl(code: string): string {
  return `${window.location.origin}${lobbyLinkPath(code)}`;
}

/** #9262: a custom lobby's code, kept through sign-in as R3730006 keeps a private lobby's. */
export function keepBattlegroundsLink(code: string): void {
  const canonical = canonicalCode(code, ROOM_CODE_FORMAT);
  if (canonical !== null) setStored(BATTLEGROUNDS_LINK_STORAGE_KEY, canonical, sessionStorageOrNull());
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
  // No share sheet and no clipboard: reaching `navigator.clipboard` unguarded throws a TypeError whose
  // programmer English the lobby would show raw, so refuse with a worded sentence the lobby looks up in
  // the player's language instead.
  const clipboard = typeof navigator === "undefined" ? undefined : navigator.clipboard;
  if (clipboard === undefined || typeof clipboard.writeText !== "function") {
    throw new Error("Sharing and copying aren't available. Copy the link by hand.");
  }
  await clipboard.writeText(url);
  return "copied";
}
