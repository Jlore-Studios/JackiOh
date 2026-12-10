// R3576000 and R4691001's waits, import-free so the dev dashboard can take them
// through `apps/admin/src/wire.ts` (its README's one rule): no imports here,
// only these two numbers. `together/config.ts` re-exports them, so the site's
// client keeps its import path and no ruling changes.

/**
 * R3576000: how long a tab stays hidden before it goes quiet, closing its social socket and sending no
 * presence beat, so its server can sleep. Long enough that a glance at another tab keeps the socket.
 */
export const HIDDEN_QUIET_MS = 120_000;

/**
 * R4691001: how long a shown tab goes with no input (a pointer pressed or moved, a key, a wheel, a touch)
 * before it goes quiet as a hidden one does, so a tab left open on a screen nobody uses lets its server
 * sleep. Long enough that reading a screen, or watching a friend list, keeps it.
 */
export const IDLE_QUIET_MS = 600_000;
