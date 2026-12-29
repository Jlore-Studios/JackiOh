// #8252: every stored-JSON read goes through the one validated reader (net/storage.ts `readStoredJson`,
// `parseStoredJson`), which turns blocked storage, malformed JSON and non-object JSON into the fallback (#8042).
// So a `JSON.parse` in the client's own code is either that reader or one of the reads below, each of which
// is not a storage read and says why. A new `JSON.parse` fails here until it is listed with its reason.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Every file under src/ that parses JSON outside storage, and why it is no storage read. */
const NOT_STORAGE_READS: Readonly<Record<string, string>> = {
  "net/storage.ts": "the shared reader itself",
  "auth/claims.ts": "base64url JWT claims",
  "battlegrounds/online.ts": "socket frames, with their own error taxonomy",
  "duos/socket.ts": "socket frames, with their own error taxonomy",
  "game/net.ts": "socket frames, with their own error taxonomy",
  "together/socialSocket.ts": "socket frames, with their own error taxonomy",
  "net/api.ts": "HTTP response bodies",
  "net/auth.ts": "HTTP response bodies",
  "net/amplifyAuth.ts": "HTTP response bodies and headers",
  "replay/download.ts": "replay files, with their ReplayFailure kinds",
  "wasm/index.ts": "the engine bundle",
  "game/Card.tsx": "drag MIME decoding",
  "i18n/importOrFetch.ts": "an HTTP response body: a language file asked for again (R9564000)",
  "fx/aura/AuraLayer.tsx": "a dataset attribute, not storage",
  "battlegrounds/fight/useSpots.ts": "the elements it was asked for, which it wrote itself as its effect's key",
  "routes/dev/puzzle.tsx": "a puzzle pasted or loaded as a file on a dev route, not storage",
};

/** A `JSON.parse(` whose argument, up to the end of its statement, holds a read of storage. */
const STORAGE_PARSE = /JSON\.parse\([^;]*?\bgetStored(?:Raw)?\(/s;

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" || name === "node_modules" ? [] : sources(path);
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

function parsesJson(text: string): boolean {
  return /\bJSON\.parse\(/.test(text);
}

function reads(file: string): string {
  return readFileSync(join(SRC, file), "utf8");
}

const FILES = sources(SRC).map((path) => relative(SRC, path).replaceAll("\\", "/")).sort();

describe("#8252 stored JSON is read through the shared reader", () => {
  it("#8252 every JSON.parse outside a test is a listed non-storage read", () => {
    expect(FILES.length).toBeGreaterThan(100);
    expect(FILES).toContain("net/storage.ts");
    const parsing = FILES.filter((file) => parsesJson(reads(file)));
    const unlisted = parsing.filter((file) => !(file in NOT_STORAGE_READS));
    expect(unlisted, "read storage with readStoredJson (net/storage.ts), or list the file here with why it is no storage read").toEqual([]);
    const stale = Object.keys(NOT_STORAGE_READS).filter((file) => !parsing.includes(file));
    expect(stale, "these files no longer parse JSON: drop them from the list").toEqual([]);
  });

  it("#8252 no source parses text it read through getStored", () => {
    const found = FILES.filter((file) => STORAGE_PARSE.test(reads(file)));
    expect(found, "use readStoredJson or parseStoredJson").toEqual([]);
  });

  it("#8252 the scan sees a JSON.parse of a stored read", () => {
    expect(parsesJson("const x = JSON.parse(raw);")).toBe(true);
    expect(parsesJson("const x = parseStoredJson(raw, project, fallback);")).toBe(false);
    for (const sample of [
      'const x = JSON.parse(getStored("k") ?? "[]");',
      'const x = JSON.parse(\n  getStoredRaw("k") ?? "[]",\n);',
    ]) {
      expect(STORAGE_PARSE.test(sample), sample).toBe(true);
    }
    expect(STORAGE_PARSE.test('const x = JSON.parse(text);\nconst y = getStored("k");')).toBe(false);
  });
});
