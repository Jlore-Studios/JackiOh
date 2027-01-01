// `public/old-browser.js` (#9591, R9591000): the one line an old browser reads. The file's own text runs against the
// jsdom page, with a `window` of this test's making, so a browser that lacks something can be told apart.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { Linter } from "eslint";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { bestLocale, LOCALES, LOCALE_STORAGE_KEY, SHOWN_LOCALES } from "../i18n/i18n.ts";
import type { Locale } from "../i18n/i18n.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const SOURCE = readFileSync(join(HERE, "../../public/old-browser.js"), "utf8");
const WAIT_MS = Number(/var WAIT_MS = (\d+);/u.exec(SOURCE)?.[1]);
const TEN_MINUTES_MS = 600_000;

const ORIGIN = "https://jackioh.test";
const PAGE_URL = `${ORIGIN}/play?from=link`;
const ENTRY_URL = `${ORIGIN}/assets/index-test.js`;
const ENGLISH = "Your browser is too old for JackiOh. Update it, or try another one.";
const CHINESE = "你的浏览器版本太旧，无法运行 JackiOh。请更新浏览器，或换一个试试。";
const TRADITIONAL = "你的瀏覽器版本太舊，無法執行 JackiOh。請更新瀏覽器，或換一個試試。";
const SPANISH = "Tu navegador es demasiado antiguo para JackiOh. Actualízalo o prueba con otro.";
const PORTUGUESE = "Seu navegador é antigo demais para o JackiOh. Atualize-o ou tente outro.";
const INDONESIAN = "Perambanmu terlalu lawas untuk JackiOh. Perbarui, atau coba peramban lain.";
const JAPANESE = "お使いのブラウザは古いため、JackiOhを実行できません。更新するか、別のブラウザをお試しください。";
const KOREAN = "브라우저가 너무 오래되어 JackiOh를 실행할 수 없어요. 업데이트하거나 다른 브라우저를 써 보세요.";
const THAI = "เบราว์เซอร์ของคุณเก่าเกินไปสำหรับ JackiOh อัปเดตเบราว์เซอร์ หรือลองใช้ตัวอื่น";
const VIETNAMESE = "Trình duyệt của bạn quá cũ để chạy JackiOh. Hãy cập nhật hoặc thử trình duyệt khác.";
const TURKISH = "Tarayıcın JackiOh için çok eski. Onu güncelle veya başka bir tarayıcı dene.";
const FRENCH = "Ton navigateur est trop ancien pour JackiOh. Mets-le à jour ou essaies-en un autre.";
const RUSSIAN = "Ваш браузер слишком старый для JackiOh. Обновите его или попробуйте другой.";

/** What the browser under the script has: all of it, or one thing missing. */
type Browser = { lookbehind?: boolean; findLast?: boolean; modules?: boolean; language?: string; languages?: string[] };

const listeners: [string, EventListenerOrEventListenerObject, boolean][] = [];

function load({ lookbehind = true, findLast = true, modules = true, language = "en-US", languages }: Browser = {}): void {
  function OldRegExp(pattern: string): RegExp {
    if (pattern.includes("(?<")) throw new SyntaxError("Invalid regular expression: invalid group specifier name");
    return new RegExp(pattern);
  }
  class Script {}
  if (modules) Object.defineProperty(Script.prototype, "noModule", { value: false });
  const fake = {
    document,
    location: new URL(PAGE_URL),
    navigator: { language, languages },
    localStorage: window.localStorage,
    HTMLScriptElement: Script,
    MutationObserver: window.MutationObserver,
    RegExp: lookbehind ? RegExp : OldRegExp,
    Array: findLast ? Array : { prototype: {} },
    setTimeout: (run: () => void, ms: number) => setTimeout(run, ms),
    addEventListener: (type: string, listener: EventListenerOrEventListenerObject, capture: boolean) => {
      listeners.push([type, listener, capture]);
      window.addEventListener(type, listener, capture);
    },
  };
  // The file is a plain script with no export: a browser runs its text, and so does this.
  new Function("window", SOURCE)(fake);
}

/** An uncaught error as `window` hears it: a parse error names the file that would not parse. */
function uncaught(error: Error, filename: string): void {
  window.dispatchEvent(new ErrorEvent("error", { error, filename, message: error.message }));
}

/** A script element's own `error` event: a download that failed. */
function elementError(tag: string, type?: string): void {
  const element = document.createElement(tag);
  if (type !== undefined) element.setAttribute("type", type);
  document.body.appendChild(element);
  element.dispatchEvent(new Event("error"));
  element.remove();
}

const lines = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('[role="alert"]')];
const root = (): HTMLElement => document.getElementById("root") as HTMLElement;

beforeEach(() => {
  vi.useFakeTimers();
  window.localStorage.clear();
  document.documentElement.setAttribute("lang", "en");
  document.body.innerHTML = '<div id="root"><div class="menu-shell">the static frame</div></div>';
});

afterEach(() => {
  for (const [type, listener, capture] of listeners.splice(0)) window.removeEventListener(type, listener, capture);
  vi.useRealTimers();
  document.body.innerHTML = "";
});

describe("public/old-browser.js (#9591)", () => {
  it("R9591000 shows the message once the wait is over when a script of the site fails to parse", async () => {
    expect(WAIT_MS).toBeGreaterThan(0);
    load();
    uncaught(new SyntaxError("Invalid regular expression"), ENTRY_URL);
    uncaught(new SyntaxError("Unexpected token"), `${ORIGIN}/assets/chunk-test.js`);
    await vi.advanceTimersByTimeAsync(WAIT_MS - 1);
    expect(lines()).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(lines().map((line) => line.textContent)).toEqual([ENGLISH]);
    expect(lines()[0]?.parentElement).toBe(document.body);
    await vi.advanceTimersByTimeAsync(TEN_MINUTES_MS);
    expect(lines()).toHaveLength(1);
  });

  it("R9591000 shows nothing while the app is only slow", async () => {
    for (const browser of [{}, { lookbehind: false }, { findLast: false }]) load(browser);
    await vi.advanceTimersByTimeAsync(TEN_MINUTES_MS);
    expect(lines()).toHaveLength(0);
  });

  it("R9591000 shows nothing once the app has started", async () => {
    load();
    uncaught(new SyntaxError("Unexpected token"), ENTRY_URL);
    root().replaceChildren(document.createElement("main"));
    await vi.advanceTimersByTimeAsync(TEN_MINUTES_MS);
    expect(lines()).toHaveLength(0);
  });

  it("R9591000 still shows the message over an emptied #root, and takes it down if the app starts after all", async () => {
    load({ lookbehind: false });
    uncaught(new Error("an extension's"), "");
    root().replaceChildren();
    await vi.advanceTimersByTimeAsync(WAIT_MS);
    expect(lines()).toHaveLength(1);
    root().replaceChildren(document.createElement("main"));
    await vi.advanceTimersByTimeAsync(0);
    expect(lines()).toHaveLength(0);
  });

  it("R9591000 shows nothing in a current browser for a failed download, another error, or another origin's or the page's own SyntaxError", async () => {
    load();
    elementError("script", "module");
    elementError("script");
    elementError("img");
    uncaught(new TypeError("a bug of ours"), ENTRY_URL);
    uncaught(new SyntaxError("an extension's file"), "chrome-extension://abc/content.js");
    uncaught(new SyntaxError("another site's file"), "https://jackioh.test.example/x.js");
    uncaught(new SyntaxError("an inline script"), PAGE_URL);
    uncaught(new SyntaxError("an inline script, past a #"), `${PAGE_URL}#top`);
    await vi.advanceTimersByTimeAsync(TEN_MINUTES_MS);
    expect(lines()).toHaveLength(0);
  });

  it("R9591000 shows the message for a failed entry or an uncaught error in a browser without lookbehind or findLast, and at once counts one without modules", async () => {
    const cases: [string, Browser, () => void][] = [
      ["no lookbehind, the entry's error", { lookbehind: false }, () => elementError("script", "module")],
      ["no findLast, the entry's error", { findLast: false }, () => elementError("script", "module")],
      ["no lookbehind, an uncaught error", { lookbehind: false }, () => uncaught(new SyntaxError("old"), PAGE_URL)],
      ["no findLast, an uncaught error", { findLast: false }, () => uncaught(new TypeError("no findLast"), ENTRY_URL)],
      ["no modules, no event at all", { modules: false }, () => undefined],
    ];
    for (const [name, browser, fail] of cases) {
      load(browser);
      fail();
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines(), name).toHaveLength(1);
      for (const [type, listener, capture] of listeners.splice(0)) window.removeEventListener(type, listener, capture);
      lines()[0]?.remove();
    }
    // Another element's error never counts, whatever the browser.
    load({ lookbehind: false });
    elementError("img");
    elementError("script");
    await vi.advanceTimersByTimeAsync(TEN_MINUTES_MS);
    expect(lines()).toHaveLength(0);
  });

  it("R9591000 says it in Chinese on a Chinese page, for a saved choice and for a Chinese browser", async () => {
    const cases: [string, string, string | null, string, string][] = [
      ["a Chinese page", "zh-CN", "en", "en-US", CHINESE],
      ["a saved choice of Chinese", "en", "zh-CN", "en-US", CHINESE],
      ["a saved choice of English", "en", "en", "zh-CN", ENGLISH],
      ["a Chinese browser with nothing saved", "en", null, "zh-CN", CHINESE],
      ["another browser with nothing saved", "en", null, "de-DE", ENGLISH],
    ];
    for (const [name, page, saved, language, expected] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Traditional for a Traditional browser, a saved choice and a Traditional page", async () => {
    const cases: [name: string, page: string, saved: string | null, language: string, expected: string, lang: string][] = [
      ["a Traditional page", "zh-TW", null, "en-US", TRADITIONAL, "zh-TW"],
      ["a saved choice of Traditional", "en", "zh-TW", "zh-CN", TRADITIONAL, "zh-TW"],
      ["a browser in Taiwan", "en", null, "zh-TW", TRADITIONAL, "zh-TW"],
      ["a browser in Hong Kong", "en", null, "zh-HK", TRADITIONAL, "zh-TW"],
      ["a browser in Macao", "en", null, "zh-Hant-MO", TRADITIONAL, "zh-TW"],
      ["a browser in Singapore", "en", null, "zh-SG", CHINESE, "zh-CN"],
      ["a saved choice of Simplified in Taiwan", "en", "zh-CN", "zh-TW", CHINESE, "zh-CN"],
    ];
    for (const [name, page, saved, language, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Spanish, Indonesian, Japanese, Korean or French for a browser, a saved choice and a page in it", async () => {
    const cases: [name: string, page: string, saved: string | null, language: string, languages: string[] | undefined, expected: string, lang: string][] = [
      ["a Spanish page", "es", null, "en-US", undefined, SPANISH, "es"],
      ["a saved choice of Spanish", "en", "es", "en-US", undefined, SPANISH, "es"],
      ["a Spanish browser with nothing saved", "en", null, "es-MX", undefined, SPANISH, "es"],
      ["a Spanish browser behind German", "en", null, "en-US", ["de-DE", "es-MX"], SPANISH, "es"],
      ["a saved choice of English in a Spanish browser", "en", "en", "es-MX", undefined, ENGLISH, "en"],
      ["an English browser first", "en", null, "en-US", ["en-US", "es"], ENGLISH, "en"],
      ["est is not Spanish", "en", null, "est", undefined, ENGLISH, "en"],
      ["an Indonesian page", "id", null, "en-US", undefined, INDONESIAN, "id"],
      ["a saved choice of Indonesian", "en", "id", "en-US", undefined, INDONESIAN, "id"],
      ["an Indonesian browser", "en", null, "id-ID", undefined, INDONESIAN, "id"],
      ["an Indonesian browser with the older tag", "en", null, "in-ID", undefined, INDONESIAN, "id"],
      ["a Korean page", "ko", null, "en-US", undefined, KOREAN, "ko"],
      ["a saved choice of Korean", "en", "ko", "en-US", undefined, KOREAN, "ko"],
      ["a Korean browser", "en", null, "ko-KR", undefined, KOREAN, "ko"],
      ["a Japanese page", "ja", null, "en-US", undefined, JAPANESE, "ja"],
      ["a saved choice of Japanese", "en", "ja", "en-US", undefined, JAPANESE, "ja"],
      ["a Japanese browser", "en", null, "ja-JP", undefined, JAPANESE, "ja"],
      ["jam is not Japanese", "en", null, "jam", undefined, ENGLISH, "en"],
      ["a French page", "fr", null, "en-US", undefined, FRENCH, "fr"],
      ["a saved choice of French", "en", "fr", "en-US", undefined, FRENCH, "fr"],
      ["a French browser in Canada with nothing saved", "en", null, "fr-CA", undefined, FRENCH, "fr"],
      ["fry is not French", "en", null, "fry", undefined, ENGLISH, "en"],
    ];
    for (const [name, page, saved, language, languages, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language, languages });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Russian for a browser, a saved choice and a page in it", async () => {
    const cases: [name: string, page: string, saved: string | null, language: string, languages: string[] | undefined, expected: string, lang: string][] = [
      ["a Russian page", "ru", null, "en-US", undefined, RUSSIAN, "ru"],
      ["a saved choice of Russian", "en", "ru", "en-US", undefined, RUSSIAN, "ru"],
      ["a Russian browser with nothing saved", "en", null, "ru-RU", undefined, RUSSIAN, "ru"],
      ["a Russian browser behind German", "en", null, "en-US", ["de-DE", "ru"], RUSSIAN, "ru"],
      ["a saved choice of English in a Russian browser", "en", "en", "ru-RU", undefined, ENGLISH, "en"],
      ["run is not Russian", "en", null, "run", undefined, ENGLISH, "en"],
    ];
    for (const [name, page, saved, language, languages, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language, languages });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Turkish for a Turkish browser, a saved choice of Turkish and a Turkish page", async () => {
    const cases: [name: string, page: string, saved: string | null, language: string, languages: string[] | undefined, expected: string, lang: string][] = [
      ["a Turkish page", "tr", null, "en-US", undefined, TURKISH, "tr"],
      ["a saved choice of Turkish", "en", "tr", "en-US", undefined, TURKISH, "tr"],
      ["a Turkish browser with nothing saved", "en", null, "tr-TR", undefined, TURKISH, "tr"],
      ["a Turkish browser behind German", "en", null, "en-US", ["de-DE", "tr-TR"], TURKISH, "tr"],
      ["a saved choice of English in a Turkish browser", "en", "en", "tr-TR", undefined, ENGLISH, "en"],
      ["a Spanish browser before Turkish", "en", null, "en-US", ["es-MX", "tr"], SPANISH, "es"],
      ["trv is not Turkish", "en", null, "trv", undefined, ENGLISH, "en"],
    ];
    for (const [name, page, saved, language, languages, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language, languages });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Portuguese for a Portuguese browser, a saved choice of Portuguese and a Portuguese page", async () => {
    const cases: [name: string, page: string, saved: string | null, languages: string[], expected: string, lang: string][] = [
      ["a Portuguese page", "pt-BR", null, ["en-US"], PORTUGUESE, "pt-BR"],
      ["a saved choice of Portuguese", "en", "pt-BR", ["en-US"], PORTUGUESE, "pt-BR"],
      ["a Brazilian browser with nothing saved", "en", null, ["pt-BR", "en"], PORTUGUESE, "pt-BR"],
      ["a browser from Portugal", "en", null, ["pt-PT"], PORTUGUESE, "pt-BR"],
      ["a saved choice of English in a Portuguese browser", "en", "en", ["pt-BR"], ENGLISH, "en"],
      ["a Spanish browser before Portuguese", "en", null, ["es", "pt-BR"], SPANISH, "es"],
    ];
    for (const [name, page, saved, languages, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", page);
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, languages });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Vietnamese for a Vietnamese browser and a saved choice of Vietnamese", async () => {
    const cases: [name: string, saved: string | null, languages: string[], expected: string, lang: string][] = [
      ["a Vietnamese browser with nothing saved", null, ["vi-VN"], VIETNAMESE, "vi"],
      ["a saved choice of Vietnamese", "vi", ["en-US"], VIETNAMESE, "vi"],
      ["a Vietnamese browser behind German", null, ["de-DE", "vi"], VIETNAMESE, "vi"],
      ["a saved choice of English in a Vietnamese browser", "en", ["vi-VN"], ENGLISH, "en"],
    ];
    for (const [name, saved, languages, expected, lang] of cases) {
      document.documentElement.setAttribute("lang", "en");
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, languages });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 says it in Thai for a Thai browser and a saved choice of Thai", async () => {
    const cases: [name: string, saved: string | null, language: string, expected: string, lang: string][] = [
      ["a saved choice of Thai", "th", "en-US", THAI, "th"],
      ["a Thai browser with nothing saved", null, "th-TH", THAI, "th"],
      ["a saved choice of English in a Thai browser", "en", "th-TH", ENGLISH, "en"],
    ];
    for (const [name, saved, language, expected, lang] of cases) {
      window.localStorage.clear();
      if (saved !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, saved);
      load({ modules: false, language });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), name).toEqual([expected]);
      expect(lines().map((line) => line.getAttribute("lang")), name).toEqual([lang]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 has words for every language that is switched on, and for no hidden one", async () => {
    const sentences = new Map<string, string>();
    for (const tag of SHOWN_LOCALES) {
      document.documentElement.setAttribute("lang", "en");
      window.localStorage.clear();
      window.localStorage.setItem(LOCALE_STORAGE_KEY, tag);
      load({ modules: false, language: "de-DE" });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.getAttribute("lang")), tag).toEqual([tag]);
      sentences.set(tag, lines()[0]?.textContent ?? "");
      lines()[0]?.remove();
    }
    expect(new Set(sentences.values()).size, "every switched-on language reads its own sentence").toBe(SHOWN_LOCALES.length);
    const hidden = (Object.keys(LOCALES) as Locale[]).filter((tag) => !(SHOWN_LOCALES as readonly string[]).includes(tag));
    for (const tag of hidden) {
      document.documentElement.setAttribute("lang", "en");
      window.localStorage.clear();
      window.localStorage.setItem(LOCALE_STORAGE_KEY, tag);
      load({ modules: false, language: "de-DE" });
      await vi.advanceTimersByTimeAsync(WAIT_MS);
      expect(lines().map((line) => line.textContent), tag).toEqual([ENGLISH]);
      expect(lines().map((line) => line.getAttribute("lang")), tag).toEqual(["en"]);
      lines()[0]?.remove();
    }
  });

  it("R9591000 reads the browser's languages as the client does", async () => {
    for (const tag of Object.keys(LOCALES) as Locale[]) {
      for (const start of LOCALES[tag].matches) {
        for (const probe of [start, `${start}-mx`]) {
          document.documentElement.setAttribute("lang", "en");
          window.localStorage.clear();
          load({ modules: false, languages: [probe] });
          await vi.advanceTimersByTimeAsync(WAIT_MS);
          expect(lines().map((line) => line.getAttribute("lang")), `${tag} ${probe}`).toEqual([bestLocale([probe])]);
          lines()[0]?.remove();
        }
      }
    }
  });

  it("R9591000 is written in ES5", () => {
    const problems = new Linter().verify(SOURCE, {
      languageOptions: { ecmaVersion: 5, sourceType: "script" },
    });
    expect(problems).toEqual([]);
  });
});
