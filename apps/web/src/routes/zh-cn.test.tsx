// R9232000: a Chinese twin's address (`/zh-cn/…`) in the client: the same screen, drawn in Chinese whatever the device chose,
// which it does not overwrite; the prefix goes in place when the language becomes English. The static pages are
// static-pages.test.ts's, the router's reading of the prefix navigate.test.ts's.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { closeInspect } from "../cards/index.ts";
import {
  LOCALES,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  getLocale,
  resetLocaleForTests,
  setLocale,
} from "../i18n/i18n.ts";
import { bootLocale } from "../net/addressLanguage.ts";
import { SITE_ORIGIN, navigate, paths } from "../net/navigate.ts";
import { screenful } from "../test/poolLayout.ts";
import { traverse } from "../test/flush.ts";
import { at } from "../test/stubServer.ts";
import { shellTestid } from "../auth/testids.ts";

vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../cards/art/CardArt.tsx")>()),
  CardArt: () => null,
}));

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
  const { mockedPoolWindow } = await import("../test/poolLayout.ts");
  return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
});

const { App } = await import("../main.tsx");

/** A lazily-imported route chunk, and a pool of every card, can outrun the 1 s default. */
const SLOW = { timeout: 10_000 } as const;

const canonical = (): string | null => document.head.querySelector('link[rel="canonical"]')?.getAttribute("href") ?? null;

const alternates = (): string[] =>
  [...document.head.querySelectorAll('link[rel="alternate"][hreflang]')].map(
    (link) => `${link.getAttribute("hreflang") ?? ""} ${link.getAttribute("href") ?? ""}`,
  );

const pairOf = (path: string, chinese: string): string[] => [
  `en ${SITE_ORIGIN}${path}`,
  `zh-CN ${SITE_ORIGIN}${chinese}`,
  `x-default ${SITE_ORIGIN}${path}`,
];

/** A full load of `path` on a device that chose `device`, or chose nothing: boot, then the first render. */
async function load(path: string, device: "en" | "zh-CN" | null = "en"): Promise<void> {
  if (device !== null) window.localStorage.setItem(LOCALE_STORAGE_KEY, device);
  at(path);
  await act(async () => {
    await bootLocale();
  });
  render(<App />);
}

const almanacIn = (title: string): Promise<HTMLElement> => screen.findByRole("heading", { level: 1, name: title }, SLOW);

beforeEach(() => {
  resetLocaleForTests();
  window.localStorage.clear();
  screenful();
  // No server: a screen that asked one would sit on it.
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
});

afterEach(() => {
  closeInspect();
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  resetLocaleForTests();
  document.head.querySelectorAll('link[rel="canonical"], link[rel="alternate"]').forEach((link) => link.remove());
});

describe("R9232000 a Chinese twin's address in the client", { timeout: 30_000 }, () => {
  it("R9232000 /zh-cn/almanac draws in Chinese on a device set to English and leaves its choice and visit count alone", async () => {
    await load("/zh-cn/almanac");
    await almanacIn("卡牌图鉴");
    expect(getLocale()).toBe("zh-CN");
    expect(document.documentElement.lang).toBe("zh-CN");
    expect(window.location.pathname).toBe("/zh-cn/almanac");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("en");
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBeNull();
    expect(screen.getByTestId("language-nav")).toBeInTheDocument();
    expect(canonical()).toBe(`${SITE_ORIGIN}/zh-cn/almanac`);
    expect(alternates()).toEqual(pairOf("/almanac", "/zh-cn/almanac"));
  });

  it("R9232000 choosing English there lands on /almanac in place", async () => {
    await load("/zh-cn/almanac?card=x#top");
    await almanacIn("卡牌图鉴");
    const entries = window.history.length;
    // R9602000: the button passes Spanish on its way to English, and only Chinese has an address of its own.
    fireEvent.click(screen.getByTestId("language-nav"));
    await almanacIn("Almanaque");
    expect(window.location.pathname).toBe(paths.almanac);
    fireEvent.click(screen.getByTestId("language-nav"));
    await almanacIn("Almanac");
    expect(window.location.pathname).toBe(paths.almanac);
    expect(window.location.search).toBe("?card=x");
    expect(window.location.hash).toBe("#top");
    expect(window.history.length).toBe(entries);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("en");
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);
    expect(alternates()).toEqual(pairOf("/almanac", "/zh-cn/almanac"));
  });

  it("R9232000 a link inside the app keeps Chinese at the plain address", async () => {
    await load("/zh-cn/almanac");
    await almanacIn("卡牌图鉴");
    act(() => {
      navigate(paths.landing);
    });
    expect(window.location.pathname).toBe("/");
    await waitFor(() => {
      expect(screen.getByTestId("landing-play")).toHaveTextContent("开始游戏");
    }, SLOW);
    expect(getLocale()).toBe("zh-CN");
    expect(canonical()).toBe(`${SITE_ORIGIN}/`);
    expect(alternates()).toEqual(pairOf("/", "/zh-cn"));
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("en");
  });

  it("R9232000 Back to a prefixed address after choosing English drops the prefix", async () => {
    await load("/zh-cn/almanac");
    await almanacIn("卡牌图鉴");
    act(() => {
      navigate(paths.landing);
    });
    await act(async () => {
      await setLocale("en");
    });
    await traverse(() => {
      window.history.back();
    });
    await almanacIn("Almanac");
    expect(window.location.pathname).toBe(paths.almanac);
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);
  });

  it.each([
    ["en", "Almanac"],
    ["zh-CN", "卡牌图鉴"],
  ] as const)("R9232000 /almanac follows the device's choice (%s)", async (device, title) => {
    await load(paths.almanac, device);
    await almanacIn(title);
    expect(getLocale()).toBe(device);
    expect(window.location.pathname).toBe(paths.almanac);
    expect(canonical()).toBe(`${SITE_ORIGIN}/almanac`);
    // R1916000: a plain address counts the visit.
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("1");
  });

  it("R9232000 /zh-cn/decks shows the 404 screen, in the device's language", async () => {
    await load("/zh-cn/decks");
    const panel = await screen.findByTestId(shellTestid.notFound, {}, SLOW);
    expect(panel).toHaveTextContent("That page doesn't exist.");
    expect(panel).toHaveTextContent("/zh-cn/decks");
    expect(canonical()).toBeNull();
    expect(alternates()).toEqual([]);
  });

  it("R9232000 a dictionary that does not load at boot leaves the prefix for a reload to try again", async () => {
    vi.spyOn(LOCALES["zh-CN"], "load").mockRejectedValue(new Error("offline"));
    await load("/zh-cn/almanac");
    await almanacIn("Almanac");
    expect(window.location.pathname).toBe("/zh-cn/almanac");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("en");
  });

  it("R9564000 a Chinese address keeps its prefix through a failed start and turns Chinese when a try lands", async () => {
    vi.spyOn(LOCALES["zh-CN"], "load").mockRejectedValueOnce(new Error("offline"));
    await load("/zh-cn/almanac");
    await almanacIn("Almanac");
    expect(window.location.pathname).toBe("/zh-cn/almanac");
    // The network returning brings the waiting try forward.
    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    await almanacIn("卡牌图鉴");
    expect(window.location.pathname).toBe("/zh-cn/almanac");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("en");
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBeNull();
  });
});
