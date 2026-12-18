// The human's last practice board (R417, R508; Classic+ #29 Portal to the Past), kept by the page: a worker
// has no `localStorage`. Storage is untrusted and may be missing: a read that throws or finds anything malformed
// is no board; a write that throws keeps the board before it.

import type { LastBoardCard } from "./protocol.ts";
import { readStoredJson, setStored } from "../net/storage.ts";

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
  setStored(LAST_BOARD_STORAGE_KEY, JSON.stringify(board));
}
