// The watch link (#936, B50): `/watch/:matchId?friend=<id>`, the friend whose seat is watched riding
// on the query, and `&coop=1` when the game is a co-op one, drawn on the co-op board (R2881000), or
// `&battlegrounds=1` when it is a Battlegrounds one, drawn on that mode's screens (R9939001). Kept
// apart from `WatchRoute.tsx` so the shell reads it without loading the screen.

import { paths } from "../net/navigate.ts";

const FRIEND_PARAM = "friend";
const COOP_PARAM = "coop";
const BATTLEGROUNDS_PARAM = "battlegrounds";
const ON = "1";

/** The kind of game a watch link opens; a 1v1 where it says neither. */
export type WatchKind = { coop?: boolean; battlegrounds?: boolean };

/** The link a friend row's Watch follows. */
export function watchLink(matchId: string, friendId: string, { coop = false, battlegrounds = false }: WatchKind = {}): string {
  const query = new URLSearchParams({ [FRIEND_PARAM]: friendId });
  if (coop) query.set(COOP_PARAM, ON);
  if (battlegrounds) query.set(BATTLEGROUNDS_PARAM, ON);
  return `${paths.watch(matchId)}?${query.toString()}`;
}

export function watchFriendOf(search: string): string {
  return new URLSearchParams(search).get(FRIEND_PARAM) ?? "";
}

/** R2881000 */
export function watchCoopOf(search: string): boolean {
  return new URLSearchParams(search).get(COOP_PARAM) === ON;
}

/** R9939001 */
export function watchBattlegroundsOf(search: string): boolean {
  return new URLSearchParams(search).get(BATTLEGROUNDS_PARAM) === ON;
}
