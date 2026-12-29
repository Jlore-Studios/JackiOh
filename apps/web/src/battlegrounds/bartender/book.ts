// What a bartender may say, with its recordings: downloaded once the game has its bartender, and no other's.

import type { VoiceManifest } from "../../audio/types.ts";
import { importsOrFetches } from "../../i18n/importOrFetch.ts";
import type { Moment } from "./remarks.ts";
import type { BartenderId } from "./who.ts";

/** A line, and what it means in Chinese. The voice is English in every language. */
export type Words = readonly [english: string, chinese: string];

/** `lines/<bartender>.json`: a pool for each moment, and a line for some cards by their id. */
export type LineBook = Readonly<Record<Moment, readonly Words[]>> & { readonly cards: Readonly<Record<string, Words>> };

export type BarLine = `bar-${string}`;
/** One line: its name among the bartender's recordings, and how it is written and heard. */
export type Said = { line: BarLine; words: Words; ms: number | null; url: string | null };
export type Book = { who: BartenderId; pools: ReadonlyMap<string, readonly Said[]> };

const load = importsOrFetches(
  import.meta.glob<unknown>(["./lines/*.json", "./recordings.json"], { import: "default" }),
  import.meta.glob<string>(["./lines/*.json", "./recordings.json"], { query: "?url", import: "default", eager: true }),
);

/** The pool a card's own line is in. */
export const cardPool = (id: string): string => `card:${id}`;

export async function loadBook(who: BartenderId): Promise<Book> {
  const [lines, recordings] = (await Promise.all([load[who]?.(), load["recordings"]?.()])) as [LineBook, VoiceManifest];
  const said = (name: string, words: Words): Said => {
    const key = `${who}-bar-${name}`;
    const file = recordings.files[key];
    const url = file === undefined ? null : `${import.meta.env.BASE_URL}audio/bartender/${key}.m4a?v=${file.hash}`;
    return { line: `bar-${name}`, words, ms: file?.ms ?? null, url };
  };
  const { cards, ...moments } = lines;
  const pools = new Map<string, Said[]>();
  for (const [moment, all] of Object.entries(moments)) pools.set(moment, all.map((words, at) => said(`${moment}${String(at + 1)}`, words)));
  for (const [id, words] of Object.entries(cards)) pools.set(cardPool(id), [said(id, words)]);
  return { who, pools };
}
