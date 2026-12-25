// The inbox's numbers (R3729002, rule 9). The server's are read through `@jackioh/server-config`; only the
// client's pacing and its own keeping are stated here.

import { DUOS_ROOM_TTL_MS } from "@jackioh/server-config";

export const INBOX_POLL_MS = 60_000;

/**
 * The least time between two unforced reads of them: a screen that mounts the bell, or a social read that
 * lands, asks no oftener than this. A change of the player's own (an answer, the panel opening) reads at once,
 * and so does a changed `dailyWaiting`, for the daily list alone (R9213000).
 */
export const INBOX_MIN_GAP_MS = 30_000;

/**
 * How long a friend's lobby invite stays in the inbox: as long as the room it names lives. The `lobbyInvite`
 * frame carries no expiry, and the server answers a lapsed room with its own words when it is opened.
 */
export const INBOX_INVITE_KEEP_MS = DUOS_ROOM_TTL_MS;

export const INBOX_SEEN_KEY = "jackioh.inbox.seen";

/** The most seen replays kept; the server lists at most 50, so the oldest marks go first. */
export const INBOX_SEEN_MAX = 100;

/** How often an open inbox and the bell redraw a challenge's time left (a challenge lives two minutes). */
export const INBOX_TICK_MS = 1_000;

/**
 * R4039001: where this browser keeps whether the player turned desktop notifications on ("on"); the browser's own
 * permission must be granted too. A setting of this device's, never the server's.
 */
export const DESKTOP_NOTIFY_KEY = "jackioh.inbox.desktop";
