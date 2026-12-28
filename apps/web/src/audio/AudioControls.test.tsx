// The audio panel (SPEC §10.11 "Settings"; R631; docs/polish/2-sound.md, B30, B54) at the edges ui.test.tsx
// and music-ui.test.tsx leave open.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import AudioControls from "./AudioControls.tsx";
import { AUDIO_SETTINGS_KEY } from "./constants.ts";
import { createAudioEngine, setAudioEngineForTests } from "./engine.ts";
import { isAudioSettingsUnsaved, readAudioSettings, resetAudioSettingsForTests, subscribeAudioSettings, writeAudioSettings } from "./settings.ts";
import { fakeAudioEngine, fakeContextFactory } from "./test/fakeAudio.ts";
import type { AudioSettings } from "./types.ts";

type ControlsModule = typeof import("./AudioControls.tsx");

/** R631: what the background switch says it does. */
const BACKGROUND_HINT =
  "Off: the music fades out when you switch to another tab or window, and back in when you return. Sound effects and voices stay quiet either way, except your own turn, prompt and mulligan countdown beats.";

/** The text of the element `el` names as its description, or null with none. */
function description(el: HTMLElement): string | null {
  const id = el.getAttribute("aria-describedby");
  return id === null ? null : (document.getElementById(id)?.textContent ?? null);
}

beforeEach(() => {
  localStorage.clear();
  resetAudioSettingsForTests();
  setAudioEngineForTests(null);
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  resetAudioSettingsForTests();
  localStorage.clear();
});

describe("B30 the audio panel's frame", () => {
  it("B30 is audio-controls alone with no className or an empty one, and audio-controls and the className with one", () => {
    const panel = (): HTMLElement => screen.getByTestId("audio-controls");
    const { rerender } = render(<AudioControls />);
    expect(panel().getAttribute("class")).toBe("audio-controls");
    rerender(<AudioControls className="" />);
    expect(panel().getAttribute("class")).toBe("audio-controls");
    rerender(<AudioControls className="settings-audio" />);
    expect(panel().getAttribute("class")).toBe("audio-controls settings-audio");
  });

  it("B30 R631 titles its groups Volume, Music and Voice, each holding its own controls", () => {
    render(<AudioControls />);
    const groups: Record<string, readonly string[]> = {
      Volume: ["audio-master", "audio-sfx", "audio-crowd", "audio-voice", "audio-music", "audio-mute"],
      Music: ["audio-station", "audio-dynamic-music", "audio-duck-music", "audio-music-background"],
      Voice: ["audio-voice-on"],
    };
    for (const [title, ids] of Object.entries(groups)) {
      const group = screen.getByRole("group", { name: title });
      for (const id of ids) expect(group, `${title} holds ${id}`).toContainElement(screen.getByTestId(id));
    }
  });

  it("B30 names the mute and voice-line switches by their labels", () => {
    render(<AudioControls />);
    expect(screen.getByLabelText("Mute all sound")).toBe(screen.getByTestId("audio-mute"));
    expect(screen.getByLabelText("Voice lines")).toBe(screen.getByTestId("audio-voice-on"));
  });

  it("R631 the background switch, and no other, is described by its hint", () => {
    const { container } = render(<AudioControls />);
    expect(description(screen.getByTestId("audio-music-background"))).toBe(BACKGROUND_HINT);
    // R9368000: its explanation is the one that folds under its row.
    expect(container.querySelectorAll(".settings-explanation")).toHaveLength(1);
    for (const id of ["audio-dynamic-music", "audio-duck-music"]) expect(screen.getByTestId(id).hasAttribute("aria-describedby"), id).toBe(false);
  });
});

describe("B54 which controls answer with a sound", () => {
  it("B54 the music slider plays no tick as it moves (the music is its own preview), and only the voice slider answers a release", () => {
    const engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.change(screen.getByTestId("audio-music"), { target: { value: "25" } });
    expect(engine.playSfx).not.toHaveBeenCalled();

    for (const id of ["audio-master", "audio-sfx", "audio-crowd", "audio-music"]) {
      fireEvent.pointerUp(screen.getByTestId(id));
      fireEvent.keyUp(screen.getByTestId(id), { key: "ArrowRight" });
    }
    expect(engine.playSfx).not.toHaveBeenCalled();
    expect(engine.playVoice).not.toHaveBeenCalled();
  });

  it("B54 unchecking Mute all sound plays one uiClick, after the store says unmuted", () => {
    writeAudioSettings({ muted: true });
    const engine = fakeAudioEngine();
    // The real engine refuses every sound while the store says muted, so a click before the write is silent.
    const mutedAtPlay: boolean[] = [];
    engine.playSfx.mockImplementation(() => {
      mutedAtPlay.push(readAudioSettings().muted);
      return true;
    });
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.click(screen.getByTestId("audio-mute"));
    expect(mutedAtPlay).toEqual([false]);
    expect(engine.playSfx).toHaveBeenCalledExactlyOnceWith("uiClick");
  });

  it("B54 checking Mute all sound plays nothing", () => {
    const engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.click(screen.getByTestId("audio-mute"));
    expect(readAudioSettings().muted).toBe(true);
    expect(engine.playSfx).not.toHaveBeenCalled();
    expect(engine.playVoice).not.toHaveBeenCalled();
  });

  it("B54 the voice-lines switch and the station picker play no click", () => {
    const engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.click(screen.getByTestId("audio-voice-on"));
    fireEvent.change(screen.getByTestId("audio-station"), { target: { value: "lofi" } });
    expect(readAudioSettings()).toMatchObject({ voiceOn: false, station: "lofi" });
    expect(engine.playSfx).not.toHaveBeenCalled();
  });
});

describe("B54 the crowd slider's answer", () => {
  it("B54 the crowd slider answers with a murmur on the crowd bus, not the effects click", async () => {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create });
    engine.unlock();
    const playSfx = vi.spyOn(engine, "playSfx");
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.change(screen.getByTestId("audio-crowd"), { target: { value: "25" } });
    expect(playSfx).not.toHaveBeenCalled();
    // The tick loads crowd.ts lazily (#4428), so the murmur lands after the import resolves.
    await waitFor(() => {
      expect(factory.last().nodes.filter((node) => node.kind === "bufferSource")).toHaveLength(1);
    });
    engine.dispose();
  });

  it("B54 the master and sound effects sliders still click", () => {
    const engine = fakeAudioEngine();
    setAudioEngineForTests(engine);
    render(<AudioControls />);

    fireEvent.change(screen.getByTestId("audio-master"), { target: { value: "25" } });
    expect(engine.playSfx).toHaveBeenCalledTimes(1);
    fireEvent.change(screen.getByTestId("audio-sfx"), { target: { value: "25" } });
    expect(engine.playSfx).toHaveBeenCalledTimes(2);
    expect(engine.playSfx).toHaveBeenLastCalledWith("uiClick");
  });
});

describe("volume sliders announce percentages and follow mute", () => {
  const SLIDERS = ["audio-master", "audio-sfx", "audio-crowd", "audio-voice", "audio-music"] as const;

  it("announces each volume slider as a percentage", () => {
    render(<AudioControls />);
    for (const id of SLIDERS) {
      const slider = screen.getByTestId<HTMLInputElement>(id);
      expect(slider.getAttribute("aria-valuetext"), id).toBe(`${slider.value}%`);
    }
    expect(screen.getByTestId("audio-master").getAttribute("aria-valuetext")).toBe("80%");

    fireEvent.change(screen.getByTestId("audio-master"), { target: { value: "25" } });
    expect(screen.getByTestId("audio-master").getAttribute("aria-valuetext")).toBe("25%");
  });

  it("disables all five volume sliders while muted, and re-enables on unmute", () => {
    render(<AudioControls />);
    for (const id of SLIDERS) expect(screen.getByTestId<HTMLInputElement>(id).disabled, id).toBe(false);

    fireEvent.click(screen.getByTestId("audio-mute"));
    for (const id of SLIDERS) expect(screen.getByTestId<HTMLInputElement>(id).disabled, id).toBe(true);

    fireEvent.click(screen.getByTestId("audio-mute"));
    for (const id of SLIDERS) expect(screen.getByTestId<HTMLInputElement>(id).disabled, id).toBe(false);
  });
});

describe("R631 the station picker", () => {
  it("R631 a value the picker does not offer writes nothing and tells no one", () => {
    render(<AudioControls />);
    const picker = screen.getByTestId<HTMLSelectElement>("audio-station");
    // An option the panel never wrote (stale markup, an extension's), picked.
    picker.append(new Option("Polka", "polka"));
    const heard: AudioSettings[] = [];
    const unsubscribe = subscribeAudioSettings((settings) => heard.push(settings));

    fireEvent.change(picker, { target: { value: "polka" } });
    unsubscribe();

    expect(heard).toEqual([]);
    expect(localStorage.getItem(AUDIO_SETTINGS_KEY)).toBeNull();
  });
});

describe("B30 R631 the panel's controls as a page load builds them", () => {
  /** Load-time tables built inside the test (`vi.resetModules()`): Stryker runs such mutants only there (#3518). */
  async function freshControls(): Promise<ControlsModule> {
    vi.resetModules();
    return import("./AudioControls.tsx");
  }

  it("B30 R631 each slider, station and switch shows its own label, test id and stored setting", async () => {
    // A level of its own for each slider and every switch on, so a control read from the wrong setting shows.
    const stored: Partial<AudioSettings> = { master: 0.1, sfx: 0.2, crowd: 0.3, voice: 0.4, music: 0.6, dynamicMusic: true, duckMusic: true, playMusicInBackground: true };
    localStorage.setItem(AUDIO_SETTINGS_KEY, JSON.stringify(stored));
    const { default: FreshControls } = await freshControls();
    render(<FreshControls />);

    for (const [id, label, value] of [
      ["audio-master", "Master volume", "10"],
      ["audio-sfx", "Sound effects volume", "20"],
      ["audio-crowd", "Crowd volume", "30"],
      ["audio-voice", "Voice volume", "40"],
      ["audio-music", "Music volume", "60"],
    ] as const) {
      const slider = screen.getByTestId<HTMLInputElement>(id);
      expect(screen.getByLabelText(label), id).toBe(slider);
      expect(slider.value, id).toBe(value);
    }

    const station = screen.getByTestId<HTMLSelectElement>("audio-station");
    expect([...station.options].map((option) => [option.value, option.text])).toEqual([
      ["tavern", "Tavern"],
      ["edm", "EDM"],
      ["lofi", "Lo-fi"],
      ["epic", "Epic orchestral"],
    ]);

    for (const [id, label] of [
      ["audio-dynamic-music", "Dynamic music"],
      ["audio-duck-music", "Lower music under voices and big moments"],
      ["audio-music-background", "Keep playing music when this tab is in the background"],
    ] as const) {
      const box = screen.getByTestId<HTMLInputElement>(id);
      expect(screen.getByLabelText(label), id).toBe(box);
      expect(box.checked, id).toBe(true);
    }
    expect(description(screen.getByTestId("audio-music-background"))).toBe(BACKGROUND_HINT);
  });
});

describe("R6984000 a preference the device refused to keep", () => {
  it("R6984000 a refused mute flip shows the notice with Try again beside the panel, and retry keeps it", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      render(<AudioControls />);
      const mute = screen.getByTestId("audio-mute") as HTMLInputElement;
      fireEvent.click(mute);
      expect(mute.checked).toBe(true);
      expect(readAudioSettings().muted).toBe(true);
      expect(isAudioSettingsUnsaved()).toBe(true);
      expect(screen.getByTestId("storage-notice-audio")).toHaveTextContent("This device couldn't keep this setting");
    } finally {
      setItem.mockRestore();
    }
    fireEvent.click(screen.getByTestId("storage-retry-audio"));
    expect(JSON.parse(localStorage.getItem(AUDIO_SETTINGS_KEY) ?? "null")).toMatchObject({ muted: true });
    expect(isAudioSettingsUnsaved()).toBe(false);
    expect(screen.queryByTestId("storage-notice-audio")).toBeNull();
  });

  it("R6984000 with storage working no control ever shows the notice", () => {
    render(<AudioControls />);
    fireEvent.click(screen.getByTestId("audio-mute"));
    expect(screen.queryByTestId("storage-notice-audio")).toBeNull();
    expect(isAudioSettingsUnsaved()).toBe(false);
  });
});
