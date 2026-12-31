// What the bartender has to say, and that each word of it is recorded.

import { spawnSync } from "node:child_process";
import { readdirSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import { VOICE_FILE_MAX_MS } from "../../audio/constants.ts";
import { bgEntry } from "../content.ts";
import { loadBook, type Book } from "./book.ts";
import { LINE_MAX_CHARS } from "./config.ts";
import { JOKES, MOMENTS } from "./remarks.ts";
import voices from "./voices.json";
import { BARTENDERS } from "./who.ts";

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
/** Two or more, so that a moment that comes twice in a game has two answers. */
const LINES_A_MOMENT = 2;

const books: Book[] = [];
beforeAll(async () => {
  for (const who of BARTENDERS) books.push(await loadBook(who));
});
const every = (): { key: string; words: readonly [string, string] }[] =>
  books.flatMap(({ who, pools }) => [...pools.values()].flat().map(({ line, words }) => ({ key: `${who}-${line}`, words })));

describe("R9954001 the bartenders' lines", () => {
  it("R9954001 the bartender has words for every moment, and for some cards of the mode", () => {
    for (const { who, pools } of books) {
      for (const moment of MOMENTS) expect(pools.get(moment)?.length, `${who} ${moment}`).toBeGreaterThanOrEqual(LINES_A_MOMENT);
      const cards = [...pools.keys()].filter((pool) => pool.startsWith("card:")).map((pool) => pool.slice("card:".length));
      expect(cards.length).toBeGreaterThan(5);
      for (const id of cards) expect(bgEntry(id), `${who} ${id}`).not.toBeNull();
    }
    for (const id of JOKES) expect(bgEntry(id), id).not.toBeNull();
    const said = every().map(({ words }) => words[0]);
    expect(said.filter((line, at) => said.indexOf(line) !== at)).toEqual([]);
  });

  it("R9954001 every line is in English and in Chinese, short enough for its bubble, with no dash or trailing off", () => {
    const [english, chinese] = LINE_MAX_CHARS;
    for (const { key, words } of every()) {
      expect(words, key).toHaveLength(2);
      expect(words[0].length, `${key}: ${words[0]}`).toBeLessThanOrEqual(english);
      expect(words[1].length, `${key}: ${words[1]}`).toBeLessThanOrEqual(chinese);
      expect(words[0], key).toMatch(/^[A-Z][A-Za-z0-9 ,.'?!-]+[.?!]$/);
      expect(words[1], key).toMatch(/\p{Script=Han}/u);
      expect(words.join(""), key).not.toMatch(/—|–|\.\.|…/);
    }
  });
});

describe("R9954003 the bartenders' recordings", () => {
  it("R9954003 there is one of every line as it is written now, within 4 s and under the bartenders' own cap", () => {
    for (const { who, pools } of books) {
      for (const { line, url, ms } of [...pools.values()].flat()) {
        expect(url, `${who}-${line}`).toContain(`audio/bartender/${who}-${line}.m4a?v=`);
        expect(ms, `${who}-${line}`).toBeLessThanOrEqual(VOICE_FILE_MAX_MS);
      }
    }
    const run = spawnSync(process.execPath, ["scripts/gen-voice.mjs", "--bartenders", "--check"], { cwd: WEB, encoding: "utf8" });
    expect(run.status, run.stdout + run.stderr).toBe(0);
    expect(run.stdout).toMatch(/^gen-voice: ok, \d+ files, \d+ bytes/m);
  });

  it("R10344001 every line is a recording of one voice", () => {
    expect(Object.values(voices)).toEqual([{ backend: "recorded", voice: BARTENDERS[0], take: expect.any(Number) as number }]);
  });

  it("R9954003 the page's own voice manifest, which every game loads, holds none of them", async () => {
    const { default: manifest } = await import("../../audio/voice-manifest.json");
    expect(Object.keys(manifest.files).filter((key) => key.includes("-bar-"))).toEqual([]);
    const files = readdirSync(resolve(WEB, "public/audio/bartender"));
    expect(files.length).toBe(every().length);
    expect(files.every((file) => statSync(resolve(WEB, "public/audio/bartender", file)).size > 0)).toBe(true);
  });
});
