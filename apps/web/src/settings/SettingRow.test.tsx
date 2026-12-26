// R9368000: the settings menu shows each option's name and control alone; its explanation unfolds under the row
// when the name is pressed or the row is held. jsdom loads no stylesheet, so the sheet that folds it is read in.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { readAudioSettings, resetAudioSettingsForTests } from "../audio/settings.ts";
import { CLICK_SUPPRESS_MS, LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { resetFxSettingsForTests } from "../fx/settings.ts";
import { resetHapticsSettingsForTests } from "../haptics/settings.ts";
import { getLocale, resetLocaleForTests } from "../i18n/i18n.ts";
import type { PlayerSettingsAccountCopy } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { readSheet } from "../test/setup.ts";
import { __resetSettingsSyncForTests, useSettingsAccountSync, type SettingsAccountApi } from "./accountSync.ts";
import SettingsButton from "./SettingsButton.tsx";
import SettingsPanel from "./SettingsPanel.tsx";
import { __resetSettingsForTests, readSettings, writeSettings } from "./store.ts";

const GAMEPLAY = [
  "Drag to play",
  "Confirm end turn",
  "End turn automatically",
  "Hover previews",
  "Lethal hint",
  "Show attack outcomes",
  "Match me against player bots in unranked",
  "Vibration",
  "Language",
];
const VISUALS = [
  "Reduce motion",
  "Low graphics",
  "Effects speed",
  "Effects intensity",
  "Big moments",
  "Rarity foil",
  "Animated foil",
  "Full-art cards",
  "Set watermarks",
  "Show opponents' cosmetics",
  "Names on the board",
  "Default looks on the board",
  "Tilt with my phone",
];
const AUDIO = ["Mute opponent emotes", "Mute spectator emotes", "Keep playing music when this tab is in the background"];
const TABS = [
  { tab: "gameplay", names: GAMEPLAY },
  { tab: "visuals", names: VISUALS },
  { tab: "audio", names: AUDIO },
] as const;

const DRAG_HINT = "Drag a card onto the board, or a Unit onto an enemy. Off: tap to select, then choose.";
const HELD_HINT = "Off while Low graphics is on.";

const styles: HTMLStyleElement[] = [];

beforeAll(() => {
  const style = document.createElement("style");
  style.textContent = readSheet("src/settings/settings.css");
  document.head.append(style);
  styles.push(style);
});

function reset(): void {
  localStorage.clear();
  __resetSettingsForTests();
  __resetSettingsSyncForTests();
  resetAudioSettingsForTests();
  resetFxSettingsForTests();
  resetHapticsSettingsForTests();
  resetLocaleForTests();
}

beforeEach(() => {
  reset();
  Object.defineProperty(navigator, "vibrate", { configurable: true, value: vi.fn(() => true) });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, "vibrate");
  reset();
});

function panel(): ReactElement {
  return <SettingsPanel onClose={() => undefined} botApi initialTab="gameplay" />;
}

function openTab(tab: string): HTMLElement {
  fireEvent.click(screen.getByTestId(`settings-tab-${tab}`));
  return screen.getByTestId(`settings-section-${tab}`);
}

/** The name of an option: the button that opens its row. */
function nameOf(name: string): HTMLElement {
  return screen.getByRole("button", { name, hidden: true });
}

/** The explanation the name opens. */
function explanationOf(name: string): HTMLElement {
  const text = document.getElementById(nameOf(name).getAttribute("aria-controls") ?? "");
  if (text === null) throw new Error(`${name} controls nothing`);
  return text;
}

function openNames(): string[] {
  return [...document.querySelectorAll('.settings-name[aria-expanded="true"]')].map((button) => button.textContent);
}

/** A hold of LONG_PRESS_MS on `element`, lifted, with the click the lift sends. */
function hold(element: Element, pointerType: "touch" | "mouse"): void {
  vi.useFakeTimers();
  fireEvent.pointerDown(element, { pointerType, pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  act(() => {
    vi.advanceTimersByTime(LONG_PRESS_MS);
  });
  fireEvent.pointerUp(element, { pointerType, pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  fireEvent.click(element);
  act(() => {
    vi.runOnlyPendingTimers();
  });
  vi.useRealTimers();
}

/**
 * A hold on `element` whose lift is over `under`, another option: opening the held row moved the list. A touch
 * keeps its pointer on what it pressed and sends the mouse press and the click to what is under the finger now; a
 * mouse's release goes to what is under it, and its click to neither. `under` is clicked in both, the worst case.
 */
function holdOver(element: Element, under: Element, pointerType: "touch" | "mouse"): { pressTaken: boolean } {
  const at = { pointerType, pointerId: 1, button: 0, clientX: 10, clientY: 10 };
  vi.useFakeTimers();
  fireEvent.pointerDown(element, at);
  act(() => {
    vi.advanceTimersByTime(LONG_PRESS_MS);
  });
  fireEvent.pointerUp(pointerType === "touch" ? element : under, at);
  const pressTaken = !fireEvent.mouseDown(under);
  fireEvent.click(under);
  act(() => {
    vi.runOnlyPendingTimers();
  });
  vi.useRealTimers();
  return { pressTaken };
}

/** A press let go before it is a hold. */
function press(element: Element, pointerType: "touch" | "mouse"): void {
  fireEvent.pointerDown(element, { pointerType, pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  fireEvent.pointerUp(element, { pointerType, pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  fireEvent.click(element);
}

describe("R9368000 a settings option shows its explanation when asked", () => {
  it("R9368000 every option with an explanation starts folded on all three tabs, and the others have no disclosure", () => {
    render(panel());
    for (const { tab, names } of TABS) {
      const section = openTab(tab);
      const buttons = [...section.querySelectorAll(".settings-name")];
      expect(buttons.map((button) => button.textContent).sort(), tab).toEqual([...names].sort());
      for (const name of names) {
        expect(nameOf(name), name).toHaveAttribute("aria-expanded", "false");
        expect(explanationOf(name), name).not.toBeVisible();
      }
      // Nothing else under an option is on show.
      expect(section.querySelectorAll(".settings-hint")).toHaveLength(0);
    }
    for (const id of ["audio-master", "audio-sfx", "audio-crowd", "audio-voice", "audio-music", "audio-mute", "audio-station", "audio-dynamic-music", "audio-duck-music", "audio-voice-on"]) {
      const row = screen.getByTestId(id).closest(".audio-controls__row");
      expect(row, id).not.toBeNull();
      expect(row?.querySelector("button"), id).toBeNull();
      expect(screen.getByTestId(id), id).not.toHaveAttribute("aria-describedby");
    }
  });

  it("R9368000 pressing the name shows the explanation, pressing again hides it, and the setting keeps its value", async () => {
    const user = userEvent.setup();
    render(panel());
    const before = readSettings().dragToPlay;
    const name = nameOf("Drag to play");
    const ways: (() => Promise<void>)[] = [
      () => user.click(name),
      async () => {
        name.focus();
        await user.keyboard("{Enter}");
      },
      async () => {
        name.focus();
        await user.keyboard(" ");
      },
    ];
    for (const way of ways) {
      await way();
      expect(name).toHaveAttribute("aria-expanded", "true");
      expect(screen.getByText(DRAG_HINT)).toBeVisible();
      await way();
      expect(name).toHaveAttribute("aria-expanded", "false");
      expect(screen.getByText(DRAG_HINT)).not.toBeVisible();
    }
    expect(readSettings().dragToPlay).toBe(before);
    expect(screen.getByTestId<HTMLInputElement>("setting-dragToPlay").checked).toBe(before);
  });

  it.each(["touch", "mouse"] as const)(
    "R9368000 holding a switch's row for LONG_PRESS_MS opens it, by touch and by mouse, and the lift's click flips nothing (%s)",
    (pointerType) => {
      render(panel());
      const toggle = screen.getByTestId<HTMLInputElement>("setting-dragToPlay");
      const before = toggle.checked;
      hold(toggle, pointerType);
      expect(openNames()).toEqual(["Drag to play"]);
      expect(toggle.checked).toBe(before);
      expect(readSettings().dragToPlay).toBe(before);
      // Held again, on the name this time, it folds, and the name's own press does not open it back.
      hold(nameOf("Drag to play"), pointerType);
      expect(openNames()).toEqual([]);
      // The open text is part of the row too.
      hold(explanationOf("Drag to play"), pointerType);
      expect(openNames()).toEqual(["Drag to play"]);
      expect(readSettings().dragToPlay).toBe(before);
    },
  );

  it.each(["touch", "mouse"] as const)(
    "R9368000 the click that ends a hold is swallowed where the list has moved another option under it (%s)",
    (pointerType) => {
      render(panel());
      const before = readSettings();
      const third = screen.getByTestId<HTMLInputElement>("setting-autoEndTurn");
      for (const under of [third, nameOf("End turn automatically")]) {
        fireEvent.click(nameOf("Drag to play"));
        const { pressTaken } = holdOver(screen.getByTestId("setting-confirmEndTurn"), under, pointerType);
        expect(openNames()).toEqual(["Confirm end turn"]);
        expect(third.checked).toBe(before.autoEndTurn);
        expect(readSettings()).toEqual(before);
        expect(pressTaken).toBe(true);
        fireEvent.click(nameOf("Confirm end turn"));
      }
      // Only that click: the next press there is its own.
      holdOver(screen.getByTestId("setting-confirmEndTurn"), third, pointerType);
      press(third, pointerType);
      expect(readSettings().autoEndTurn).toBe(!before.autoEndTurn);
    },
  );

  it("R9368000 a hold whose lift sends no click swallows nothing after CLICK_SUPPRESS_MS, or after a key", () => {
    render(panel());
    const before = readSettings().dragToPlay;
    const toggle = screen.getByTestId<HTMLInputElement>("setting-dragToPlay");
    // A mouse let go over another option: no click follows, and the held row's press is over all the same.
    const elsewhere = nameOf("End turn automatically");
    const at = { pointerType: "mouse", pointerId: 1, button: 0, clientX: 10, clientY: 10 };
    const holdAndLift = (): void => {
      fireEvent.pointerDown(toggle, at);
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS);
      });
      fireEvent.pointerUp(elsewhere, at);
    };
    vi.useFakeTimers();
    holdAndLift();
    act(() => {
      vi.advanceTimersByTime(CLICK_SUPPRESS_MS);
    });
    expect(vi.getTimerCount()).toBe(0);
    fireEvent.click(toggle);
    expect(readSettings().dragToPlay).toBe(!before);

    holdAndLift();
    fireEvent.keyDown(toggle, { key: " " });
    fireEvent.click(toggle);
    expect(readSettings().dragToPlay).toBe(before);
  });

  it("R9368000 a quick press on the switch flips it and opens nothing", () => {
    render(panel());
    const before = readSettings().dragToPlay;
    press(screen.getByTestId("setting-dragToPlay"), "touch");
    expect(readSettings().dragToPlay).toBe(!before);
    press(screen.getByTestId("setting-dragToPlay"), "mouse");
    expect(readSettings().dragToPlay).toBe(before);
    expect(openNames()).toEqual([]);
  });

  it("R9368000 a press that leaves the row before it is a hold opens nothing", () => {
    render(panel());
    vi.useFakeTimers();
    const toggle = screen.getByTestId("setting-dragToPlay");
    const surface = toggle.closest(".settings-row__surface");
    if (surface === null) throw new Error("no surface");
    fireEvent.pointerDown(toggle, { pointerType: "mouse", pointerId: 1, button: 0 });
    fireEvent.pointerLeave(surface, { pointerType: "mouse", pointerId: 1 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
    });
    expect(openNames()).toEqual([]);
  });

  it("R9368000 a hold on an enabled picker or the slider opens nothing", () => {
    render(panel());
    openTab("visuals");
    hold(screen.getByTestId("setting-fxIntensity"), "touch");
    hold(screen.getByTestId("setting-boardNames"), "mouse");
    hold(screen.getByTestId("setting-fxSpeed"), "touch");
    hold(screen.getByTestId("setting-fxSpeed"), "mouse");
    expect(openNames()).toEqual([]);
    // The slider's row itself opens.
    hold(screen.getByTestId("setting-fxSpeed-value"), "touch");
    expect(openNames()).toEqual(["Effects speed"]);
  });

  it("R9368000 opening one closes the other, across the panel's own rows, the slots and the audio option", () => {
    render(panel());
    fireEvent.click(nameOf("Drag to play"));
    fireEvent.click(nameOf("Vibration"));
    expect(openNames()).toEqual(["Vibration"]);
    fireEvent.click(nameOf("Language"));
    expect(openNames()).toEqual(["Language"]);
    openTab("audio");
    fireEvent.click(nameOf("Mute opponent emotes"));
    fireEvent.click(nameOf("Keep playing music when this tab is in the background"));
    expect(openNames()).toEqual(["Keep playing music when this tab is in the background"]);
    expect(readAudioSettings().playMusicInBackground).toBe(false);
  });

  it("R9368000 changing tab, and closing and reopening, leave none open", () => {
    render(<SettingsButton placement="nav" tab="gameplay" />);
    fireEvent.click(screen.getByTestId("settings-open-nav"));
    fireEvent.click(nameOf("Drag to play"));
    openTab("visuals");
    expect(openNames()).toEqual([]);
    openTab("gameplay");
    expect(openNames()).toEqual([]);

    // An arrow key changes tab as a click does.
    fireEvent.click(nameOf("Drag to play"));
    fireEvent.keyDown(screen.getByTestId("settings-tab-gameplay"), { key: "ArrowRight" });
    expect(openNames()).toEqual([]);

    openTab("gameplay");
    fireEvent.click(nameOf("Drag to play"));
    fireEvent.click(screen.getByTestId("settings-close"));
    expect(screen.queryByTestId("settings-panel")).toBeNull();
    fireEvent.click(screen.getByTestId("settings-open-nav"));
    expect(openNames()).toEqual([]);
  });

  it("R9368000 a held or unsupported option opens and says why", () => {
    Reflect.deleteProperty(navigator, "vibrate");
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: undefined });
    writeSettings({ lowGraphics: true });
    render(panel());
    expect(screen.getByTestId("setting-vibration")).toBeDisabled();
    fireEvent.click(nameOf("Vibration"));
    expect(explanationOf("Vibration")).toBeVisible();
    expect(explanationOf("Vibration")).toHaveTextContent("This device can't vibrate");

    openTab("visuals");
    for (const name of ["Effects intensity", "Big moments"]) {
      expect(explanationOf(name), name).not.toBeVisible();
      fireEvent.click(nameOf(name));
      expect(explanationOf(name), name).toBeVisible();
      expect(explanationOf(name), name).toHaveTextContent(HELD_HINT);
    }
    // A held control has no press of its own, so a hold where it sits is the row's.
    hold(screen.getByTestId("setting-fxIntensity"), "touch");
    expect(openNames()).toEqual(["Effects intensity"]);
  });

  it("R9368000 each control keeps its name, and its explanation as its description while folded", () => {
    render(panel());
    for (const { tab, names } of TABS) {
      const section = openTab(tab);
      for (const name of names) {
        const control = within(section).getByLabelText(name);
        expect(control.matches("input, select"), name).toBe(true);
        expect(control, name).toHaveAccessibleName(name);
        expect(control.getAttribute("aria-describedby"), name).toBe(explanationOf(name).id);
        expect(control, name).toHaveAccessibleDescription(explanationOf(name).textContent);
        expect(explanationOf(name), name).not.toBeVisible();
      }
    }
    openTab("gameplay");
    expect(screen.getByRole("switch", { name: "Drag to play" })).toHaveAccessibleDescription(DRAG_HINT);
  });

  it("R9368000 a storage notice, the account-save error and the language status show with every row folded", async () => {
    const api: SettingsAccountApi = {
      load: () => Promise.reject(new Error("offline")),
      save: () => Promise.resolve({ groups: {} } satisfies PlayerSettingsAccountCopy),
    };
    const account = { kind: "ready", token: "tok", me: { profile: { id: "p1", status: "active" } } } as unknown as Account;
    function Screen(): ReactElement {
      useSettingsAccountSync(account, api);
      return panel();
    }
    render(<Screen />);

    expect(await screen.findByTestId("settings-sync-error")).toBeVisible();

    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    fireEvent.click(screen.getByTestId("setting-dragToPlay"));
    const notice = screen.getByTestId("storage-notice-dragToPlay");
    expect(notice).toBeVisible();
    expect(openNames()).toEqual([]);
    // Holding Try again is the button's own, not the row's.
    vi.useFakeTimers();
    fireEvent.pointerDown(screen.getByTestId("storage-retry-dragToPlay"), { pointerType: "touch", pointerId: 1, button: 0 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(openNames()).toEqual([]);
    vi.useRealTimers();
    setItem.mockRestore();

    fireEvent.change(screen.getByTestId("setting-language"), { target: { value: "zh-CN" } });
    expect(screen.getByTestId("language-switching-settings")).toBeVisible();
    expect(document.querySelectorAll('.settings-name[aria-expanded="true"]')).toHaveLength(0);
    await vi.waitFor(() => {
      expect(getLocale()).toBe("zh-CN");
    });
  });
});
