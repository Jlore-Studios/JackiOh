// One wording for how far behind a live game a watcher sits (#10475): the compact badge on a live watch,
// the loading line before it joins, and the note on the account and together pages that explains watching
// to the watched. A leaf beside `countWords.ts` (its header says why not inside it): the number comes from
// `SPECTATE_DELAY_MS`, in the reader's digits. The language is read at call time, never at module scope.

import { SPECTATE_DELAY_MS } from "@jackioh/server-config";

import { formatNumber, t } from "../i18n/i18n.ts";
import { MS_PER_SECOND } from "./clockConstants.ts";

/** The watch delay in whole seconds: the one number all three wordings share, each formatted in the reader's digits (#6812). */
function watchDelaySeconds(): number {
  return Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND);
}

/** The compact badge on a live watch. */
export function watchDelayBadge(): string {
  return t("{seconds} s behind", { seconds: formatNumber(watchDelaySeconds()) });
}

/** The loading line before a watch joins. */
export function watchDelayHint(): string {
  return t("What you watch runs {seconds} seconds behind the game.", { seconds: formatNumber(watchDelaySeconds()) });
}

/** The note that tells a watched player their friends may always watch. */
export function watchedNote(): string {
  return t(
    "Your friends can always watch your online games, {seconds} seconds behind. To stop someone watching, remove them as a friend or block them.",
    { seconds: formatNumber(watchDelaySeconds()) },
  );
}
