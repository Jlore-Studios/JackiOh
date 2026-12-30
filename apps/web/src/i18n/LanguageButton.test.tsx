// R1916000: the language button leaves the top bar once the device has settled on its language; settings' Language row stays.
// R7329000: the board draws none at any count. R9598000: it opens the list of languages.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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
  LOCALES,
  LOCALE_LOAD_TIMEOUT_MS,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  resetLocaleForTests,
  SHOWN_LOCALES,
  type Dictionary,
  type Locale,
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

/** Picks a language from the button's list, as a reader does. */
function pick(tag: Locale): void {
  fireEvent.click(screen.getByTestId("language-nav"));
  fireEvent.click(screen.getByTestId(`language-option-${tag}`));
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
    pick("en");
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
      pick("zh-CN");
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
    pick("zh-CN");
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();
    expect(isLocaleUnsaved()).toBe(false);
  });
});

type Load = { resolve: (dictionary: Dictionary) => void; reject: (cause: Error) => void };

function stalledLoad(): Load[] {
  const calls: Load[] = [];
  vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockImplementation(
    () =>
      new Promise<Dictionary>((resolve, reject) => {
        calls.push({ resolve, reject });
      }),
  );
  return calls;
}

describe("R7681000 the language switch answers while its dictionary loads", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R7681000 the button is disabled and busy from the tap until the language is in, then the notice never shows", async () => {
    const calls = stalledLoad();
    render(<LanguageButton placement="nav" />);
    const button = screen.getByTestId("language-nav");
    expect(button).toBeEnabled();
    pick("zh-CN");
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-busy", "true");
    expect(screen.getByTestId("language-switching-nav")).toHaveTextContent("Switching to 简体中文…");
    await act(async () => {
      calls[0]?.resolve({});
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(button).toBeEnabled();
    expect(button).not.toHaveAttribute("aria-busy");
    expect(screen.queryByTestId("language-switching-nav")).toBeNull();
    expect(screen.queryByTestId("language-switch-failed-nav")).toBeNull();
    expect(getLocale()).toBe("zh-CN");
  });

  it("R7681000 a stalled load ends at the timeout with the old language, a notice naming the switch, and a button that retries", async () => {
    const calls = stalledLoad();
    render(<LanguageButton placement="nav" />);
    const button = screen.getByTestId("language-nav");
    pick("zh-CN");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS - 1);
    });
    expect(button).toBeDisabled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(button).toBeEnabled();
    expect(getLocale()).toBe("en");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
    expect(isLocaleUnsaved()).toBe(false);
    expect(screen.getByTestId("language-switch-failed-nav")).toHaveTextContent(
      "Couldn't switch to 简体中文, so the screens stay in English. Try again.",
    );
    // No storage notice after a switch that did not happen.
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();

    pick("zh-CN");
    expect(screen.queryByTestId("language-switch-failed-nav")).toBeNull();
    expect(button).toBeDisabled();
    await act(async () => {
      calls[1]?.resolve({});
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(getLocale()).toBe("zh-CN");
    expect(button).toBeEnabled();
    expect(screen.queryByTestId("language-switch-failed-nav")).toBeNull();
  });

  it("R7681000 the settings Language row shows the same busy state and notice, and a tap on one surface disables the other", async () => {
    stalledLoad();
    render(
      <>
        <LanguageButton placement="nav" />
        <LanguageSelect />
      </>,
    );
    const select = screen.getByTestId("setting-language");
    fireEvent.change(select, { target: { value: "zh-CN" } });
    expect(select).toBeDisabled();
    expect(screen.getByTestId("language-nav")).toBeDisabled();
    expect(screen.getByTestId("language-switching-settings")).toBeInTheDocument();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    });
    expect(select).toBeEnabled();
    expect(screen.getByTestId("language-nav")).toBeEnabled();
    expect(select).toHaveValue("en");
    expect(screen.getByTestId("language-switch-failed-settings")).toBeInTheDocument();
    expect(screen.getByTestId("language-switch-failed-nav")).toBeInTheDocument();
  });

  it("R7681000 a refused persist still shows the R6984000 notice after a successful switch", async () => {
    const calls = stalledLoad();
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    render(<LanguageButton placement="nav" />);
    pick("zh-CN");
    await act(async () => {
      calls[0]?.resolve({});
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(getLocale()).toBe("zh-CN");
    expect(screen.getByTestId("storage-notice-language-nav")).toBeInTheDocument();
    setItem.mockRestore();
  });

  it("R7681000 a failed button switch shows no storage notice even when an earlier switch's write was refused", async () => {
    const calls = stalledLoad();
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    render(
      <>
        <LanguageButton placement="nav" />
        <LanguageSelect />
      </>,
    );
    // The settings row's two switches are refused by storage, so the flag is set while this button never armed its notice.
    const select = screen.getByTestId("setting-language");
    fireEvent.change(select, { target: { value: "zh-CN" } });
    await act(async () => {
      calls[0]?.resolve({});
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(getLocale()).toBe("zh-CN");
    fireEvent.change(select, { target: { value: "en" } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(getLocale()).toBe("en");
    expect(isLocaleUnsaved()).toBe(true);
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();

    // The button's own switch now stalls past the timeout: nothing was written, so it says nothing about storage.
    pick("zh-CN");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(LOCALE_LOAD_TIMEOUT_MS);
    });
    expect(calls).toHaveLength(2);
    expect(getLocale()).toBe("en");
    expect(isLocaleUnsaved()).toBe(true);
    expect(screen.getByTestId("language-switch-failed-nav")).toBeInTheDocument();
    expect(screen.queryByTestId("storage-notice-language-nav")).toBeNull();
    setItem.mockRestore();
  });
});

describe("R9598000 the list of languages", () => {
  const rows = (): HTMLElement[] => screen.getAllByRole("menuitemradio");

  it("R9598000 the list names every shown language in its own words, the current one checked", () => {
    render(<LanguageButton placement="nav" />);
    const button = screen.getByTestId("language-nav");
    expect(button).toHaveAccessibleName("EN. Language: English");
    expect(button).toHaveAttribute("aria-haspopup", "menu");
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("menu")).toBeNull();

    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("menu", { name: "Language" })).toHaveAttribute("id", button.getAttribute("aria-controls"));
    expect(rows().map((row) => [row.lang, row.textContent, row.getAttribute("aria-checked")])).toEqual(
      SHOWN_LOCALES.map((tag) => [tag, LOCALES[tag].name, String(tag === "en")]),
    );
    fireEvent.click(button);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("R9598000 arrows, Home, End, Enter and Escape work the list, and focus returns to the button after a switch and after a failed one", async () => {
    const user = userEvent.setup();
    render(<LanguageButton placement="nav" />);
    const button = screen.getByTestId("language-nav");
    const last = SHOWN_LOCALES.length - 1;
    button.focus();
    await user.keyboard("{Enter}");
    expect(rows()[0]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(rows()[1]).toHaveFocus();
    await user.keyboard("{Home}{ArrowUp}");
    expect(rows()[last]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(rows()[0]).toHaveFocus();
    await user.keyboard("{End}");
    expect(rows()[last]).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(button).toHaveFocus();
    expect(getLocale()).toBe("en");

    // A browser takes the focus from a button that is disabled; jsdom does not, so the test does.
    const calls = stalledLoad();
    const pickByKeyboard = async (): Promise<void> => {
      await user.keyboard("{Enter}{Home}{ArrowDown}{Enter}");
      expect(button).toBeDisabled();
      button.blur();
      expect(document.body).toHaveFocus();
    };
    await pickByKeyboard();
    await act(async () => {
      calls[0]?.reject(new Error("offline"));
      await Promise.resolve();
    });
    await vi.waitFor(() => {
      expect(screen.getByTestId("language-switch-failed-nav")).toBeInTheDocument();
      expect(button).toHaveFocus();
    });
    expect(getLocale()).toBe("en");

    await pickByKeyboard();
    await act(async () => {
      calls[1]?.resolve({});
      await Promise.resolve();
    });
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
      expect(button).toHaveFocus();
    });
    await user.keyboard("{Enter}");
    expect(rows()[SHOWN_LOCALES.indexOf("zh-CN")], "the list opens on the language in force").toHaveFocus();
  });

  // Unspecified: R9598000 names what closes the list, and no switch from outside it.
  it("a switch from another tab takes the open list away while it loads and brings it back after", async () => {
    render(<LanguageButton placement="nav" />);
    fireEvent.click(screen.getByTestId("language-nav"));
    act(() => {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
      window.dispatchEvent(new StorageEvent("storage", { key: LOCALE_STORAGE_KEY }));
    });
    expect(screen.queryByRole("menu")).toBeNull();
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
    expect(await screen.findByRole("menu")).toBeInTheDocument();
  });

  it("R9598000 a press outside closes the list, and picking the language in force switches nothing", () => {
    const calls = stalledLoad();
    render(<LanguageButton placement="nav" />);
    fireEvent.click(screen.getByTestId("language-nav"));
    fireEvent.pointerDown(screen.getByRole("menu"));
    expect(screen.getByRole("menu")).toBeInTheDocument();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
    pick("en");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(screen.getByTestId("language-nav")).toBeEnabled();
    expect(calls).toHaveLength(0);
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
  });
});
