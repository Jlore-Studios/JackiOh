// The online Format pick (R2031000, R6371000): the one this device made last at the Play hub, the private
// lobby, the challenge dialog or the daily, so the next game starts from it, as `playLean.ts` keeps the
// "More cards from" pick. Practice has none. This half reads no engine value, so the shell's challenge
// dialog and toast hold it on a screen that never loads the engine (#778).
//
// It is kept in try/catch'd `localStorage`: blocked storage only means it starts at All sets, and stored
// text that is no pick reads "all".

import { FORMAT_ALL, isFormatPick, type FormatPick } from "@jackioh/shared";
import { getStored, setStored } from "../net/storage.ts";

export const PLAY_FORMAT_KEY = "jackioh.play.format";

export function readPlayFormat(): FormatPick {
  const stored = getStored(PLAY_FORMAT_KEY);
  return isFormatPick(stored) ? stored : FORMAT_ALL;
}

export function writePlayFormat(pick: FormatPick): void {
  // Remembering the pick is a convenience; a refusal costs nothing.
  setStored(PLAY_FORMAT_KEY, pick);
}
