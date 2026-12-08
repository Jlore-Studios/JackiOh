// R6063304: a signed-in player's dungeon runs go to the server for their friends (SPEC §15.14): at a run's
// start, after each fight and at its end, the whole run each time, so a send that is skipped or fails is made
// good by the next. Never one that would wake the server: a send waits until the tab's social socket is live
// (`socialPoll.ts`), the newest of each run waiting in memory, and none goes while "Friends can see my
// dungeon runs" is off (R6063303) or past `RUN_SHARE_FILE_BYTES_MAX` (R6063301). The server folds nothing
// and pays nothing for a run; nothing here is a rule (CLAUDE.md rule 7).

import type { RunFile } from "@jackioh/run";

import { withSession } from "../net/gate.ts";
import { putRun, type RunShareSummary, type RunShareUpload } from "../net/runs.ts";
import { readSession } from "../net/session.ts";
import { onSocialLive, socialLive } from "../together/socialPoll.ts";
import { RUN_SHARE_FILE_BYTES_MAX } from "../wire/serverConfig.ts";
import { readRunSharing } from "./sharing.ts";

/**
 * R6063304: a run's id on the server, made from what the device keeps of it: its seed and the moment it
 * started, so the same run keeps its id across reloads. Lowercase letters, digits and a hyphen.
 */
export function runShareId(seed: string, startedAt: number): string {
  return `${seed.toLowerCase()}-${Math.max(0, Math.trunc(startedAt)).toString(36)}`;
}

function bytesOf(value: unknown): number {
  return new TextEncoder().encode(JSON.stringify(value)).length;
}

/** R6063301: the file and summary fit the server's cap, counted as it counts them. */
export function fitsRunShare(file: RunFile, summary: RunShareSummary): boolean {
  return bytesOf(file) + bytesOf(summary) <= RUN_SHARE_FILE_BYTES_MAX;
}

/** The newest upload of each run not sent yet, by run id. */
const waiting = new Map<string, RunShareUpload>();
let sending = false;
let listening: (() => void) | null = null;

/** R6063304, R6063303: a signed-in player who shares runs; a caller builds no upload otherwise. */
export function sharing(): boolean {
  return readSession() !== null && readRunSharing().shareWithFriends;
}

/** One send at a time, oldest run first, while the socket is live; a failed send is dropped. */
function flush(): void {
  if (sending || !socialLive()) return;
  if (!sharing()) {
    waiting.clear();
    return;
  }
  const next = waiting.entries().next();
  if (next.done === true) return;
  const [runId, upload] = next.value;
  waiting.delete(runId);
  sending = true;
  void withSession((token) => putRun(token, runId, upload))
    .catch(() => undefined)
    .finally(() => {
      sending = false;
      flush();
    });
}

/** R6063304: sends `upload` as run `runId`'s whole, now if the socket is live, else when it turns live. */
export function shareRun(runId: string, upload: RunShareUpload): void {
  if (!sharing()) {
    waiting.clear();
    return;
  }
  // R6063301: a run past the cap stays on the device; its friends keep what was last sent.
  if (!fitsRunShare(upload.file, upload.summary)) return;
  waiting.set(runId, upload);
  listening ??= onSocialLive(flush);
  flush();
}

/** Test seam: forgets what waits and stops listening. */
export function resetRunShareForTests(): void {
  waiting.clear();
  sending = false;
  listening?.();
  listening = null;
}
