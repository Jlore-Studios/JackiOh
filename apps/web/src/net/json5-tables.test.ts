// #9418: the plugin that parses the `.json5` tables when the client is built (`../../json5-tables.ts`), and the pipelines that list it.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { json5Tables } from "../../json5-tables.ts";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "../..");
const AUDIO = join(WEB, "src/audio/card-audio.json5");
const CARDS = join(WEB, "src/fx/cards");
const EFFECTS = readdirSync(CARDS)
  .filter((name) => name.endsWith(".json5"))
  .map((name) => join(CARDS, name));

/** What the plugin makes of the module Vite loaded from `id`: its code, or null when it leaves the module alone. */
function transform(code: string, id: string): { code: string } | null {
  const hook = json5Tables().transform as (code: string, id: string) => { code: string } | null;
  return hook(code, id);
}

describe("#9418 json5Tables()", () => {
  it("#9418 a table becomes JSON.parse of its data", () => {
    const made = transform(`// why\n{ "a": 'b', c: [1.5,], d: "\\u2028</script>", }`, join(CARDS, "core.json5"));
    const [, literal] = /^export default JSON\.parse\(([\s\S]*)\);$/u.exec(made?.code ?? "") ?? [];
    expect(JSON.parse(JSON.parse(literal ?? "null") as string)).toEqual({ a: "b", c: [1.5], d: "\u2028</script>" });
  });

  it("#9418 a syntax error in any table fails the transform, naming its file, line and column", () => {
    expect(EFFECTS.length).toBeGreaterThan(10);
    for (const id of [AUDIO, ...EFFECTS]) {
      const name = id === AUDIO ? "card-audio.json5" : `fx/cards/${id.slice(CARDS.length + 1)}`;
      expect(() => transform("{\n  a: ,\n}", id), name).toThrow(`${name}: (syntax): JSON5: invalid character ',' at 2:6`);
    }
  });

  it("#9418 a doubled key in card-audio.json5 fails the transform, naming its path", () => {
    const twice = `{ cards: { "core-005": { cast: { effect: "a" }, /* merged */ cast: { effect: "b" } } } }`;
    expect(() => transform(twice, AUDIO)).toThrow(
      "card-audio.json5: cards.core-005.cast: written twice in one object (only the last would count)",
    );
  });

  it("#9418 the plugin leaves a ?raw import and other files alone", () => {
    expect(transform("export default '{'", `${AUDIO}?raw`)).toBeNull();
    expect(transform("{", join(WEB, "src/audio/voice-text.json"))).toBeNull();
    expect(transform("const a = 1;", join(WEB, "src/audio/soundTables.ts"))).toBeNull();
  });

  it("#9418 the build, the unit tests and the component tests all list the plugin", () => {
    for (const config of ["vite.config.ts", "vitest.config.ts", "../../e2e/cypress.config.ts"]) {
      expect(readFileSync(join(WEB, config), "utf8"), config).toMatch(/plugins: \[[^\]\n]*\bjson5Tables\(\)/u);
    }
  });
});
