// The inbox's numbers (R3729002, rule 9). The server's are read through `@jackioh/server-config`; only the
// client's pacing and its own keeping are stated here.

import { DUOS_ROOM_TTL_MS } from "@jackioh/server-config";

export const INBOX_POLL_MS = 60_000;

/** The least time between two unforced reads: a screen mounting the bell or a social read landing asks no oftener. An answer or the panel opening reads at once. */
export const INBOX_MIN_GAP_MS = 30_000;

/** How long a friend's lobby invite stays: as long as its room lives. The `lobbyInvite` frame carries no expiry. */
export const INBOX_INVITE_KEEP_MS = DUOS_ROOM_TTL_MS;

export const INBOX_SEEN_KEY = "jackioh.inbox.seen";

export const INBOX_SEEN_MAX = 100;

/** How often an open inbox and the bell redraw a challenge's time left (a challenge lives two minutes). */
export const INBOX_TICK_MS = 1_000;

export const SECONDS_PER_MINUTE = 60;
export const INBOX_CLOCK_DIGITS = 2;

/** R4039001: whether the player turned desktop notifications on ("on"); the browser's permission must be granted too. This device's, never the server's. */
export const DESKTOP_NOTIFY_KEY = "jackioh.inbox.desktop";
