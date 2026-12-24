// #4180: the Chinese card tables, loaded on demand in the client.

import type { loadCardTables } from "../../cards/chinese.ts";

export function install(load: typeof loadCardTables): Promise<void> {
  return load();
}
