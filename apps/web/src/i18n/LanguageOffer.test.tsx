// R9600000: the offer's row, its words and its two answers. When there is an offer to draw is
// net/languageOffer.test.ts's, where it sits shell/MenuShell.test.tsx's.

import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  LOCALES,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  countLocaleVisit,
  getLocale,
  getLocaleSwitch,
  initLocale,
  resetLocale,
  resetLocaleForTests,
  setLocale,
  type Dictionary,
} from "./i18n.ts";
import { OFFER_ANSWERED_KEY, askForLanguageOffer, resetLanguageOfferForTests, useLanguageOffer } from "../net/languageOffer.ts";
import { at, stubServer, type StubServer } from "../test/stubServer.ts";
import { languageOfferTestid } from "./LanguageOffer.tsx";
import { OFFERS } from "./offerTable.ts";

function Slot(): ReactElement | null {
  const offer = useLanguageOffer();
  return offer === null ? null : <offer.Row tag={offer.tag} />;
}

let server: StubServer;

/** A visit: the page drawn in English on a connection from China, the offer asked for. */
async function visit(): Promise<void> {
  await act(() => initLocale());
  render(<Slot />);
  await act(() => askForLanguageOffer());
}

/** The device's next visit: the page's own memory is gone, its storage is not. */
function nextVisit(): void {
  cleanup();
  const kept = [LOCALE_STORAGE_KEY, OFFER_ANSWERED_KEY].map((key) => [key, window.localStorage.getItem(key)] as const);
  resetLocaleForTests();
  resetLanguageOfferForTests();
  for (const [key, value] of kept) if (value !== null) window.localStorage.setItem(key, value);
}

const row = (): HTMLElement | null => screen.queryByTestId(languageOfferTestid.row);

beforeEach(() => {
  window.localStorage.clear();
  resetLocaleForTests();
  resetLanguageOfferForTests();
  at("/");
  vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
  server = stubServer(() => ({ status: 200, body: { country: "CN" } }));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("R9600000 the language offer", () => {
  it("R9600000 the offer is in its own language, and the page stays in English", async () => {
    await visit();
    const offer = await screen.findByTestId(languageOfferTestid.row);
    expect(offer).toHaveAttribute("lang", "zh-CN");
    expect(offer).toHaveTextContent(OFFERS["zh-CN"].line);
    expect(screen.getByRole("region", { name: OFFERS["zh-CN"].line })).toBe(offer);
    expect(screen.getByTestId(languageOfferTestid.yes)).toHaveTextContent("好的");
    // The way out is a ✕, named in the page's language, for a reader who knows only that one.
    const close = screen.getByTestId(languageOfferTestid.no);
    expect(close).toHaveTextContent("");
    expect(close).toHaveAccessibleName("Close");
    expect(close).toHaveAttribute("lang", "en");
    expect(getLocale()).toBe("en");
    expect(document.documentElement.lang).toBe("en");
    expect(document.activeElement).toBe(document.body);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
  });

  // Unspecified: R9600000 has an answered offer never return, and names no second tab.
  it("an offer answered in another tab stays up in this one until it is answered or loaded again", async () => {
    await visit();
    await screen.findByTestId(languageOfferTestid.row);
    act(() => {
      window.localStorage.setItem(OFFER_ANSWERED_KEY, "1");
      window.dispatchEvent(new StorageEvent("storage", { key: OFFER_ANSWERED_KEY, newValue: "1" }));
    });
    expect(row()).not.toBeNull();
    nextVisit();
    await visit();
    expect(row()).toBeNull();
  });

  it("R9600000 Yes switches and is remembered", async () => {
    await visit();
    await userEvent.click(await screen.findByTestId(languageOfferTestid.yes));
    await waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
    expect(row()).toBeNull();
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("zh-CN");
    await waitFor(() => {
      expect(window.localStorage.getItem(OFFER_ANSWERED_KEY)).not.toBeNull();
    });

    // Past settings' reset, which goes back to an English first visit.
    await act(() => resetLocale());
    nextVisit();
    server.calls.length = 0;
    await visit();
    expect(server.calls).toEqual([]);
    expect(row()).toBeNull();
  });

  it("R9600000 the ✕ is remembered, past settings' reset", async () => {
    await visit();
    await userEvent.click(await screen.findByTestId(languageOfferTestid.no));
    expect(row()).toBeNull();
    expect(getLocale()).toBe("en");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();

    await act(() => resetLocale());
    nextVisit();
    server.calls.length = 0;
    await visit();
    expect(server.calls).toEqual([]);
    expect(row()).toBeNull();
  });

  it("R9600000 an offer left unanswered comes back on the next visit", async () => {
    await visit();
    expect(await screen.findByTestId(languageOfferTestid.row)).toBeInTheDocument();
    nextVisit();
    await visit();
    expect(await screen.findByTestId(languageOfferTestid.row)).toBeInTheDocument();
  });

  it("R9600000 a Yes that does not load keeps the offer and records nothing", async () => {
    await visit();
    const load = vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockRejectedValue(new Error("offline"));
    await userEvent.click(await screen.findByTestId(languageOfferTestid.yes));
    await waitFor(() => {
      expect(getLocaleSwitch().failed).toBe("zh-CN");
    });
    expect(load).toHaveBeenCalledTimes(1);
    expect(row()).not.toBeNull();
    expect(screen.getByTestId(languageOfferTestid.yes)).toBeEnabled();
    expect(window.localStorage.getItem(OFFER_ANSWERED_KEY)).toBeNull();
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
    // The language button says so until the device settles.
    expect(screen.queryByTestId("language-switch-failed-offer")).toBeNull();
  });

  it("R9600000 a settled device, which has no language button, hears of a failed Yes beside the offer", async () => {
    window.localStorage.setItem(LOCALE_VISITS_STORAGE_KEY, "5");
    countLocaleVisit();
    await visit();
    vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockRejectedValue(new Error("offline"));
    await userEvent.click(await screen.findByTestId(languageOfferTestid.yes));
    expect(await screen.findByTestId("language-switch-failed-offer")).toHaveTextContent("Couldn't switch to 简体中文");
  });

  it("R9600000 choosing a language elsewhere takes the offer away", async () => {
    const choices: ReadonlyArray<readonly [string, () => Promise<unknown> | void]> = [
      // Settings' Language row, English included.
      ["English in settings", () => setLocale("en")],
      ["settings' reset", () => resetLocale()],
      [
        "another tab's choice of the language shown",
        () => {
          window.localStorage.setItem(LOCALE_STORAGE_KEY, "en");
          window.dispatchEvent(new StorageEvent("storage", { key: LOCALE_STORAGE_KEY }));
        },
      ],
    ];
    for (const [name, choose] of choices) {
      nextVisit();
      window.localStorage.clear();
      await visit();
      expect(await screen.findByTestId(languageOfferTestid.row), name).toBeInTheDocument();
      await act(async () => {
        await choose();
      });
      expect(row(), name).toBeNull();
    }
  });
});
