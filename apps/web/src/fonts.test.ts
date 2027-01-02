// R9598000: which web font files the page may ask for, and for which characters. fonts.css is read as text, since Vitest
// stubs CSS imports; that a browser downloads by these ranges is e2e/cypress/component/languages.cy.tsx's to show.

import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { files } from "./test/sourceFiles.ts";
import { GLITCH_GLYPHS, GLITCH_MARKS } from "./cards/glitch.ts";
import { LOCALES } from "./i18n/i18n.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../..");
const FONTS = join(HERE, "../public/fonts");
const CSS = readFileSync(join(HERE, "fonts.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");

/** The two families that carry more than Latin, and their Fontsource packages. */
const FAMILIES = { Alegreya: "@fontsource-variable/alegreya", Inter: "@fontsource-variable/inter" } as const;
/** In the order the file declares them: for a character in two ranges the last wins. */
const SUBSETS = ["cyrillic", "latin-ext", "vietnamese", "latin"] as const;
const STYLES = ["normal", "italic"] as const;

type Face = { family: string; style: string; file: string; subset: string; ranges: [number, number][] };

function hex(digits: string | undefined): number {
  return Number.parseInt(digits ?? "", 16);
}

const FACES: Face[] = [...CSS.matchAll(/@font-face\s*\{([^}]*)\}/g)].flatMap((rule) => {
  const body = rule[1] ?? "";
  const family = /font-family: "([^"]+)"/.exec(body)?.[1] ?? "";
  const file = /url\("\/fonts\/([^"]+)"\)/.exec(body)?.[1];
  if (file === undefined || !(family in FAMILIES)) return [];
  const ranges = [...(/unicode-range: ([^;]+);/.exec(body)?.[1] ?? "").matchAll(/U\+([0-9A-F]+)(?:-([0-9A-F]+))?/g)].map(
    ([, from, to]): [number, number] => [hex(from), hex(to ?? from)],
  );
  return [{ family, style: /font-style: (\w+)/.exec(body)?.[1] ?? "", file, subset: /-\d+\.\d+\.\d+-(.+)-wght-/.exec(file)?.[1] ?? "", ranges }];
});

/** The subset of `family` a browser downloads for `char`: the last declared that holds it, or none. */
function subsetFor(char: string, family = "Inter", style = "normal"): string | undefined {
  const code = char.codePointAt(0) ?? 0;
  return FACES.findLast((face) => face.family === family && face.style === style && face.ranges.some(([from, to]) => code >= from && code <= to))?.subset;
}

/**
 * R10100000: the engine's dictionary has KY's exam questions, whose English prints math from another file as well
 * ("ℓ²(ℕ)"). The words of `dictionary` without the symbols that `bank` prints and the entry's own English holds.
 */
function beyondTheExam(dictionary: string, bank: string): string {
  return Object.entries(JSON.parse(dictionary) as Record<string, string>)
    .map(([english, words]) => [...english, ...words].filter((char) => !(bank.includes(char) && english.includes(char))).join(""))
    .join("\n");
}

/** The characters of `text` that would download a file only another language's reader needs. */
function newFontChars(text: string): string[] {
  return [...new Set(text)].filter((char) => !["latin", undefined].includes(subsetFor(char)));
}

function read(path: string): string {
  return readFileSync(join(ROOT, path), "utf8");
}

describe("R9598000 the web fonts' subsets", () => {
  it("R9598000 the Latin faces come last, after both families' other subsets, upright and italic", () => {
    for (const family of Object.keys(FAMILIES)) {
      expect(FACES.filter((face) => face.family === family).map((face) => [face.subset, face.style])).toEqual(
        SUBSETS.flatMap((subset) => STYLES.map((style) => [subset, style])),
      );
    }
    for (const face of FACES) expect(face.ranges.length, face.file).toBeGreaterThan(0);
  });

  it("R9598000 no character of the English or Chinese words, Glitch's marks included, needs a new font file", () => {
    // PREMISE: the check finds one when there is one.
    expect(newFontChars("Tiếng ğ")).toEqual(["ế", "ğ"]);

    expect(newFontChars(GLITCH_MARKS + GLITCH_GLYPHS)).toEqual([]);
    for (const path of [
      "apps/web/src/i18n/zh-CN.json",
      "crates/cards/catalog.json",
      "crates/cards/chinese.json",
      "crates/cards/chinese-terms.json",
      "crates/cards/patches/patches.json",
    ]) {
      expect(newFontChars(read(path)), path).toEqual([]);
    }
    const bank = read("crates/cards/src/ky_test_bank.rs");
    expect(newFontChars(beyondTheExam(read("crates/shared/data/zh-CN.json"), bank)), "crates/shared/data/zh-CN.json").toEqual([]);
    // PREMISE: a symbol its own English lacks is still found, and so is one the exam never prints.
    expect(newFontChars(beyondTheExam('{ "Exam": "ℓ", "ğ": "ğ" }', bank))).toEqual(["ℓ", "ğ"]);
    // The list names its languages in the device's own faces (`--font-system`), "Tiếng Việt" among them.
    expect(newFontChars(LOCALES.vi.name)).not.toEqual([]);
    for (const [sheet, rule] of [
      ["i18n/language.css", ".language-menu__item {"],
      ["settings/settings.css", ".settings-select--languages option {"],
    ] as const) {
      const css = readFileSync(join(HERE, sheet), "utf8");
      const at = css.indexOf(rule);
      expect(at, sheet).toBeGreaterThan(-1);
      expect(css.slice(at, css.indexOf("}", at)), sheet).toContain("font-family: var(--font-system);");
    }
    expect(/--font-system: ([^;]+);/.exec(CSS)?.[1]).not.toMatch(/Alegreya|"Inter/);
  });

  it("R9598000 Turkish and Vietnamese letters each have a face in both families", () => {
    for (const family of Object.keys(FAMILIES)) {
      for (const style of STYLES) {
        for (const char of "ğĞşŞİ") expect(subsetFor(char, family, style), `${family} ${char}`).toBe("latin-ext");
        for (const char of "ıçÇöÖüÜ") expect(subsetFor(char, family, style), `${family} ${char}`).toBe("latin");
        // Vietnamese's own letters, all of them, so its reader downloads the one small file.
        for (const char of "ăĂđĐĩĨũŨơƠưƯạẠảẢấẤầẦẩẨẫẪậẬắẮằẰẳẲẵẴặẶẹẸẻẺẽẼếẾềỀểỂễỄệỆỉỈịỊọỌỏỎốỐồỒổỔỗỖộỘớỚờỜởỞỡỠợỢụỤủỦứỨừỪửỬữỮựỰỳỲỵỴỷỶỹỸ₫") {
          expect(subsetFor(char, family, style), `${family} ${char}`).toBe("vietnamese");
        }
        for (const char of "ñáéíóúãõâêôçàèùîïûœ¿¡«»€") expect(subsetFor(char, family, style), `${family} ${char}`).toBe("latin");
      }
    }
  });

  it("R9598000 Russian letters each have a face in both families", () => {
    const letters = [...Array.from({ length: 64 }, (_, at) => String.fromCodePoint(0x410 + at)), "Ё", "ё", "№"];
    expect(letters.join("")).toContain("Яаб");
    for (const family of Object.keys(FAMILIES)) {
      for (const style of STYLES) {
        for (const char of letters) expect(subsetFor(char, family, style), `${family} ${char}`).toBe("cyrillic");
      }
    }
  });

  it("R9598000 a Japanese page names a Japanese face that an English device has", () => {
    // The runner has no Japanese font, so the drawn shapes are not checked here: only the stacks.
    const ja = CSS.slice(CSS.indexOf('[lang="ja"]'));
    for (const [property, generic] of [
      ["--font-display", "Palatino"],
      ["--font-text", "ui-sans-serif"],
    ] as const) {
      const stack = new RegExp(`${property}: ([^;]+);`).exec(ja)?.[1] ?? "";
      expect(stack, property).toContain("Hiragino");
      expect(stack, property).toContain("Noto");
      expect(stack, property).toMatch(/Yu Gothic/);
      expect(stack.indexOf("Yu Gothic"), property).toBeLessThan(stack.indexOf(generic));
    }
  });

  it("R9598000 a language's files are composed (NFC): a letter and a loose mark would draw in two faces", () => {
    const folders = [join(HERE, "i18n"), join(ROOT, "crates/cards/languages")].filter((folder) => existsSync(folder));
    const found = folders.flatMap((folder) => files(folder, ".json"));
    expect(found.length).toBeGreaterThan(0);
    for (const path of found) {
      const text = readFileSync(path, "utf8");
      expect(text === text.normalize("NFC"), path).toBe(true);
    }
  });

  it("R9598000 the shipped files are Fontsource's own", () => {
    const require = createRequire(import.meta.url);
    expect(FACES).toHaveLength(Object.keys(FAMILIES).length * SUBSETS.length * STYLES.length);
    for (const face of FACES) {
      const home = dirname(require.resolve(`${FAMILIES[face.family as keyof typeof FAMILIES]}/package.json`));
      const version = (JSON.parse(readFileSync(join(home, "package.json"), "utf8")) as { version: string }).version;
      expect(face.file).toContain(`-${version}-`);
      const theirs = readFileSync(join(home, "files", face.file.replace(`-${version}`, "")));
      expect(readFileSync(join(FONTS, face.file)).equals(theirs), face.file).toBe(true);
    }
  });
});
