// The bartender on the screen.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "../../audio/engine.ts";
import { readAudioSettings } from "../../audio/settings.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import BattlegroundsScreen from "../BattlegroundsScreen.tsx";
import { BattlegroundsContext } from "../store.ts";
import { playedLobby, seenBy, shopView, spectating, testStore, type TestStore } from "../test/fixtures.ts";
import { talkingEngine, type Talking } from "../test/talking.ts";
import { bgTestid } from "../testids.ts";
import { loadBook } from "./book.ts";
import { bartenderQuiet } from "./quiet.ts";
import { BARTENDER_NAMES, bartenderOf } from "./who.ts";

let talking: Talking;

beforeEach(() => {
  talking = talkingEngine();
  setAudioEngineForTests(talking.engine);
});

afterEach(() => {
  cleanup();
  bartenderQuiet.write(false);
  setAudioEngineForTests(null);
  resetLocaleForTests();
  vi.useRealTimers();
});

/** The first shop, come to from the hero pick as a player does, with the bartender's lines at hand. */
async function firstShop(): Promise<TestStore> {
  const shop = shopView();
  const who = bartenderOf(shop);
  if (who === null) throw new Error("nobody at the bar");
  await loadBook(who);
  const store = testStore({ ...shop, phase: "hero" });
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  expect(screen.queryByTestId(bgTestid.bartender)).toBeNull();
  act(() => {
    store.set({ view: shop });
  });
  return store;
}

const says = (): string => screen.getByTestId(bgTestid.bartenderSays).textContent;

describe("R9954002 the bartender on the screen", () => {
  it("R9954002 stands in the shop with a name, and greets the table in words and in voice", async () => {
    await firstShop();
    const who = bartenderOf(shopView());
    const bar = screen.getByTestId(bgTestid.bartender);
    expect(bar.dataset["who"]).toBe(who);
    expect(screen.getByTestId(bgTestid.bartenderQuiet)).toHaveAccessibleName(new RegExp(BARTENDER_NAMES[who ?? "bobby"]));
    await vi.waitFor(() => {
      expect(says()).toMatch(/[.?!]$/);
    }, 4000);
    expect(screen.getByTestId(bgTestid.bartenderSays)).toHaveAttribute("lang", "en");
    expect(talking.heard).toMatchObject([{ defId: who }]);
    expect(talking.engine.addVoices).toHaveBeenCalled();
  });

  it("R9954002 one press quiets them, kept on the device, and touches no sound of the page's", async () => {
    await firstShop();
    await vi.waitFor(says, 4000);
    const before = readAudioSettings();
    fireEvent.click(screen.getByTestId(bgTestid.bartenderQuiet));
    expect(screen.queryByTestId(bgTestid.bartenderSays)).toBeNull();
    expect(talking.engine.speaking()).toBe(false);
    expect(bartenderQuiet.read()).toBe(true);
    expect(readAudioSettings()).toEqual(before);
    expect(screen.getByTestId(bgTestid.bartender)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(bgTestid.bartenderQuiet));
    expect(bartenderQuiet.read()).toBe(false);
  });

  it("R9939000 one who is out and watches hears no bartender they cannot see, and has the farewell at the final places", async () => {
    vi.useFakeTimers();
    const wait = (ms: number): Promise<void> =>
      act(async () => {
        await vi.advanceTimersByTimeAsync(ms);
      });
    const store = await firstShop();
    // Moves the fake clock on as it looks.
    await vi.waitFor(says, 4000);
    const { view, watching } = spectating({ view: { ...shopView(), seat: 2 }, fight: null }, 0);
    // The viewer's own view comes first, as the server sends it.
    act(() => {
      store.set({ view });
    });
    act(() => {
      store.set({ watching: watching ?? null });
    });
    const heard = talking.heard.length;
    expect(screen.getByTestId(bgTestid.spectator)).toBeInTheDocument();
    expect(screen.queryByTestId(bgTestid.bartender)).toBeNull();
    await wait(30_000);
    expect(talking.engine.speaking()).toBe(false);
    expect(talking.heard).toHaveLength(heard);
    act(() => {
      store.set({ view: seenBy(playedLobby().over, 0), watching: null });
    });
    await vi.waitFor(says, 4000);
    expect(talking.heard).toHaveLength(heard + 1);
    expect(screen.getByTestId(bgTestid.bartenderQuiet)).toBeInTheDocument();
  });

  it("R9954002 the bubble is in Chinese where the page is", async () => {
    await act(() => setLocale("zh-CN"));
    await firstShop();
    await vi.waitFor(() => {
      expect(says()).toMatch(/\p{Script=Han}/u);
    }, 4000);
  });
});
