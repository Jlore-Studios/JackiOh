// Packing a replay file (R5124000, amending R1141000 and R1242000): the first step whole, each later one as
// its change, gzipped; a fiftieth to a hundredth of the plain JSON. Untrusted on read: held to
// `REPLAY_JSON_MAX_BYTES` unzipped and `REPLAY_JSON_MAX_STEPS`, a change that does not apply refused as `NOT_A_REPLAY`.

import { isRecord, isSafeKey } from "../wire/json.ts";
import { REPLAY_JSON_MAX_BYTES, REPLAY_JSON_MAX_STEPS } from "./config.ts";
import { ReplayFailure } from "./source.ts";

export const PACKED_STEPS_KEY = "packedSteps";

/** The two bytes every gzip stream starts with (RFC 1952). */
const GZIP_MAGIC = [0x1f, 0x8b] as const;

/** The refusals' sentences, kept here so `download.ts` can name them without a cycle. */
export const TOO_BIG = "This replay file is too big to open.";
export const NOT_A_REPLAY = "This file is not a JackiOh replay file.";
export const UNSUPPORTED = "This replay file uses an unsupported format.";

/**
 * How one JSON value became the next: `[]` drops an object's key, `[value]` sets a value whole, an
 * object changes an object key by key, and `{ e: ops }` changes an array, whose ops walk the old
 * array: a positive n keeps n elements, a negative n drops n, an array inserts its elements and an
 * object changes the next element. Old elements past the last op are kept.
 */
export type Change = unknown[] | Record<string, unknown>;
type ArrayOp = number | unknown[] | Record<string, unknown>;

const text = JSON.stringify;

/** How `next` differs from `prev`, or undefined when they are the same JSON. */
export function diff(prev: unknown, next: unknown): Change | undefined {
  if (text(prev) === text(next)) return undefined;
  if (isRecord(prev) && isRecord(next)) {
    const change: Record<string, unknown> = {};
    for (const key of Object.keys(prev)) if (!Object.hasOwn(next, key)) change[key] = [];
    for (const [key, value] of Object.entries(next)) {
      const each = Object.hasOwn(prev, key) ? diff(prev[key], value) : [value];
      if (each !== undefined) change[key] = each;
    }
    return change;
  }
  if (Array.isArray(prev) && Array.isArray(next)) return { e: arrayOps(prev, next) };
  return [next];
}

/** Keeps the longest common run; a dropped element pairs with an inserted one as a change when that is shorter. */
function arrayOps(prev: readonly unknown[], next: readonly unknown[]): ArrayOp[] {
  const before = prev.map((value) => text(value));
  const after = next.map((value) => text(value));
  const common = Array.from({ length: prev.length + 1 }, () => new Array<number>(next.length + 1).fill(0));
  for (let i = prev.length - 1; i >= 0; i--) {
    for (let j = next.length - 1; j >= 0; j--) {
      common[i]![j] = before[i] === after[j] ? common[i + 1]![j + 1]! + 1 : Math.max(common[i + 1]![j]!, common[i]![j + 1]!);
    }
  }
  const ops: ArrayOp[] = [];
  const push = (op: ArrayOp): void => {
    const last = ops.at(-1);
    if (typeof op === "number" && typeof last === "number" && Math.sign(op) === Math.sign(last)) ops[ops.length - 1] = last + op;
    else if (Array.isArray(op) && Array.isArray(last)) last.push(...op);
    else ops.push(op);
  };
  let dropped: number[] = [];
  let inserted: number[] = [];
  const settle = (): void => {
    const paired = Math.min(dropped.length, inserted.length);
    for (let k = 0; k < paired; k++) {
      const [from, to] = [dropped[k]!, inserted[k]!];
      const change = diff(prev[from], next[to]);
      if (isRecord(change) && text(change).length < after[to]!.length) {
        push(change);
      } else {
        push(-1);
        push([next[to]]);
      }
    }
    if (dropped.length > paired) push(paired - dropped.length);
    if (inserted.length > paired) push(inserted.slice(paired).map((to) => next[to]));
    dropped = [];
    inserted = [];
  };
  let i = 0;
  let j = 0;
  while (i < prev.length || j < next.length) {
    if (i < prev.length && j < next.length && before[i] === after[j]) {
      settle();
      push(1);
      i++;
      j++;
    } else if (j < next.length && (i === prev.length || common[i]![j + 1]! >= common[i + 1]![j]!)) {
      inserted.push(j++);
    } else {
      dropped.push(i++);
    }
  }
  settle();
  const last = ops.at(-1);
  if (typeof last === "number" && last > 0) ops.pop();
  return ops;
}

/** `prev` changed by `change`; throws `NOT_A_REPLAY` on a change that is not `diff`'s shape. */
export function apply(prev: unknown, change: unknown): unknown {
  if (Array.isArray(change)) {
    if (change.length !== 1) throw new ReplayFailure("error", NOT_A_REPLAY);
    return change[0];
  }
  if (!isRecord(change)) throw new ReplayFailure("error", NOT_A_REPLAY);
  if (Array.isArray(prev)) {
    const { e: ops } = change;
    if (!Array.isArray(ops)) throw new ReplayFailure("error", NOT_A_REPLAY);
    const out: unknown[] = [];
    let at = 0;
    for (const op of ops as unknown[]) {
      if (typeof op === "number") {
        if (!Number.isSafeInteger(op)) throw new ReplayFailure("error", NOT_A_REPLAY);
        for (let k = 0; k < op && at + k < prev.length; k++) out.push(prev[at + k]);
        at += Math.abs(op);
      } else if (Array.isArray(op)) {
        for (const value of op) out.push(value);
      } else {
        if (at >= prev.length) throw new ReplayFailure("error", NOT_A_REPLAY);
        out.push(apply(prev[at++], op));
      }
    }
    for (; at < prev.length; at++) out.push(prev[at]);
    return out;
  }
  if (!isRecord(prev)) throw new ReplayFailure("error", NOT_A_REPLAY);
  const out: Record<string, unknown> = { ...prev };
  for (const [key, each] of Object.entries(change)) {
    if (!isSafeKey(key)) throw new ReplayFailure("error", NOT_A_REPLAY);
    if (Array.isArray(each) && each.length === 0) delete out[key];
    else out[key] = apply(out[key], each);
  }
  return out;
}

export function packSteps(steps: readonly unknown[]): unknown[] {
  return steps.map((step, index) => (index === 0 ? step : (diff(steps[index - 1], step) ?? {})));
}

/** The steps `packSteps` packed, held to `REPLAY_JSON_MAX_STEPS` before any is rebuilt. */
export function unpackSteps(packed: unknown): unknown[] {
  if (!Array.isArray(packed) || packed.length === 0) throw new ReplayFailure("error", NOT_A_REPLAY);
  if (packed.length > REPLAY_JSON_MAX_STEPS) throw new ReplayFailure("error", TOO_BIG);
  const steps: unknown[] = [packed[0]];
  for (const change of packed.slice(1) as unknown[]) {
    const prev = steps.at(-1);
    steps.push(isRecord(change) && Object.keys(change).length === 0 ? prev : apply(prev, change));
  }
  return steps;
}

/** Whether this browser can write a packed file: one without CompressionStream saves plain JSON. */
export function canPack(): boolean {
  return typeof CompressionStream === "function";
}

export async function packedReplay(json: { steps: readonly unknown[] }): Promise<Uint8Array<ArrayBuffer>> {
  const { steps, ...rest } = json;
  const bytes = new TextEncoder().encode(text({ ...rest, [PACKED_STEPS_KEY]: packSteps(steps) }));
  return through(new CompressionStream("gzip"), bytes, Number.POSITIVE_INFINITY);
}

export function isGzip(bytes: Uint8Array): boolean {
  return bytes[0] === GZIP_MAGIC[0] && bytes[1] === GZIP_MAGIC[1];
}

/**
 * A file's JSON text, gunzipped when gzip; refused as `TOO_BIG` the moment the text passes `REPLAY_JSON_MAX_BYTES`,
 * as `UNSUPPORTED` where the browser cannot unzip and as `NOT_A_REPLAY` when the gzip is broken.
 */
export async function replayText(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  if (!isGzip(bytes)) return new TextDecoder().decode(bytes);
  if (typeof DecompressionStream !== "function") throw new ReplayFailure("error", UNSUPPORTED);
  const unzipped = await through(new DecompressionStream("gzip"), bytes, REPLAY_JSON_MAX_BYTES).catch((cause: unknown) => {
    throw cause instanceof ReplayFailure ? cause : new ReplayFailure("error", NOT_A_REPLAY);
  });
  return new TextDecoder().decode(unzipped);
}

/** A packed file's JSON with its steps rebuilt under `steps`; any other object as it is. */
export function unpackedReplay(json: Record<string, unknown>): Record<string, unknown> {
  if (!Object.hasOwn(json, PACKED_STEPS_KEY)) return json;
  const { [PACKED_STEPS_KEY]: packed, ...rest } = json;
  try {
    return { ...rest, steps: unpackSteps(packed) };
  } catch (cause) {
    // A change nested past the stack's depth is a broken file too.
    throw cause instanceof ReplayFailure ? cause : new ReplayFailure("error", NOT_A_REPLAY);
  }
}

/** `bytes` through a (de)compression stream, refused as `TOO_BIG` once its output passes `cap`. */
async function through(stream: CompressionStream | DecompressionStream, bytes: Uint8Array<ArrayBuffer>, cap: number): Promise<Uint8Array<ArrayBuffer>> {
  const writer = stream.writable.getWriter();
  const written = writer.write(bytes).then(() => writer.close());
  // A broken stream fails the read below too, which is the failure reported.
  written.catch(() => undefined);
  const reader = stream.readable.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > cap) {
      await reader.cancel();
      throw new ReplayFailure("error", TOO_BIG);
    }
    chunks.push(value);
  }
  await written;
  const out = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.byteLength;
  }
  return out;
}
