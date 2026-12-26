// An effects table from JSON5 text, for tests: the parse the build does (`json5-tables.ts`), then the checks the page does (`tables.ts`).

import type { CardDefs } from "@jackioh/shared";

import { parseJson5Table } from "../../../../json5-tables.ts";
import { parseFxCardTable, type FxCardEntry } from "../tables.ts";

/** `parseFxCardTable` of the JSON5 text of `fx/cards/<file>`. */
export function parseFxCardText(file: string, source: string, catalog?: Readonly<CardDefs>): ReadonlyMap<string, FxCardEntry> {
  return parseFxCardTable(file, parseJson5Table(`fx/cards/${file}`, source), catalog);
}
