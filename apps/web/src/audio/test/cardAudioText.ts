// The sound table from JSON5 text, for tests: the parse the build does (`json5-tables.ts`), then the checks the page does (`soundTables.ts`).

import { parseJson5Table } from "../../../json5-tables.ts";
import { parseCardAudio, withVoiceText, type CatalogTypes } from "../soundTables.ts";
import type { CardAudioTable } from "../types.ts";

/** `parseCardAudio` of JSON5 text, with `voiceText` filled in if given; syntax errors report line and column. */
export function parseCardAudioText(source: string, catalog: CatalogTypes, voiceText?: unknown): CardAudioTable {
  const raw = parseJson5Table("card-audio.json5", source);
  return parseCardAudio(voiceText === undefined ? raw : withVoiceText(raw, voiceText), catalog);
}
