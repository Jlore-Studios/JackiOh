// Fixture responses for the collection screen's tests and component spec (#1307), as the server's
// JSON. No number a test reads is a shipped one, so one found on screen is the response's value.

import { SHIPPED_SETS, newestShippedSet } from "@jackioh/shared";

import type { CollectionResponse, QuestsResponse, TrackView, TracksResponse } from "../net/api.ts";
import { COLLECTED_DEFS } from "./collection.ts";

export function collectionOwning(ids: readonly string[]): CollectionResponse {
  return { catalogVersion: "test", entries: ids.map((cardId) => ({ cardId, quantity: 1 })) };
}

export function fullCollection(): CollectionResponse {
  return collectionOwning(COLLECTED_DEFS.map((def) => def.id));
}

export function track(over: Partial<TrackView> = {}): TrackView {
  return {
    setId: "Core",
    level: 1,
    xp: 0,
    levelXp: 100,
    xpToNext: 100,
    nextRewards: { jlore: 40, setPacks: 0, cardTokens: 0 },
    rewardsClaimed: 0,
    unlocked: false,
    ...over,
  };
}

export function tracksOf(): TracksResponse {
  return {
    tracks: SHIPPED_SETS.map((setId) =>
      setId === newestShippedSet()
        ? track({
            setId,
            level: 7,
            xp: 2150,
            levelXp: 700,
            xpToNext: 650,
            nextRewards: { jlore: 25, setPacks: 2, cardTokens: 3 },
            rewardsClaimed: 7,
            unlocked: true,
          })
        : track({ setId }),
    ),
  };
}

export function questsHeld(): QuestsResponse {
  return {
    quests: [{ questId: "win-3", title: "Win 3 games", progress: 1, target: 3, jlore: 80, xp: 4000, arrivedAt: 0 }],
    nextDueAt: null,
  };
}
