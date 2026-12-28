// Downloading a replay as JSON (#1141, R1141000) for a bug report, packed where the browser can (R5124000).
// Only views leave (R768, rule 7), no account (R513000), and nothing is uploaded or kept. It opens again
// (#1160); a co-op file is `duos/download.ts`'s (R1242000).

import { CATALOG_VERSION, versionNameFrom } from "@jackioh/cards";
import type { ReplayStep } from "@jackioh/engine";

import type { SeatPortraits } from "../game/contract.ts";
import type { OnlineReplayListing } from "../net/api.ts";
import type { PracticeReplaySummary } from "../practice/protocol.ts";
import { REPLAY_GIF_REVOKE_MS, REPLAY_JSON_MAX_BYTES, REPLAY_JSON_MAX_STEPS } from "./config.ts";
import { NOT_A_REPLAY, TOO_BIG, UNSUPPORTED, canPack, packedReplay, replayText, unpackedReplay } from "./pack.ts";
import { ReplayFailure, seatPortraitsOf } from "./source.ts";
import type { ReplaySource } from "./source.ts";
import { createStepCache, loadClip } from "./steps.ts";
import { isRecord } from "../wire/json.ts";

export const REPLAY_JSON_FORMAT = "jackioh-replay";
/** R2532000: 3 since the v0.5 retcon (#2532), its versions named by `VERSIONS_SCHEME`; R3631001: 4 since the v0.5.13 retcon (#3631). */
export const REPLAY_JSON_VERSION = 4;
/** R1371000: the version a file written before the version retcon carries; its catalog is an old name. */
export const REPLAY_JSON_UNMARKED_VERSION = 1;

/** The game a file is of: a practice game by its number on the device, an online match by its id. */
export type ReplayJsonGame = Pick<PracticeReplaySummary, "endedAt" | "result" | "turns" | "steps" | "portraits"> &
  ({ kind: "practice"; game: number } | { kind: "online"; matchId: string; mode: OnlineReplayListing["mode"]; seat: OnlineReplayListing["seat"] });

export type ReplayJson = {
  format: typeof REPLAY_JSON_FORMAT;
  version: typeof REPLAY_JSON_VERSION;
  catalogVersion: string;
  /** Epoch ms. */
  savedAt: number;
  game: ReplayJsonGame;
  steps: ReplayStep[];
};

/** A practice row's facts, named one by one so a field the listing gains is never carried by accident. */
export function practiceGame(row: PracticeReplaySummary): ReplayJsonGame {
  const { game, endedAt, result, turns, steps, portraits } = row;
  return { kind: "practice", game, endedAt, result, turns, steps, portraits };
}

/** An online row's facts, without the opponent's name or profile id. */
export function onlineGame(row: OnlineReplayListing): ReplayJsonGame {
  const { matchId, mode, seat, endedAt, result, turns, steps, portraits } = row;
  return { kind: "online", matchId, mode, seat, endedAt, result, turns, steps, portraits };
}

/** Every step of `source`; rejects with the first page's `ReplayFailure`. */
export function allSteps(source: ReplaySource): Promise<ReplayStep[]> {
  return loadClip(createStepCache(source), 0, source.total - 1);
}

export async function replayJsonFile(game: ReplayJsonGame, source: ReplaySource, savedAt: number): Promise<File> {
  const json: ReplayJson = {
    format: REPLAY_JSON_FORMAT,
    version: REPLAY_JSON_VERSION,
    catalogVersion: CATALOG_VERSION,
    savedAt,
    game,
    steps: await allSteps(source),
  };
  return replayFile(json, game.kind === "practice" ? `jackioh-replay-practice-${String(game.game)}` : `jackioh-replay-${game.matchId}`);
}

/** The file: packed and gzipped (`.json.gz`) where the browser can, else plain `.json`; never rejects. */
export function replayFile(json: { steps: readonly unknown[] }, name: string): Promise<File> {
  const plain = (): File => new File([JSON.stringify(json)], `${name}.json`, { type: "application/json" });
  if (!canPack()) return Promise.resolve(plain());
  return packedReplay(json).then((bytes) => new File([bytes], `${name}.json.gz`, { type: "application/gzip" }), plain);
}

export function downloadFile(file: File): void {
  const url = URL.createObjectURL(file);
  const link = document.createElement("a");
  link.href = url;
  link.download = file.name;
  document.body.append(link);
  link.click();
  link.remove();
  window.setTimeout(() => {
    URL.revokeObjectURL(url);
  }, REPLAY_GIF_REVOKE_MS);
}

export { NOT_A_REPLAY, TOO_BIG, UNSUPPORTED };
export const OTHER_PATCH = "This replay file is from another patch and can't be opened here.";

/** The file's JSON object, packed steps rebuilt under `steps`, held to the cap before and after unzip. */
export async function readReplayJsonFile(file: File): Promise<Record<string, unknown>> {
  if (file.size > REPLAY_JSON_MAX_BYTES) throw new ReplayFailure("error", TOO_BIG);
  const text = await replayText(new Uint8Array(await file.arrayBuffer()));
  if (text.length > REPLAY_JSON_MAX_BYTES) throw new ReplayFailure("error", TOO_BIG);
  let json: unknown;
  try {
    json = JSON.parse(text);
  } catch {
    throw new ReplayFailure("error", NOT_A_REPLAY);
  }
  if (!isRecord(json)) throw new ReplayFailure("error", NOT_A_REPLAY);
  return unpackedReplay(json);
}

/** A 1v1 or Duos header: `UNSUPPORTED` unless `format` and a known version, `OTHER_PATCH` unless this catalog. */
export function checkReplayHeader(json: Record<string, unknown>, format: string, unmarked: number, current: number): void {
  // R2532000: the file's version is the scheme its catalog is named by, read through `aliases.json`.
  const scheme = json.version;
  if (json.format !== format || typeof scheme !== "number" || !Number.isInteger(scheme) || scheme < unmarked || scheme > current) {
    throw new ReplayFailure("error", UNSUPPORTED);
  }
  const played = typeof json.catalogVersion === "string" ? versionNameFrom(scheme, json.catalogVersion) : json.catalogVersion;
  if (played !== CATALOG_VERSION) throw new ReplayFailure("error", OTHER_PATCH);
}

/**
 * A file's steps (#1160), or a `ReplayFailure` saying why not (a file from a newer build is refused as a
 * stale one is, since its views may differ). The file is untrusted, so it is held to the caps before its text is
 * read and again before its steps are kept. A step is checked only for its index, a turn that never goes back
 * and an object view: the catalog gate makes that enough, and the page enforces no rules (rule 7).
 */
export function replayStepsOf(json: Record<string, unknown>): ReplayStep[] {
  checkReplayHeader(json, REPLAY_JSON_FORMAT, REPLAY_JSON_UNMARKED_VERSION, REPLAY_JSON_VERSION);
  const { steps } = json;
  if (!Array.isArray(steps) || steps.length === 0) throw new ReplayFailure("error", NOT_A_REPLAY);
  if (steps.length > REPLAY_JSON_MAX_STEPS) throw new ReplayFailure("error", TOO_BIG);
  const checked: ReplayStep[] = [];
  let turn = 0;
  for (const [index, step] of (steps as unknown[]).entries()) {
    if (!isRecord(step) || step.step !== index || !isRecord(step.view)) throw new ReplayFailure("error", NOT_A_REPLAY);
    if (typeof step.turn !== "number" || !Number.isInteger(step.turn) || step.turn < turn) throw new ReplayFailure("error", NOT_A_REPLAY);
    turn = step.turn;
    checked.push({ step: index, turn, view: step.view as ReplayStep["view"] });
  }
  return checked;
}

/** R3976000: the file's `game.portraits`, untrusted: null when absent or unknown. */
export function replayPortraitsOf(json: Record<string, unknown>): SeatPortraits | null {
  return isRecord(json.game) ? seatPortraitsOf(json.game.portraits) : null;
}
