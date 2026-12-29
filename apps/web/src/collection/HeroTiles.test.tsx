// The Collection's heroes (R10040000, R10040002): all 18 are shown, a locked one can be looked at whole before it is
// owned, and an owned one is picked as the favorite and let go.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { PORTRAIT_IDS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { loadSoundTables, setSoundTablesForTests } from "../audio/soundTablesLoader.ts";
import { fakeAudioEngine, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { AccountCosmeticsOwned, readCosmetics, resetCosmeticsForTests } from "../cards/cosmetics.ts";
import { emoteShowInfo } from "../emotes/play.ts";
import { portraitCosmeticId } from "../emotes/portraitCosmetic.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { collectionTestid as T } from "./collection.ts";
import HeroTiles from "./HeroTiles.tsx";

let engine: FakeAudioEngine;

beforeAll(async () => {
  await loadSoundTables();
});

beforeEach(() => {
  engine = fakeAudioEngine();
  setAudioEngineForTests(engine);
});

afterEach(() => {
  setAudioEngineForTests(null);
  cleanup();
  window.localStorage.clear();
  resetCosmeticsForTests();
  __resetSettingsForTests();
});

function heroes(...owned: string[]): ReactElement {
  return (
    <AccountCosmeticsOwned owned={new Set(owned)}>
      <HeroTiles />
    </AccountCosmeticsOwned>
  );
}

const tile = (hero: (typeof PORTRAIT_IDS)[number]): HTMLElement => screen.getByTestId(T.tile(portraitCosmeticId(hero)));

function lookAt(hero: (typeof PORTRAIT_IDS)[number]): HTMLElement {
  fireEvent.click(within(tile(hero)).getByRole("button"));
  return screen.getByTestId(T.preview);
}

describe("the Collection's heroes", () => {
  it("R10040001 every hero is a tile, owned or locked, and its picture stands still in the grid", () => {
    render(heroes("portrait-ky"));
    for (const hero of PORTRAIT_IDS) {
      expect(tile(hero), hero).toHaveAttribute("data-owned", String(hero === "vanilla" || hero === "ky"));
      expect(tile(hero).querySelector("[data-portrait-art]"), hero).toHaveAttribute("data-loop-motion", "held");
    }
  });

  it("R10040002 a hero opened before the voice table is in shows its lines' words once it is", async () => {
    const tables = await loadSoundTables();
    setSoundTablesForTests(null);
    render(heroes());
    const line = within(lookAt("ky")).getByTestId(T.heroLine("greetings"));
    act(() => {
      setSoundTablesForTests(tables);
    });
    const { text } = emoteShowInfo("ky", "greetings", tables.cardAudio);
    expect(text).not.toBeNull();
    expect(line).toHaveTextContent(String(text));
  });

  it("R10040002 a locked hero shows its portrait, entrance and five lines", () => {
    render(heroes());
    const preview = lookAt("wagtoggle");
    expect(preview).toHaveAttribute("data-owned", "false");
    expect(preview.querySelector('[data-portrait-art="wagtoggle"] .hero-bust')).not.toBeNull();
    expect(within(preview).queryByTestId(T.heroFavorite)).toBeNull();
    for (const emote of VOICE_EMOTE_IDS) {
      const line = within(preview).getByTestId(T.heroLine(emote));
      expect(line).toHaveTextContent(String(emoteShowInfo("wagtoggle", emote).text));
      fireEvent.click(line);
    }
    expect(vi.mocked(engine.playVoice).mock.calls.map((call) => call.slice(0, 2))).toEqual(VOICE_EMOTE_IDS.map((emote) => ["emote-wagtoggle", emote]));
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
    fireEvent.click(within(preview).getByTestId(T.heroEntrance));
    expect(screen.getByTestId("hero-entrance")).toHaveAttribute("data-hero", "wagtoggle");
  });

  it("R10040002 an Epic hero offers no entrance, and Reduce motion plays none", () => {
    render(heroes());
    expect(within(lookAt("pancake")).queryByTestId(T.heroEntrance)).toBeNull();
    cleanup();
    writeSettings({ reduceMotion: true });
    render(heroes());
    expect(within(lookAt("zephrys")).getByTestId(T.heroEntrance)).toBeDisabled();
  });

  it("R10040000 an owned hero is made the favorite, and pressing again lets it go", () => {
    render(heroes("portrait-ky"));
    const favorite = within(lookAt("ky")).getByTestId(T.heroFavorite);
    expect(favorite).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(favorite);
    expect(readCosmetics().portrait).toBe("portrait-ky");
    expect(tile("ky")).toHaveAttribute("data-equipped", "true");
    expect(favorite).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(favorite);
    expect(readCosmetics()).not.toHaveProperty("portrait");
    expect(tile("ky")).toHaveAttribute("data-equipped", "false");
  });
});
