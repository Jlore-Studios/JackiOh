// A match socket's state in a player's words: the match bar's, the Duos screen's (whose DuosConnection names the same six states, #2644, R3767000) and the watch screen's (#7099).

import { formatNumber, t } from "../i18n/i18n.ts";
import type { ConnectionState, SocketsFull } from "./net.ts";

/** A connection state in a player's words, for the match bar and the wait before the board. */
export function connectionWords(state: ConnectionState): string {
  switch (state) {
    case "open":
      return t("Connected");
    case "connecting":
      return t("Connecting…");
    case "reconnecting":
      return t("Reconnecting…");
    case "refused":
      return t("This match isn't available");
    case "closed":
      return t("Disconnected");
    case "elsewhere":
      return t("This game is open in another tab or on another device");
  }
}

/** R9577001: why the server has no room for this seat's socket yet, and what a player can do; the client keeps trying meanwhile. */
export function fullWords(full: SocketsFull): string {
  return full === "account"
    ? t("Too many tabs or devices are connected to your account. Close one and this game connects by itself.")
    : t("Too many players are connected from your network right now. Still trying; another network, such as mobile data, may work.");
}

/** The server's `watchers {count}` frame in a player's words, shared by the 1v1 and Duos status lines (#7124): the count in the reader's digits. */
export function watchersWords(count: number): string {
  return count === 1 ? t("A friend is watching") : t("{count} friends are watching", { count: formatNumber(count) });
}

/** The watch socket's states: the match socket's minus the mid-game ones, since a watcher only opens, waits or gives up — plus R7241000's `elsewhere`, when another tab or device took the watch. */
export type WatchConnection = "connecting" | "open" | "closed" | "refused" | "elsewhere";

/**
 * The connection in a watcher's words: `connecting` is the first open until a drop is seen (#7038).
 * The four shared labels come from `connectionWords`, so one module owns them (#7099); only the
 * refusal keeps its own watch wording, which differs from the match screen's.
 */
export function watchConnectionWords(connection: WatchConnection, everDropped: boolean): string {
  switch (connection) {
    case "open":
      return connectionWords("open");
    case "connecting":
      return everDropped ? connectionWords("reconnecting") : connectionWords("connecting");
    case "closed":
      return connectionWords("closed");
    case "refused":
      return t("This game can't be watched");
    case "elsewhere":
      return connectionWords("elsewhere");
  }
}
