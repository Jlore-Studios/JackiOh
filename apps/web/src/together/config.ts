// Play together's numbers (#936, SPEC S7, S8). The server's are its own (`crates/server/src/config.rs`,
// read through `@jackioh/server-config`); only the client's pacing is stated here (CLAUDE.md rule 9).

import { PRESENCE_HEARTBEAT_MS, SOCIAL_POLL_MS, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL } from "@jackioh/server-config";

/**
 * Once a heartbeat, the pace a friend's status changes at. The read is the social layer's dearest, so no
 * screen asks faster, and off Play together only while the friends panel is open (`FriendsButton.tsx`) or a
 * private lobby's invite list is shown (`LobbyScreen.tsx`, R8891000).
 */
export const FRIENDS_POLL_MS = PRESENCE_HEARTBEAT_MS;

/**
 * The server's, which the e2e specs wait on too: one read of the unread counts and challenges per tab,
 * however many screens show them (`socialPoll.ts`, #1831). Open chat keeps its own (`CHAT_POLL_MS`).
 */
export { SOCIAL_POLL_MS };

/** R3576000 and R4691001's waits live in the import-free `quiet.ts` (above). */
export { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "./quiet.ts";

/** The watch socket (B50): its reopen wait and tries after an unexpected close. */
export const WATCH_RECONNECT_MS = 2_000;
export const WATCH_RECONNECT_ATTEMPTS = 5;

/**
 * R8491000: the close codes that follow a `forbidden` frame and still read as a drop to retry: a server
 * fault (1011, "internal error"), an upgrade past the account's budget (4429, `ws_server.rs`'s
 * `rate_limited`) and one the account or its network has no room for yet (R9577001). 4401 is the sign-in's (R1115000); 4403, 4404 and any other code are a refusal.
 */
export const WATCH_RETRY_CLOSE_CODES: readonly number[] = [1011, 4429, WS_CLOSE_ACCOUNT_FULL, WS_CLOSE_ADDRESS_FULL];

/** How often a watched game's clock repaints (presentation only, not a SPEC value). */
export const WATCH_CLOCK_TICK_MS = 1_000;

/** #4444: how near the message list's top a scroll-up asks for the earlier page. */
export const CHAT_EARLIER_EDGE_PX = 160;

/** #8887: how far short of the message list's end its reader still counts as at it, and so follows new messages. */
export const CHAT_PIN_TOLERANCE_PX = 8;
