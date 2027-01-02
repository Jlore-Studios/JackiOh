// R9600000: when the visitor's country is asked for, and what it may offer (net/languageOffer.ts). The row it draws is
// i18n/LanguageOffer.test.tsx's, the Worker's answer apps/edge/src/country.test.ts's.

import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  LOCALES,
  LOCALE_STORAGE_KEY,
  bestLocale,
  getLocale,
  initLocale,
  isStartLocaleOwed,
  resetLocaleForTests,
  type Dictionary,
  type Locale,
} from "../i18n/i18n.ts";
import { at, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { COUNTRY_PATH } from "./countryPath.ts";
import {
  COUNTRY_TIMEOUT_MS,
  askForLanguageOffer,
  declineLanguageOffer,
  resetLanguageOfferForTests,
  startLanguageOffer,
  useLanguageOffer,
} from "./languageOffer.ts";
import { navigate, paths } from "./navigate.ts";
import { languageOfCountry } from "../i18n/offerTable.ts";

/** The game's languages were Portuguese hidden. */
const WITHOUT_PORTUGUESE: readonly Locale[] = ["en", "zh-CN", "es", "id"];

function browser(...languages: string[]): void {
  vi.spyOn(window.navigator, "languages", "get").mockReturnValue(languages);
}

function worker(reply: Reply | (() => Promise<Reply>)): StubServer {
  return stubServer((call) => (call.path === COUNTRY_PATH ? (typeof reply === "function" ? reply() : reply) : undefined));
}

const from = (country: string | null): StubServer => worker({ status: 200, body: { country } });

/** What the menus would draw: the offered language, or null. */
function offered(): () => Locale | null {
  const { result } = renderHook(() => useLanguageOffer());
  return () => result.current?.tag ?? null;
}

async function ask(languages?: readonly Locale[]): Promise<void> {
  await act(() => askForLanguageOffer(languages));
}

beforeEach(() => {
  window.localStorage.clear();
  resetLocaleForTests();
  resetLanguageOfferForTests();
  at("/");
  browser("en-US", "en");
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("R9600000 the steps before the country", () => {
  it("R9600000 a language chosen on this device asks for no country", async () => {
    const server = from("CN");
    const tag = offered();
    for (const chosen of ["en", "zh-CN"] as const) {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, chosen);
      await act(() => initLocale());
      await ask();
      expect(getLocale()).toBe(chosen);
    }
    expect(server.calls).toEqual([]);
    expect(tag()).toBeNull();
  });

  it("R9600000 a language in the address asks for no country, even when it did not load", async () => {
    const server = from("CN");
    await act(() => initLocale("zh-CN"));
    await ask();
    expect(getLocale()).toBe("zh-CN");

    resetLocaleForTests();
    vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockRejectedValue(new Error("offline"));
    await act(() => initLocale("zh-CN"));
    expect(getLocale()).toBe("en");
    await ask();
    expect(server.calls).toEqual([]);
  });

  it("R9600000 a Spanish browser opens in Spanish with no country request", async () => {
    const server = from("ES");
    browser("es-ES", "en");
    expect(bestLocale(window.navigator.languages)).toBe("es");
    await act(() => initLocale());
    expect(getLocale()).toBe("es");
    await ask();
    expect(server.calls).toEqual([]);
  });

  it("R9600000 a Chinese browser opens in Chinese with no country request", async () => {
    const server = from("BR");
    browser("zh-CN", "en");
    await act(() => initLocale());
    expect(getLocale()).toBe("zh-CN");
    await ask();
    expect(server.calls).toEqual([]);
  });

  it("R9600000 a start whose language did not load asks for no country", async () => {
    const server = from("CN");
    browser("zh-CN", "en");
    vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockRejectedValue(new Error("offline"));
    await act(() => initLocale());
    expect(getLocale()).toBe("en");
    expect(isStartLocaleOwed()).toBe(true);
    await ask();
    expect(server.calls).toEqual([]);
  });
});

describe("R9600000 the country's offer", () => {
  it("R9600000 an English browser in Brazil is offered Portuguese, and nothing where it is hidden", async () => {
    const server = from("BR");
    const tag = offered();
    await act(() => initLocale());
    await ask(WITHOUT_PORTUGUESE);
    expect(server.to("GET", COUNTRY_PATH)).toHaveLength(1);
    expect(tag()).toBeNull();

    resetLanguageOfferForTests();
    const next = offered();
    await ask();
    await waitFor(() => {
      expect(next()).toBe("pt-BR");
    });
    expect(getLocale()).toBe("en");
    expect(document.documentElement.lang).toBe("en");
  });

  it("R9600000 an English browser in Indonesia is offered Indonesian", async () => {
    const server = from("ID");
    const tag = offered();
    await act(() => initLocale());
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("id");
    });
    expect(server.to("GET", COUNTRY_PATH)).toHaveLength(1);
    expect(getLocale()).toBe("en");
  });

  it("R9600000 an English browser in Japan is offered Japanese", async () => {
    const server = from("JP");
    const tag = offered();
    await act(() => initLocale());
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("ja");
    });
    expect(server.to("GET", COUNTRY_PATH)).toHaveLength(1);
    expect(getLocale()).toBe("en");
  });

  it("R9600000 an English browser in Russia is offered Russian", async () => {
    const server = from("RU");
    const tag = offered();
    await act(() => initLocale());
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("ru");
    });
    expect(server.to("GET", COUNTRY_PATH)).toHaveLength(1);
    expect(getLocale()).toBe("en");
  });

  it("R9600000 an English browser in Taiwan, Hong Kong or Macao is offered Traditional Chinese", async () => {
    await act(() => initLocale());
    for (const country of ["TW", "HK", "MO"]) {
      resetLanguageOfferForTests();
      from(country);
      const tag = offered();
      await ask();
      await waitFor(() => {
        expect(tag(), country).toBe("zh-TW");
      });
    }
    expect(getLocale()).toBe("en");
  });

  it("R9600000 an English browser in Vietnam is offered Vietnamese", async () => {
    from("VN");
    const tag = offered();
    await act(() => initLocale());
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("vi");
    });
    expect(getLocale(), "an offer changes nothing by itself").toBe("en");
  });

  it("R9600000 a browser whose language the game lacks is offered the country's too", async () => {
    from("CN");
    browser("pl-PL");
    const tag = offered();
    await act(() => initLocale());
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("zh-CN");
    });
  });

  it("R9600000 a country with no clear language offers nothing", async () => {
    await act(() => initLocale());
    for (const country of ["CA", "BE", "CH", "SG", "T1", "US", null]) {
      resetLanguageOfferForTests();
      const server = from(country);
      const tag = offered();
      await ask();
      expect(server.calls, String(country)).toHaveLength(1);
      expect(tag(), String(country)).toBeNull();
    }
  });

  it("R9600000 France is offered French once it is on, and Canada, Belgium and Switzerland are not", () => {
    const offered: readonly Locale[] = ["en", "zh-CN", "es", "fr"];
    expect(languageOfCountry("FR", offered)).toBe("fr");
    expect(languageOfCountry("MC", offered)).toBe("fr");
    for (const country of ["CA", "BE", "CH"]) expect(languageOfCountry(country, offered), country).toBeNull();
    expect(languageOfCountry("FR", ["en", "zh-CN", "es"]), "hidden").toBeNull();
  });

  it("R9600000 Germany and Austria are offered German once it is on, and Switzerland is not", () => {
    const offered: readonly Locale[] = ["en", "zh-CN", "es", "de"];
    expect(languageOfCountry("DE", offered)).toBe("de");
    expect(languageOfCountry("AT", offered)).toBe("de");
    expect(languageOfCountry("CH", offered)).toBeNull();
    expect(languageOfCountry("DE", ["en", "zh-CN", "es"]), "hidden").toBeNull();
  });

  it("R9600000 Italy and San Marino are offered Italian once it is on", () => {
    const offered: readonly Locale[] = ["en", "zh-CN", "es", "it"];
    expect(languageOfCountry("IT", offered)).toBe("it");
    expect(languageOfCountry("SM", offered)).toBe("it");
    expect(languageOfCountry("IT", ["en", "zh-CN", "es"]), "hidden").toBeNull();
  });

  it("R9600000 Russia, Belarus, Kazakhstan and Kyrgyzstan are offered Russian once it is on, and Ukraine is not", () => {
    const offered: readonly Locale[] = ["en", "zh-CN", "es", "ru"];
    for (const country of ["RU", "BY", "KZ", "KG"]) expect(languageOfCountry(country, offered), country).toBe("ru");
    for (const country of ["UA", "MD", "AM", "UZ", "LV"]) expect(languageOfCountry(country, offered), country).toBeNull();
    expect(languageOfCountry("RU", ["en", "zh-CN", "es"]), "hidden").toBeNull();
  });

  it("R9600000 a failed, slow or unreadable answer offers nothing", async () => {
    await act(() => initLocale());
    const answers: Reply[] = [
      { status: 500, body: { country: "CN" } },
      { status: 404 },
      // No JSON, as a host with no Worker may answer.
      { status: 200 },
      { status: 200, body: { country: 7 } },
    ];
    for (const reply of answers) {
      resetLanguageOfferForTests();
      const server = worker(reply);
      const tag = offered();
      await ask();
      await ask();
      expect(server.calls, "one request, no retry").toHaveLength(1);
      expect(tag()).toBeNull();
    }

    resetLanguageOfferForTests();
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
    const offline = offered();
    await ask();
    expect(offline()).toBeNull();

    resetLanguageOfferForTests();
    vi.useFakeTimers();
    let answer: (reply: Reply) => void = () => undefined;
    worker(
      () =>
        new Promise<Reply>((resolve) => {
          answer = resolve;
        }),
    );
    const slow = offered();
    const asked = askForLanguageOffer();
    await act(() => vi.advanceTimersByTimeAsync(COUNTRY_TIMEOUT_MS));
    await asked;
    await act(async () => {
      answer({ status: 200, body: { country: "CN" } });
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(slow()).toBeNull();
  });

  it("R9600000 a language chosen while the answer is out has the last word", async () => {
    await act(() => initLocale());
    let answer: (reply: Reply) => void = () => undefined;
    worker(
      () =>
        new Promise<Reply>((resolve) => {
          answer = resolve;
        }),
    );
    const tag = offered();
    const asked = askForLanguageOffer();
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "en");
    await act(async () => {
      answer({ status: 200, body: { country: "CN" } });
      await asked;
    });
    expect(tag()).toBeNull();
  });

  it("R9600000 the ✕ holds where storage keeps nothing", async () => {
    from("CN");
    await act(() => initLocale());
    const tag = offered();
    await ask();
    await waitFor(() => {
      expect(tag()).toBe("zh-CN");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    act(declineLanguageOffer);
    expect(tag()).toBeNull();
  });
});

describe("R9600000 when the page asks", () => {
  it("R9600000 a screen other than Home sends no request, and the first move Home asks once", async () => {
    vi.useFakeTimers();
    const server = from("CN");
    at(paths.practice);
    await initLocale();
    startLanguageOffer(Promise.resolve());
    await act(() => vi.advanceTimersByTimeAsync(5_000));
    expect(server.calls).toEqual([]);

    for (const other of [paths.tower, paths.collection, paths.privacy]) {
      act(() => {
        navigate(other);
      });
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(server.calls, other).toEqual([]);
    }

    act(() => {
      navigate(paths.landing);
    });
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(server.to("GET", COUNTRY_PATH)).toHaveLength(1);

    act(() => {
      navigate(paths.practice);
    });
    act(() => {
      navigate(paths.landing);
    });
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(server.calls).toHaveLength(1);
  });

  it("R9600000 Home asks only once the first screen has been drawn and the page is idle", async () => {
    vi.useFakeTimers();
    const server = from("CN");
    await initLocale();
    let drawn: () => void = () => undefined;
    startLanguageOffer(
      new Promise<void>((resolve) => {
        drawn = resolve;
      }),
    );
    await act(() => vi.advanceTimersByTimeAsync(5_000));
    expect(server.calls).toEqual([]);
    drawn();
    await act(() => vi.advanceTimersByTimeAsync(5_000));
    expect(server.calls).toHaveLength(1);
  });
});
