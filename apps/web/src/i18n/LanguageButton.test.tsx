// R1916000: the language button leaves the top bar once the device has settled on its language; settings' Language row stays.
// R7329000: the board draws none at any count.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Board from "../game/Board.tsx";
import { BackLink } from "../routes/nav.tsx";
import { LanguageSelect } from "../settings/controls.tsx";
import { SETTINGS_SLOTS } from "../settings/slots.ts";
import { fullBoardView } from "../test/fixtures.ts";
import LanguageButton from "./LanguageButton.tsx";
import {
  countLocaleVisit,
  getLocale,
  isLocaleSettled,
  isLocaleUnsaved,
  LANGUAGE_SETTLED_VISITS,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  resetLocaleForTests,
} from "./i18n.ts";

beforeEach(() => {
  resetLocaleForTests();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  resetLocaleForTests();
});

function screens(): void {
  render(
    <>
      <BackLink />
      <Board view={fullBoardView()} />
    </>,
  );
}

function settleDevice(): void {
  act(() => {
    for (let i = 0; i < LANGUAGE_SETTLED_VISITS; i++) countLocaleVisit();
  });
}

describe("R1916000 the language button once the device has settled", () => {
  it("R1916000 R7329000 the nav shows the language button below LANGUAGE_SETTLED_VISITS boots and drops it once reached, and the board never shows one", () => {
    for (let visit = 1; visit < LANGUAGE_SETTLED_VISITS; visit++) {
      countLocaleVisit();
      expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe(String(visit));
      screens();
      expect(screen.getByTestId("language-nav")).toBeInTheDocument();
      // R7329000: the board's language is the settings' alone, the device's first visits included.
      expect(screen.queryByTestId("language-game")).toBeNull();
      cleanup();
    }
    countLocaleVisit();
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe(String(LANGUAGE_SETTLED_VISITS));
    screens();
    expect(screen.queryByTestId("language-nav")).toBeNull();
    expect(screen.queryByTestId("language-game")).toBeNull();
    expect(screen.getByTestId("settings-open-nav")).toBeInTheDocument();
    expect(screen.getByTestId("settings-open-game")).toBeInTheDocument();
  });

  it("R1916000 a language change from settings or the button, or settings' reset, sets the count to 0 and brings the button back", async () => {
    settleDevice();
    render(
      <>
        <BackLink />
        <LanguageSelect />
      </>,
    );
    expect(screen.queryByTestId("language-nav")).toBeNull();
    fireEvent.change(screen.getByTestId("setting-language"), { target: { value: "zh-CN" } });
    await vi.waitFor(() => {
      expect(screen.getByTestId("language-nav")).toBeInTheDocument();
    });
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("0");
    expect(getLocale()).toBe("zh-CN");

    act(() => {
      for (let i = 0; i < LANGUAGE_SETTLED_VISITS - 1; i++) countLocaleVisit();
    });
    expect(screen.getByTestId("language-nav")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("language-nav"));
    await vi.waitFor(() => {
      expect(getLocale()).toBe("en");
    });
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("0");
    act(() => {
      for (let i = 0; i < LANGUAGE_SETTLED_VISITS - 1; i++) countLocaleVisit();
    });
    // Without the reset the count would have passed LANGUAGE_SETTLED_VISITS and the button would be gone.
    expect(screen.getByTestId("language-nav")).toBeInTheDocument();

    settleDevice();
    expect(screen.queryByTestId("language-nav")).toBeNull();
    act(() => {
      SETTINGS_SLOTS.find((slot) => slot.id === "language")?.reset?.();
    });
    await vi.waitFor(() => {
      expect(screen.getByTestId("language-nav")).toBeInTheDocument();
    });
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("0");
  });

  it("R1916000 with storage blocked the device never settles and the button always shows", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    for (let i = 0; i < LANGUAGE_SETTLED_VISITS + 1; i++) countLocaleVisit();
    expect(isLocaleSettled()).toBe(false);
    vi.restoreAllMocks();
    screens();
    // The button reads no storage at render, only the boot's count does. The board draws none (R7329000).
    expect(screen.getByTestId("language-nav")).toBeInTheDocument();
    expect(screen.queryByTestId("language-game")).toBeNull();

    // Write-only failure.
    cleanup();
    window.localStorage.setItem(LOCALE_VISITS_STORAGE_KEY, String(LANGUAGE_SETTLED_VISITS));
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    countLocaleVisit();
    expect(isLocaleSettled()).toBe(false);
  });

  it("R1916000 settings' Language row renders at every count and its hint names the top button only while it shows", () => {
    render(<LanguageSelect />);
    expect(screen.getByTestId("setting-language")).toBeInTheDocument();
    expect(
      screen.getByText(
        "The screens and the cards read in this language. The button at the top of every screen switches it too.",
      ),
    ).toBeInTheDocument();
    settleDevice();
    expect(screen.getByTestId("setting-language")).toBeInTheDocument();
    expect(screen.getByText("The screens and the cards read in this language.")).toBeInTheDocument();
    expect(screen.queryByText(/The button at the top of every screen/u)).toBeNull();
  });
});

describe("R6984000 a preference the device refused to keep", () => {
  it("R6984000 a refused button switch shows the notice with Try again beside the button, and retry keeps it", async () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      render(<LanguageButton placement="nav" />);
      fireEvent.click(screen.getByTestId("language-nav"));
      await vi.waitFor(() => {
        expect(getLocale()).toBe("zh-CN");
      });
      expect(isLocaleUnsaved()).toBe(true);
      expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
      // The switch already landed, so the notice reads in the new language.
      expect(screen.getByTestId("storage-notice-language-nav")).toBeInTheDocument();
      expect(screen.getByTestId("storage-retry-language-nav")).toBeInTheDocument();
    } finally {
      setItem.mockRestore();
    }
    fireEvent.click(screen.getByTestId("storage-retry-language-nav"));
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("zh-CN");
    expect(isLocaleUnsaved()).toBe(false);
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();
  });

  it("R6984000 with storage working the button never shows the notice", async () => {
    render(<LanguageButton placement="nav" />);
    fireEvent.click(screen.getByTestId("language-nav"));
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();
    expect(isLocaleUnsaved()).toBe(false);
  });
});
