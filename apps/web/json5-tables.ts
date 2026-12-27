// #9418: the hand-written `.json5` tables (the sound table, the effects tables) become plain data when the client is built. An import of a
// `.json5` file gives its parsed value, emitted as `JSON.parse("…")`, so the page ships and runs no JSON5 parser and reads no comments. A syntax
// error in any table, or a key written twice in `card-audio.json5`, fails the transform, so the build, the dev server and the tests. The checks
// that need the live card catalog stay in the page (`audio/soundTables.ts`, `fx/cards/tables.ts`). Every Vite pipeline that loads those modules
// lists `json5Tables()`: `vite.config.ts`, `vitest.config.ts` and the component tests' server (`e2e/cypress.config.ts`). An import with a query
// (`?raw`) is left alone. Those configs load this file in Node, so it imports nothing from `src/`.

import JSON5 from "json5";
import type { Plugin } from "vite";

/** The one table also scanned for a key written twice. */
const CARD_AUDIO = "card-audio.json5";

/** A table's name in its errors: `card-audio.json5`, or `fx/cards/<file>` for an effects table. */
function tableName(path: string): string {
  const parts = path.replaceAll("\\", "/").split("/");
  return parts.slice(parts.at(-3) === "fx" && parts.at(-2) === "cards" ? -3 : -1).join("/");
}

/** A JSON5 word: an identifier, a number or a literal (`true`, `Infinity`, `-0.5`, `1e3`). */
const WORD = /[\w$+\-.]+/y;

/** The first key written twice in one object, or null: JSON5.parse silently keeps the last (a bad merge). */
function duplicateKeyPath(source: string): string | null {
  type Frame = { path: string; keys: Set<string> | null; key: string | null };
  const frames: Frame[] = [];
  const pathOf = (frame: Frame, key: string): string => (frame.path === "" ? key : `${frame.path}.${key}`);
  /** Past whitespace and comments, from `from`. */
  const skip = (from: number): number => {
    let j = from;
    for (;;) {
      if (/\s/.test(source[j] ?? "")) {
        j += 1;
      } else if (source.startsWith("//", j) || source.startsWith("/*", j)) {
        const close = source.startsWith("//", j) ? "\n" : "*/";
        const end = source.indexOf(close, j + 2);
        j = end < 0 ? source.length : end + close.length;
      } else {
        return j;
      }
    }
  };
  for (let i = skip(0); i < source.length; i = skip(i)) {
    const c = source[i] ?? "";
    let word: string;
    if (c === '"' || c === "'") {
      let j = i + 1;
      word = "";
      while (j < source.length && source[j] !== c) {
        if (source[j] === "\\") j += 1;
        word += source[j] ?? "";
        j += 1;
      }
      i = j + 1;
    } else {
      WORD.lastIndex = i;
      const match = WORD.exec(source);
      if (match === null) {
        const top = frames.at(-1);
        if (c === "{" || c === "[") {
          const path = top === undefined ? "" : top.key === null ? top.path : pathOf(top, top.key);
          frames.push({ path, keys: c === "{" ? new Set() : null, key: null });
        } else if (c === "}" || c === "]") {
          frames.pop();
        }
        i += 1;
        continue;
      }
      word = match[0];
      i += word.length;
    }
    const top = frames.at(-1);
    const next = skip(i);
    if (top?.keys != null && source[next] === ":") {
      if (top.keys.has(word)) return pathOf(top, word);
      top.keys.add(word);
      top.key = word;
      i = next + 1;
    }
  }
  return null;
}

/**
 * The data of the table `name` (as `tableName` names it) from its text. Throws Error("<name>: (syntax): …"), with the line and column, and for
 * `card-audio.json5` Error("card-audio.json5: <path>: written twice in one object …").
 */
export function parseJson5Table(name: string, source: string): unknown {
  let data: unknown;
  try {
    data = JSON5.parse(source);
  } catch (err) {
    throw new Error(`${name}: (syntax): ${err instanceof Error ? err.message : String(err)}`, { cause: err });
  }
  if (name === CARD_AUDIO) {
    const twice = duplicateKeyPath(source);
    if (twice !== null) throw new Error(`${name}: ${twice}: written twice in one object (only the last would count)`);
  }
  return data;
}

export function json5Tables(): Plugin {
  return {
    name: "jackioh-json5-tables",
    // The text Vite loaded, never a read of its own, so an edit in dev reloads as any module's does.
    transform(code, id) {
      if (!id.endsWith(".json5")) return null;
      const json = JSON.stringify(parseJson5Table(tableName(id), code));
      // `JSON.parse` of a string reads faster than the same data as an object literal.
      return { code: `export default JSON.parse(${JSON.stringify(json)});`, map: null, moduleType: "js" };
    },
  };
}
