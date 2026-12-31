// The client's door onto Jlore Jlards' routes (`crates/server/README.md`). Nothing the first load holds imports this
// module (first-load.test.ts).

import { ApiRequestError, apiRequest } from "./api.ts";
import { noteJlardsOpen } from "./jlardsOpen.ts";

const NOT_FOUND = 404;

/** Asks the server, with no session, whether the mode is open. Any answer but a 404 rejects. */
export async function askJlardsOpen(signal?: AbortSignal): Promise<void> {
  try {
    await apiRequest<{ open: true }>("/api/jlards/constants", signal === undefined ? {} : { signal });
    noteJlardsOpen(true);
  } catch (cause) {
    if (!(cause instanceof ApiRequestError) || cause.status !== NOT_FOUND) throw cause;
    noteJlardsOpen(false);
  }
}
