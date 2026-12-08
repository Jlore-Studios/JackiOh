// Friends' dungeon runs' routes (SPEC §15.14, R6063300–R6063302). The server keeps what the owner's client
// sent and folds nothing; the reader's browser folds a run's file with the run crate (CLAUDE.md rule 7).
// Every answer is read as untrusted: a row the client cannot read is left out.

import type { RunFile } from "@jackioh/run";

import { apiRequest } from "./api.ts";
import { withSession } from "./gate.ts";
import type { PlayerRef } from "./social.ts";
import { isRecord } from "../wire/json.ts";

/** R6063300: the few numbers a friend's list shows, as the owner's own fold read them. */
export type RunShareSummary = {
  rowReached: number;
  hp: number;
  maxHp: number;
  score: number;
  cursePoints: number;
  /** The run's phase (`RunPhase["phase"]`): `won` and `dead` are over. */
  phase: string;
  /** The enemy's name while the run stands on a fight, else null. */
  enemy: string | null;
};

/** `PUT /api/runs/:runId`'s body: the run whole, written over what was kept. */
export type RunShareUpload = {
  seed: string;
  daily: boolean;
  catalog: string | null;
  startedAt: number;
  finished: boolean;
  summary: RunShareSummary;
  file: RunFile;
};

/** A friend's kept run as `GET /api/runs/friends` lists it, without its file. */
export type FriendRun = {
  owner: PlayerRef;
  runId: string;
  seed: string;
  daily: boolean;
  catalog: string | null;
  /** ISO times: the owner's start and the server's last write. */
  startedAt: string;
  updatedAt: string;
  finished: boolean;
  summary: RunShareSummary;
  fights: number;
};

/** One kept run, with its file, as `GET /api/runs/:profileId/:runId` answers it. */
export type FriendRunFile = FriendRun & { file: RunFile };

function isWhole(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0;
}

function isSummary(value: unknown): value is RunShareSummary {
  if (!isRecord(value)) return false;
  const { rowReached, hp, maxHp, score, cursePoints, phase, enemy } = value;
  return (
    isWhole(rowReached) &&
    isWhole(hp) &&
    isWhole(maxHp) &&
    isWhole(score) &&
    isWhole(cursePoints) &&
    typeof phase === "string" &&
    (enemy === null || typeof enemy === "string")
  );
}

function isOwner(value: unknown): value is PlayerRef {
  return isRecord(value) && typeof value.profileId === "string" && typeof value.username === "string";
}

export function isFriendRun(value: unknown): value is FriendRun {
  if (!isRecord(value)) return false;
  const { owner, runId, seed, daily, catalog, startedAt, updatedAt, finished, summary, fights } = value;
  return (
    isOwner(owner) &&
    typeof runId === "string" &&
    typeof seed === "string" &&
    typeof daily === "boolean" &&
    (catalog === null || typeof catalog === "string") &&
    typeof startedAt === "string" &&
    typeof updatedAt === "string" &&
    typeof finished === "boolean" &&
    isSummary(summary) &&
    isWhole(fights)
  );
}

/** The shape of a file, not its rules: the reader's fold judges the log. */
function isRunFile(value: unknown): value is RunFile {
  return isRecord(value) && isRecord(value.setup) && isRecord(value.unlocks) && Array.isArray(value.log);
}

/** R6063300: sends the caller's run whole; the server answers 204. */
export function putRun(token: string, runId: string, run: RunShareUpload): Promise<unknown> {
  return apiRequest<unknown>(`/api/runs/${encodeURIComponent(runId)}`, { method: "PUT", token, body: run });
}

/** R6063302: the caller's friends' kept runs, newest upload first; rows it cannot read are left out. */
export async function getFriendsRuns(): Promise<FriendRun[]> {
  const answer = await withSession((token) => apiRequest<{ runs?: unknown }>("/api/runs/friends", { token }));
  return Array.isArray(answer.runs) ? answer.runs.filter(isFriendRun) : [];
}

/** R6063302: one kept run with its file; null when the answer is not one the client can read. */
export async function getFriendRun(profileId: string, runId: string): Promise<FriendRunFile | null> {
  const path = `/api/runs/${encodeURIComponent(profileId)}/${encodeURIComponent(runId)}`;
  const answer = await withSession((token) => apiRequest<unknown>(path, { token }));
  if (!isRecord(answer)) return null;
  const file: unknown = answer.file;
  if (!isFriendRun(answer) || !isRunFile(file)) return null;
  return { ...answer, file };
}
