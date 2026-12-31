// The human's last practice board (R417, R508; Classic+ #29 Portal to the Past), kept by the page: a worker
// has no `localStorage`. Storage is untrusted and may be missing: a read that throws or finds anything malformed
// is no board; a write that is not kept clears the board before it (R6915000 pattern).

import type { LastBoardCard } from "./protocol.ts";
import { readStoredJson, removeStored, setStored } from "../net/storage.ts";

export const LAST_BOARD_STORAGE_KEY = "jackioh.practice.lastBoard";

function isCard(value: unknown): value is LastBoardCard {
  if (typeof value !== "object" || value === null) return false;
  const card = value as Record<string, unknown>;
  return typeof card.defId === "string" && typeof card.radiant === "boolean";
}

export function readLastBoard(): LastBoardCard[] {
  return readStoredJson(
    LAST_BOARD_STORAGE_KEY,
    (parsed) => {
      // The helper types an array as a record; the board is the value as stored.
      const board: unknown = parsed;
      return Array.isArray(board) ? board.filter(isCard).map(({ defId, radiant }) => ({ defId, radiant })) : [];
    },
    () => [],
  );
}

export function writeLastBoard(board: readonly LastBoardCard[]): void {
  // Blocked or full storage: a refused write clears the key (a no-op where storage is blocked),
  // so no older entry survives for the next start to deal as a stale board (R6915000 pattern).
  if (!setStored(LAST_BOARD_STORAGE_KEY, JSON.stringify(board))) {
    removeStored(LAST_BOARD_STORAGE_KEY);
  }
}
