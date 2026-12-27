// R9647000: on `/` the sound tables wait for a gesture, or for the visitor to leave. The loader is stubbed, so what is
// counted is what asks for the tables.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const loadWasm = vi.hoisted(() => vi.fn<() => Promise<void>>());
vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<object>()), loadWasm }));

import { landingHold } from "../wasm/bootHold.ts";
import { createAudioEngine } from "./engine.ts";
import { createMusicPlayer } from "./music.ts";
import { setSoundTablesForTests } from "./soundTablesLoader.ts";
import { fakeContextFactory } from "./test/fakeAudio.ts";

beforeEach(() => {
  setSoundTablesForTests(null);
  // Never in: the tables' chunk waits for it, and only the ask is counted.
  loadWasm.mockReset().mockReturnValue(new Promise<void>(() => undefined));
});

afterEach(() => {
  landingHold.release();
});

describe("R9647000 the sound tables on /", () => {
  it("R9647000 on / neither the music player nor the audio engine asks for the sound tables before unlock()", () => {
    landingHold.hold();
    createMusicPlayer();
    const engine = createAudioEngine({ createContext: fakeContextFactory().create });
    expect(loadWasm).not.toHaveBeenCalled();

    engine.unlock();
    expect(loadWasm).toHaveBeenCalled();
  });

  it("R9647000 a visitor who leaves / without a gesture gets them then", () => {
    landingHold.hold();
    createMusicPlayer();
    expect(loadWasm).not.toHaveBeenCalled();
    landingHold.release();
    expect(loadWasm).toHaveBeenCalledTimes(1);
  });

  it("R9647000 on any other route both ask as they are built", () => {
    createMusicPlayer();
    expect(loadWasm).toHaveBeenCalledTimes(1);
    createAudioEngine();
    expect(loadWasm).toHaveBeenCalledTimes(2);
  });
});
