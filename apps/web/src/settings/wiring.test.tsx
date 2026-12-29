// The settings panel as the integration branch wires it (https://github.com/Jlore-Studios/JackiOh/blob/2c11d3a71f9472aadf1f5d75be0ef3a601e8dc3b/docs/polish/reference.md, "Who owns what"): every
// control writes its owner's store and the surface reading it changes at once, on a board behind the
// panel. "Hover previews" also gates task 6's enlarged preview, "Reduce motion" task 1's effects layer.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { PlayerView } from "@jackioh/shared";

import { AUDIO_SETTINGS_KEY } from "../audio/constants.ts";
import { DEFAULT_AUDIO_SETTINGS, readAudioSettings, resetAudioSettingsForTests } from "../audio/settings.ts";
import { readCardPicks, resetCosmeticsForTests, writeCardFullArt, writeCardPick } from "../cards/cosmetics.ts";
import { CardFace, faceModel, INSPECT_HOVER, closeInspect } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { CARD_SETTINGS_DEFAULTS, CARD_SETTINGS_KEY, readCardSettings, writeCardSettings } from "../cards/settings.ts";
import { FX_SETTINGS_KEY, FX_SPEED_MAX, FX_SPEED_MIN, FX_SPEED_STEP } from "../fx/constants.ts";
import { DEFAULT_FX_SETTINGS, getFxSettings, resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { reducedMotionNow } from "../game/animations.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import Game from "../game/Game.tsx";
import Prompt from "../game/Prompt.tsx";
import { baseView, card, emptySide, pendingFor } from "../test/fixtures.ts";
import {
  DEFAULT_SETTINGS,
  SETTINGS_SLOTS,
  SettingsPanel,
  __resetSettingsForTests,
  readSettings,
  writeSettings,
} from "./index.ts";

const noop = (): void => undefined;

beforeEach(() => {
  localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetAudioSettingsForTests();
  resetCosmeticsForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  localStorage.clear();
});

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
  localStorage.clear();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetAudioSettingsForTests();
  resetCosmeticsForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  localStorage.clear();
});

function stored(key: string): unknown {
  const raw = localStorage.getItem(key);
  return raw === null ? null : JSON.parse(raw);
}

function renderGame(view: PlayerView = baseView()): void {
  render(
    <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
      <Game view={view} legal={[{ type: "endTurn" }]} onAction={noop} />
    </CatalogContext.Provider>,
  );
}

function openFromBoard(): HTMLElement {
  fireEvent.click(screen.getByTestId("settings-open-game"));
  return screen.getByTestId("settings-panel");
}

function select(testId: string): HTMLSelectElement {
  return screen.getByTestId(testId) as HTMLSelectElement;
}

function slider(testId: string): HTMLInputElement {
  return screen.getByTestId(testId) as HTMLInputElement;
}

function toggle(testId: string): HTMLInputElement {
  return screen.getByTestId(testId) as HTMLInputElement;
}

const MYTHIC = Object.values(CATALOG).find((def) => def.rarity === "Mythic");

describe("SETTINGS_SLOTS mounts every task's controls in its own section", () => {
  it("lists the vibration under gameplay (R669), task 1's effects, the Rarity foil switch (R2721000), task 6's foil, the full-art switch (R1017001), the set-watermarks switch (R2718000), Show opponents' cosmetics and Tilt with my phone (R3344001) under visuals, and task 2's audio under audio, each with a reset", () => {
    expect(SETTINGS_SLOTS.map((slot) => [slot.section, slot.id])).toEqual([
      ["gameplay", "haptics"],
      ["visuals", "fx"],
      ["visuals", "card-rarity-foil"],
      ["visuals", "card-foil"],
      ["visuals", "card-full-art"],
      ["visuals", "card-set-watermarks"],
      ["visuals", "card-opponent-cosmetics"],
      ["visuals", "card-board-names"],
      ["visuals", "card-board-default-looks"],
      ["visuals", "card-device-tilt"],
      ["audio", "audio"],
      ["gameplay", "language"],
      ["emotes", "emotes"],
    ]);
    for (const slot of SETTINGS_SLOTS) {
      expect(typeof slot.reset, slot.id).toBe("function");
    }
  });

  it("R3339000 BoardNamesSelect changes boardNames and resets with slot reset", () => {
    render(<SettingsPanel onClose={noop} />);
    const selectEl = select("setting-boardNames");
    expect(selectEl.value).toBe("artFirst");
    fireEvent.change(selectEl, { target: { value: "always" } });
    expect(readCardSettings().boardNames).toBe("always");

    const slot = SETTINGS_SLOTS.find((s) => s.id === "card-board-names");
    slot?.reset?.();
    expect(readCardSettings().boardNames).toBe("artFirst");
  });

  it("R9235000 Default looks on the board is a switch under Visuals, off by default, and resets off", () => {
    render(<SettingsPanel onClose={noop} />);
    const control = toggle("setting-boardDefaultLooks");
    expect(control.checked).toBe(false);
    expect(screen.getByLabelText("Default looks on the board")).toBe(control);
    fireEvent.click(control);
    expect(readCardSettings().boardDefaultLooks).toBe(true);
    expect(control.checked).toBe(true);

    const slot = SETTINGS_SLOTS.find((s) => s.id === "card-board-default-looks");
    expect(slot?.section).toBe("visuals");
    act(() => {
      slot?.reset?.();
    });
    expect(readCardSettings().boardDefaultLooks).toBe(false);
    expect(control.checked).toBe(false);
  });

  it("R1579000 the settings offer no cosmetic selection on any tab", () => {
    const { container } = render(<SettingsPanel onClose={noop} />);
    // A hidden tab stays in the DOM, so this covers every tab.
    expect(container.querySelector('[data-testid^="setting-cosmetic-"]')).toBeNull();
    expect(container.querySelector('[data-testid^="collection-equip-"]')).toBeNull();
    for (const label of ["Foil", "Finish", "Border", "Playmat", "Backdrop", "Card back"]) {
      expect(screen.queryByLabelText(label), label).toBeNull();
    }
    // Full-art cards stays a setting, the default of a card with no pick of its own (R1655000).
    expect(screen.getByTestId("setting-fullArt")).toBeInTheDocument();
  });

  it("R1655000 the Full-art cards setting is the default of a card with no pick, and no settings reset touches a card's picks", () => {
    writeCardFullArt("core-008", false);
    writeCardPick("core-004", "border", "border-bone");
    writeCardSettings({ fullArt: false });
    for (const slot of SETTINGS_SLOTS) slot.reset?.();
    // The setting is back at its default; each card keeps the picks of its own.
    expect(readCardSettings().fullArt).toBe(CARD_SETTINGS_DEFAULTS.fullArt);
    expect(readCardPicks("core-008")).toEqual({ fullArt: false });
    expect(readCardPicks("core-004")).toEqual({ border: "border-bone" });
  });

  it("the panel shows effects speed, intensity and foil after Reduce motion, and the audio controls in their section", () => {
    render(<SettingsPanel onClose={noop} />);
    const visuals = screen.getByTestId("settings-section-visuals");
    const audio = screen.getByTestId("settings-section-audio");
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));

    for (const id of ["setting-fxSpeed", "setting-fxIntensity", "setting-animatedFoil"]) {
      const control = screen.getByTestId(id);
      expect(visuals.contains(control), id).toBe(true);
      expect(
        screen.getByTestId("setting-reduceMotion").compareDocumentPosition(control) & Node.DOCUMENT_POSITION_FOLLOWING,
        `${id} follows the built-in switch`,
      ).toBeTruthy();
    }
    expect(screen.getByRole("slider", { name: "Effects speed" })).toBe(slider("setting-fxSpeed"));
    expect(screen.getByRole("combobox", { name: "Effects intensity" })).toBe(select("setting-fxIntensity"));
    expect(screen.getByRole("switch", { name: "Animated foil" })).toBe(toggle("setting-animatedFoil"));

    fireEvent.click(screen.getByTestId("settings-tab-audio"));
    const controls = within(audio).getByTestId("audio-controls");
    for (const id of ["audio-master", "audio-sfx", "audio-voice", "audio-mute", "audio-voice-on"]) {
      expect(controls.contains(screen.getByTestId(id)), id).toBe(true);
    }
    expect(screen.getByRole("slider", { name: "Master volume" })).toBe(screen.getByTestId("audio-master"));
  });

  it("R435 the speed slider runs from 0.25x to 3x by its step, and shows the stored speed and its readout", () => {
    render(<SettingsPanel onClose={noop} />);
    const range = slider("setting-fxSpeed");
    expect(range.type).toBe("range");
    expect(Number(range.min)).toBe(FX_SPEED_MIN);
    expect(Number(range.max)).toBe(FX_SPEED_MAX);
    expect(Number(range.step)).toBe(FX_SPEED_STEP);
    expect(range.value).toBe(String(DEFAULT_FX_SETTINGS.speed));
    expect(range).toHaveAttribute("aria-valuetext", "1×");
    expect(screen.getByTestId("setting-fxSpeed-value")).toHaveTextContent("1×");
    cleanup();

    act(() => {
      setFxSettings({ speed: 1.25 });
    });
    render(<SettingsPanel onClose={noop} />);
    expect(slider("setting-fxSpeed").value).toBe("1.25");
    expect(screen.getByTestId("setting-fxSpeed-value")).toHaveTextContent("1.25×");
  });

  it("R435 the slider's ends are a quarter speed and three times the speed, and it writes the store as it moves", () => {
    render(<SettingsPanel onClose={noop} />);
    fireEvent.change(slider("setting-fxSpeed"), { target: { value: "0.25" } });
    expect(getFxSettings().speed).toBe(0.25);
    expect(screen.getByTestId("setting-fxSpeed-value")).toHaveTextContent("0.25×");
    fireEvent.change(slider("setting-fxSpeed"), { target: { value: "3" } });
    expect(getFxSettings().speed).toBe(3);
    expect(slider("setting-fxSpeed")).toHaveAttribute("aria-valuetext", "3×");
    expect(stored(FX_SETTINGS_KEY)).toMatchObject({ speed: 3 });
  });
});

describe("every setting persists and applies live, on a board already on screen", () => {
  it("effects speed: the store the runner reads at every enqueue (R201), persisted", () => {
    renderGame();
    openFromBoard();
    fireEvent.change(slider("setting-fxSpeed"), { target: { value: "2.5" } });

    expect(getFxSettings().speed).toBe(2.5);
    expect(stored(FX_SETTINGS_KEY)).toMatchObject({ speed: 2.5 });
    expect(slider("setting-fxSpeed").value).toBe("2.5");
  });

  it("effects intensity Off turns the effects layer off at once, and Normal back on", () => {
    renderGame();
    const layer = screen.getByTestId("fx-layer");
    expect(layer).toHaveAttribute("data-fx", "on");
    openFromBoard();

    fireEvent.change(select("setting-fxIntensity"), { target: { value: "off" } });
    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-fx", "off");
    expect(stored(FX_SETTINGS_KEY)).toMatchObject({ intensity: "off" });

    fireEvent.change(select("setting-fxIntensity"), { target: { value: "normal" } });
    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-fx", "on");
  });

  it("R2785000 Big moments offers full, short and off in Visuals, and each choice is stored in jackioh.fx.v1", () => {
    renderGame();
    openFromBoard();
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));
    const control = select("setting-fxBigMoments");
    expect(screen.getByTestId("settings-section-visuals").contains(control)).toBe(true);
    expect(screen.getByRole("combobox", { name: "Big moments" })).toBe(control);
    expect([...control.options].map((option) => [option.value, option.text])).toEqual([
      ["full", "Full"],
      ["short", "Short"],
      ["off", "Off"],
    ]);
    expect(control.value).toBe(DEFAULT_FX_SETTINGS.bigMoments);
    expect(control.value).toBe("full");

    for (const value of ["short", "off", "full"] as const) {
      fireEvent.change(select("setting-fxBigMoments"), { target: { value } });
      expect(getFxSettings().bigMoments).toBe(value);
      expect(stored(FX_SETTINGS_KEY)).toMatchObject({ bigMoments: value });
      expect(select("setting-fxBigMoments").value).toBe(value);
    }
    // Stored with the other effects settings: the speed and intensity beside it are kept.
    expect(stored(FX_SETTINGS_KEY)).toMatchObject({ speed: DEFAULT_FX_SETTINGS.speed, intensity: DEFAULT_FX_SETTINGS.intensity });
  });

  it("animated foil: a Mythic face on screen stops shimmering and starts again", () => {
    if (MYTHIC === undefined) throw new Error("the catalog has no Mythic card");
    writeCardSettings({ rarityFoil: true });
    render(
      <>
        <CardFace face={faceModel({ defId: MYTHIC.id, def: MYTHIC, radiant: false })} layout="full" />
        <SettingsPanel onClose={noop} />
      </>,
    );
    const face = (): Element | null => document.querySelector(".cf[data-foil]");
    expect(face()).toHaveAttribute("data-foil", "animated");

    fireEvent.click(toggle("setting-animatedFoil"));
    expect(face()).toHaveAttribute("data-foil", "static");
    expect(readCardSettings().animatedFoil).toBe(false);
    expect(stored(CARD_SETTINGS_KEY)).toMatchObject({ animatedFoil: false });

    fireEvent.click(toggle("setting-animatedFoil"));
    expect(face()).toHaveAttribute("data-foil", "animated");
  });

  it("R1017001 the Full-art cards switch writes task 6's store, and a hero's card shows its text or its art at once", () => {
    const hero = Object.values(CATALOG).find((def) => def.name === "Gary the Gambler");
    if (hero === undefined) throw new Error("the catalog has no Gary the Gambler");
    render(
      <>
        <CardFace face={faceModel({ defId: hero.id, def: hero, radiant: false })} layout="full" />
        <SettingsPanel onClose={noop} />
      </>,
    );
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));
    expect(screen.getByRole("switch", { name: "Full-art cards" })).toBe(toggle("setting-fullArt"));
    const face = (): Element | null => document.querySelector(".cf");
    expect(face()).toHaveAttribute("data-full-art", "true");
    expect(document.querySelector(".cf .card-text")).toBeNull();

    fireEvent.click(toggle("setting-fullArt"));
    expect(face()).not.toHaveAttribute("data-full-art");
    expect(document.querySelector(".cf .card-text")).not.toBeNull();
    expect(readCardSettings().fullArt).toBe(false);
    expect(stored(CARD_SETTINGS_KEY)).toMatchObject({ fullArt: false });

    fireEvent.click(toggle("setting-fullArt"));
    expect(face()).toHaveAttribute("data-full-art", "true");
  });

  it("R1834004 Show opponents' cosmetics is a switch on the visuals tab, on by default, that writes task 6's store; its reset turns it back on", () => {
    render(<SettingsPanel onClose={noop} />);
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));
    const toggled = toggle("setting-opponentCosmetics");
    expect(screen.getByRole("switch", { name: "Show opponents' cosmetics" })).toBe(toggled);
    expect(toggled.checked).toBe(true);

    fireEvent.click(toggled);
    expect(readCardSettings().opponentCosmetics).toBe(false);
    expect(stored(CARD_SETTINGS_KEY)).toMatchObject({ opponentCosmetics: false });

    act(() => {
      SETTINGS_SLOTS.find((slot) => slot.id === "card-opponent-cosmetics")?.reset?.();
    });
    expect(readCardSettings().opponentCosmetics).toBe(true);
    expect(toggle("setting-opponentCosmetics").checked).toBe(true);
  });

  it("R2721000 Rarity foil is a switch on the visuals tab, off by default, that gives a Mythic face on screen its foil; its reset turns it off", () => {
    if (MYTHIC === undefined) throw new Error("the catalog has no Mythic card");
    render(
      <>
        <CardFace face={faceModel({ defId: MYTHIC.id, def: MYTHIC, radiant: false })} layout="full" />
        <SettingsPanel onClose={noop} />
      </>,
    );
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));
    const face = (): Element | null => document.querySelector(".cf[data-foil]");
    const toggled = toggle("setting-rarityFoil");
    expect(screen.getByRole("switch", { name: "Rarity foil" })).toBe(toggled);
    expect(toggled.checked).toBe(false);
    expect(face()).toHaveAttribute("data-foil", "none");

    fireEvent.click(toggled);
    expect(face()).toHaveAttribute("data-foil", "animated");
    expect(readCardSettings()).toMatchObject({ rarityFoil: true });
    expect(stored(CARD_SETTINGS_KEY)).toMatchObject({ rarityFoil: true });

    act(() => {
      SETTINGS_SLOTS.find((slot) => slot.id === "card-rarity-foil")?.reset?.();
    });
    expect(readCardSettings().rarityFoil).toBe(false);
    expect(toggle("setting-rarityFoil").checked).toBe(false);
    expect(face()).toHaveAttribute("data-foil", "none");
  });

  it("R2718000 Set watermarks is a visuals switch, on by default, that takes every watermark off at once; its reset turns it back on", () => {
    const core = CATALOG["core-002"];
    if (core === undefined) throw new Error("the catalog has no core-002");
    render(
      <>
        <CardFace face={faceModel({ defId: core.id, def: core, radiant: false })} layout="full" />
        <SettingsPanel onClose={noop} />
      </>,
    );
    fireEvent.click(screen.getByTestId("settings-tab-visuals"));
    const toggled = toggle("setting-setWatermarks");
    expect(screen.getByRole("switch", { name: "Set watermarks" })).toBe(toggled);
    expect(toggled.checked).toBe(true);
    expect(document.querySelector(".cf .card-text > .cf-watermark")).not.toBeNull();

    fireEvent.click(toggled);
    expect(readCardSettings().setWatermarks).toBe(false);
    expect(stored(CARD_SETTINGS_KEY)).toMatchObject({ setWatermarks: false });
    expect(document.querySelector(".cf-watermark")).toBeNull();
    expect(document.querySelector(".cf .card-text")).not.toBeNull();

    act(() => {
      SETTINGS_SLOTS.find((slot) => slot.id === "card-set-watermarks")?.reset?.();
    });
    expect(readCardSettings().setWatermarks).toBe(true);
    expect(toggle("setting-setWatermarks").checked).toBe(true);
    expect(document.querySelector(".cf .card-text > .cf-watermark")).not.toBeNull();
  });

  it("audio: a volume, mute and voice lines write task 2's store, which the engine hears", () => {
    renderGame();
    openFromBoard();
    fireEvent.change(screen.getByTestId("audio-master"), { target: { value: "35" } });
    fireEvent.click(screen.getByTestId("audio-voice-on"));

    expect(readAudioSettings()).toMatchObject({ master: 0.35, voiceOn: false });
    expect(stored(AUDIO_SETTINGS_KEY)).toMatchObject({ master: 0.35, voiceOn: false });

    fireEvent.click(screen.getByTestId("audio-mute"));
    expect(screen.getByTestId("audio-toggle")).toHaveAttribute("aria-pressed", "true");
  });

  it("drag to play: the board behind the panel switches to tap-to-select at once", () => {
    renderGame();
    expect(screen.getByTestId("board")).toHaveAttribute("data-drag", "on");
    openFromBoard();
    fireEvent.click(toggle("setting-dragToPlay"));
    expect(screen.getByTestId("board")).toHaveAttribute("data-drag", "off");
    expect(readSettings().dragToPlay).toBe(false);
  });

  it("Reset to defaults resets every store the panel shows, not only task 7's", () => {
    render(<SettingsPanel onClose={noop} />);
    act(() => {
      writeSettings({ dragToPlay: false, reduceMotion: true });
    });
    fireEvent.change(slider("setting-fxSpeed"), { target: { value: "0.5" } });
    fireEvent.change(select("setting-fxIntensity"), { target: { value: "high" } });
    fireEvent.click(toggle("setting-animatedFoil"));
    fireEvent.change(screen.getByTestId("audio-sfx"), { target: { value: "10" } });
    fireEvent.click(screen.getByTestId("audio-mute"));

    fireEvent.click(screen.getByTestId("settings-reset"));

    expect(readSettings()).toEqual(DEFAULT_SETTINGS);
    expect(getFxSettings()).toEqual(DEFAULT_FX_SETTINGS);
    expect(readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
    expect(readAudioSettings()).toEqual(DEFAULT_AUDIO_SETTINGS);
    expect(slider("setting-fxSpeed").value).toBe(String(DEFAULT_FX_SETTINGS.speed));
    expect(toggle("setting-animatedFoil").checked).toBe(true);
  });
});

describe("one switch across two stores", () => {
  const DISCOVER = ["core-043", "core-055"] as const;

  function discover(): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "discover",
        DISCOVER.map((defId) => ({ key: `mode:${defId}`, label: defId, defId })),
      ),
    });
  }

  function restOn(testId: string): void {
    fireEvent.pointerEnter(screen.getByTestId(testId), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
  }

  it("Hover previews off in the panel keeps task 6's enlarged preview shut, and on lets it open again", () => {
    vi.useFakeTimers();
    render(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Prompt view={discover()} onAction={noop} />
      </CatalogContext.Provider>,
    );

    act(() => {
      writeSettings({ hoverPreviews: false });
    });
    restOn("prompt-option-mode:core-043");
    expect(screen.queryByTestId(INSPECT_HOVER), "the panel's switch is off").toBeNull();
    // Task 6's own store still says yes: the panel's switch alone kept it shut.
    expect(readCardSettings().hoverPreviews).toBe(true);
    fireEvent.pointerLeave(screen.getByTestId("prompt-option-mode:core-043"), { pointerType: "mouse" });

    act(() => {
      writeSettings({ hoverPreviews: true });
    });
    restOn("prompt-option-mode:core-055");
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
  });

  it("Hover previews off also brings back a card's native tooltip, which the preview replaces", () => {
    renderGame(
      baseView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      }),
    );
    const handCard = (): HTMLElement => screen.getByTestId("hand-card-h1");
    expect(handCard()).not.toHaveAttribute("title");
    act(() => {
      writeSettings({ hoverPreviews: false });
    });
    expect(handCard()).toHaveAttribute("title", CATALOG["core-002"]?.name ?? "");
    expect(screen.getByTestId("hand-you")).toHaveAttribute("data-hover-preview", "off");
  });

  it("Reduce motion in the panel turns task 1's effects layer off live, as the media query does", () => {
    renderGame();
    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-fx", "on");
    expect(reducedMotionNow()).toBe(false);

    openFromBoard();
    fireEvent.click(toggle("setting-reduceMotion"));

    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-fx", "off");
    expect(reducedMotionNow(), "every motion check outside React reads the switch too").toBe(true);
    expect(document.documentElement).toHaveAttribute("data-reduce-motion", "true");

    fireEvent.click(toggle("setting-reduceMotion"));
    expect(screen.getByTestId("fx-layer")).toHaveAttribute("data-fx", "on");
    expect(reducedMotionNow()).toBe(false);
  });

  it("Reduce motion stops CSS motion on every screen: index.css keys animations.css's reduced block on the attribute", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const css = readFileSync(join(here, "../index.css"), "utf8").replace(/\s+/g, " ");
    expect(css).toContain(':root[data-reduce-motion="true"] { --anim-scale: 0; }');
    const block = /:root\[data-reduce-motion="true"\] \*, :root\[data-reduce-motion="true"\] \*::before, :root\[data-reduce-motion="true"\] \*::after \{([^}]*)\}/.exec(css);
    expect(block, "the attribute's own copy of the reduced-motion block").not.toBeNull();
    for (const decl of ["animation-duration: 0s !important", "animation-iteration-count: 1 !important", "transition-duration: 0s !important"]) {
      expect(block?.[1], decl).toContain(decl);
    }
  });
});
