// #4444: the Friends drawer's chunk, owned by the rail button. The drawer (the friends panel,
// the chat panel, the challenge dialog) arrives the first time Friends opens, prefetched when
// pointer or focus shows interest on the rail. Only code is fetched, never game state
// (CLAUDE.md rule 7). This module never value-imports a panel file, so the entry keeps only
// the button, its badge and its polling.

import { makeChunkPrefetch, routeChunk } from "../routes/routeChunk.tsx";
import type { FriendsDrawerProps } from "./FriendsDrawer.tsx";

/** The drawer content, drawn at once when its code is in, else through `lazy()`. */
export const friendsDrawerChunk = routeChunk<FriendsDrawerProps>(() => import("./FriendsDrawer.tsx"));

const warm = makeChunkPrefetch(friendsDrawerChunk, { requireSession: true });

/**
 * #4444: intent on the rail starts the drawer chunk, once per page load. Skipped while the
 * browser asks to save data (#4299), and with no session there is no drawer to open. A
 * failure is the drawer's to report.
 */
export const prefetchFriendsDrawer: () => void = warm.prefetch;

/** Test seam: a new page. */
export const resetFriendsDrawerPrefetchForTests: () => void = warm.resetForTests;
