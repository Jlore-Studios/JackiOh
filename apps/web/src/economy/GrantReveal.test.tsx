// R10042003: each kind of account cosmetic arrives as what it is, more so for a Legendary or a Mythic, and stands still
// under Reduce motion, Low graphics and Big moments off. A grant on a card is grant-reveals.cy.tsx's (R3349000).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { fakeAudioEngine, seedSoundTables, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import { EMOTE_EMOJI_MS } from "../emotes/config.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { GRANT_MYTHIC_ENTRANCE_MS, GRANT_MYTHIC_MS, GRANT_WIPE_MS } from "../packs/packs.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { signIn, stubServer } from "../test/stubServer.ts";
import GrantReveal, { grantTestid as G, type GrantItem } from "./GrantReveal.tsx";

let engine: FakeAudioEngine;

const hero = (id: string, rarity: GrantItem["rarity"]): GrantItem => ({ cosmeticId: `portrait-${id}`, cardId: null, rarity });

function reveal(...items: GrantItem[]): { scene: HTMLElement; onDone: ReturnType<typeof vi.fn> } {
  const onDone = vi.fn();
  render(<GrantReveal items={items} onDone={onDone} />);
  return { scene: screen.getByTestId(G.scene), onDone };
}

/** Every setting that makes an arrival a still. */
const STILLS: readonly (readonly [string, () => unknown])[] = [
  ["Reduce motion", () => writeSettings({ reduceMotion: true })],
  ["The effects' own Reduce motion", () => setFxSettings({ motion: "reduce" })],
  ["Low graphics", () => writeSettings({ lowGraphics: true })],
  ["Big moments off", () => setFxSettings({ bigMoments: "off" })],
];

/** What each kind's art says of its motion, revealed in turn; an art that is not drawn fails the wait. */
async function artMotion(): Promise<Record<"portrait" | "dressing" | "emote" | "picture" | "frame", string | null>> {
  const { scene } = reveal(
    hero("yile", "Mythic"),
    { cosmeticId: "emote-crown", cardId: null, rarity: "Legendary" },
    { cosmeticId: "picture-void", cardId: null, rarity: "Mythic" },
    { cosmeticId: "frame-prism", cardId: null, rarity: "Mythic" },
  );
  const read = (index: number, selector: string, attribute: string): Promise<string | null> =>
    vi.waitFor(() => {
      const art = screen.getByTestId(G.after(index)).querySelector(selector);
      if (art === null) throw new Error(`${selector} is not drawn`);
      return art.getAttribute(attribute);
    });
  const portrait = await read(0, "[data-portrait-art]", "data-loop-motion");
  const dressing = await read(0, ".hero-dressing", "data-loop-motion");
  fireEvent.click(scene);
  const emote = await read(1, ".emote-hand__preview", "data-still");
  fireEvent.click(scene);
  const picture = await read(2, ".face-art", "data-loop-motion");
  fireEvent.click(scene);
  const frame = await read(3, ".face-art", "data-loop-motion");
  return { portrait, dressing, emote, picture, frame };
}

beforeEach(() => {
  engine = fakeAudioEngine();
  setAudioEngineForTests(engine);
  seedSoundTables();
  signIn("token-1");
  stubServer((call) =>
    call.path === "/api/profile" ? { status: 200, body: { face: { picture: "picture-crown", frame: "frame-ink" } } } : undefined,
  );
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  vi.useRealTimers();
  vi.unstubAllGlobals();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  window.localStorage.clear();
});

describe("R10042003 an account cosmetic arrives as what it is", () => {
  it("R10042003 an Epic hero lands and says their greeting, with no entrance", () => {
    const { scene } = reveal(hero("gary", "Epic"));
    expect(screen.getByTestId(G.after(0))).toHaveAttribute("data-look", "hero");
    expect(scene.querySelector(".grant-hero")).toHaveClass("grant-land");
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
    expect(engine.playVoice).toHaveBeenCalledTimes(1);
    expect(engine.playVoice.mock.calls[0]?.[1]).toBe("greetings");
  });

  it("R10042003 a Legendary hero makes their entrance", () => {
    const { scene } = reveal(hero("zephrys", "Legendary"));
    expect(screen.getByTestId("hero-entrance")).toHaveAttribute("data-hero", "zephrys");
    expect(engine.playVoice).toHaveBeenCalledTimes(1);
    expect(scene).toHaveAttribute("data-treatment", "grow");
    expect(scene).not.toHaveAttribute("data-moment");
  });

  it("R10042003 a Mythic's moment is longer and larger than a Legendary's", () => {
    const { scene } = reveal(hero("yile", "Mythic"));
    expect(scene).toHaveAttribute("data-moment", "mythic");
    expect(GRANT_MYTHIC_MS).toBeGreaterThan(GRANT_WIPE_MS);
    expect(scene.style.getPropertyValue("--grant-wipe")).toBe(`${String(GRANT_MYTHIC_MS)}ms`);
    expect(screen.getByTestId("hero-entrance").style.getPropertyValue("--entrance-ms")).toBe(`${String(GRANT_MYTHIC_ENTRANCE_MS)}ms`);
  });

  it("R10042003 an emote plays once with its sound, then stays", () => {
    vi.useFakeTimers();
    reveal({ cosmeticId: "emote-crown", cardId: null, rarity: "Legendary" });
    expect(screen.getByTestId("emote-bubble")).toHaveAttribute("data-emoji", "crown");
    expect(engine.playSfx).toHaveBeenCalledWith("emoteCrown");
    act(() => {
      vi.advanceTimersByTime(EMOTE_EMOJI_MS);
    });
    expect(screen.queryByTestId("emote-bubble")).toBeNull();
    expect(screen.getByTestId(G.after(0)).querySelector(".emote-emoji-svg")).not.toBeNull();
  });

  it("R10042003 a picture lands in the frame the account wears", async () => {
    reveal({ cosmeticId: "picture-dice", cardId: null, rarity: "Epic" });
    expect(screen.getByTestId(G.after(0))).toHaveAttribute("data-look", "picture");
    await vi.waitFor(() => {
      expect(screen.getByTestId(faceTestid)).toHaveAttribute("data-frame-worn", "frame-ink");
    });
    expect(screen.getByTestId(faceTestid)).toHaveAttribute("data-picture", "picture-dice");
  });

  it("R10042003 a frame closes round the picture the account wears", async () => {
    reveal({ cosmeticId: "frame-circuit", cardId: null, rarity: "Legendary" });
    expect(screen.getByTestId(G.after(0))).toHaveAttribute("data-look", "frame");
    await vi.waitFor(() => {
      expect(screen.getByTestId(faceTestid)).toHaveAttribute("data-picture", "picture-crown");
    });
    expect(screen.getByTestId(faceTestid)).toHaveAttribute("data-frame-worn", "frame-circuit");
  });

  it.each(STILLS)("R10042003 %s shows each as a still", (_name, choose) => {
    choose();
    const { scene } = reveal(hero("yile", "Mythic"), { cosmeticId: "emote-crown", cardId: null, rarity: "Legendary" });
    expect(scene).toHaveAttribute("data-motion", "reduce");
    expect(scene).not.toHaveAttribute("data-moment");
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
    fireEvent.click(scene);
    expect(screen.queryByTestId("emote-bubble")).toBeNull();
    expect(screen.getByTestId(G.after(1)).querySelector(".emote-emoji-svg")).not.toBeNull();
  });

  it.each(STILLS)("R10042003 %s holds the art of each still", async (_name, choose) => {
    choose();
    expect(await artMotion()).toEqual({ portrait: "held", dressing: "held", emote: "true", picture: "held", frame: "held" });
  });

  it("R10042003 the art moves when no setting holds it", async () => {
    expect(await artMotion()).toEqual({ portrait: null, dressing: "on", emote: null, picture: "on", frame: "on" });
  });

  it("R10042003 a tap moves on to the next at once, and Skip ends them all", () => {
    const { scene, onDone } = reveal(hero("yile", "Mythic"), hero("gary", "Epic"), hero("ky", "Mythic"));
    fireEvent.click(scene);
    expect(screen.getByTestId(G.name(1))).toHaveTextContent("Gary");
    fireEvent.click(screen.getByTestId(G.skip));
    expect(onDone).toHaveBeenCalledTimes(1);
  });
});
