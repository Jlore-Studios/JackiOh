// R3342000: tests for the TileAura component (issue #3342).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { setAudioEngineForTests } from "../../audio/engine.ts";
import { fakeAudioEngine, type FakeAudioEngine } from "../../audio/test/fakeAudio.ts";
import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { testid } from "../../game/contract.ts";
import Zone from "../../game/Zone.tsx";
import { touchHaptic } from "../../haptics/haptics.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { baseView, emptySide, unit } from "../../test/fixtures.ts";
import { readSheet, setReducedMotion } from "../../test/setup.ts";
import { CATALOG } from "../../wire/cards.ts";
import { FX_PARTICLE_CAP_MOBILE } from "../constants.ts";
import { resetFxSettingsForTests, setFxSettings } from "../settings.ts";
import { resetShedForTests, setShedLevel, setShedPointer, SHED_AURAS, SHED_FACES, SHED_FULL, SHED_LOOPS, SHED_MOTES, SHED_STILL } from "../shed.ts";
import {
  TILE_EDGE,
  TILE_EDGE_REST_OPACITY,
  TILE_LIT_BOOST,
  TILE_PATTERN_OPACITY,
  TILE_PATTERN_REST_OPACITY,
  TILE_PULSE_ACTIVE_MS,
  TILE_PULSE_MAX_MS,
  TILE_PARTICLE_SHARE,
  TILE_TOUCH_GAP_MS,
} from "./config.ts";
import { TileAura } from "./TileAura.tsx";
import { tileMoteBudget } from "./tile.ts";

vi.mock("../../haptics/haptics.ts", async () => {
  const actual = await vi.importActual("../../haptics/haptics.ts");
  return {
    ...actual,
    touchHaptic: vi.fn(),
  };
});

const lookup = lookupFromDefs(CATALOG);

let engine: FakeAudioEngine;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance", "Date"] });
  localStorage.clear();
  resetFxSettingsForTests();
  __resetSettingsForTests();
  engine = fakeAudioEngine();
  setAudioEngineForTests(engine);
  vi.clearAllMocks();
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  setReducedMotion(false);
  resetFxSettingsForTests();
  __resetSettingsForTests();
  setAudioEngineForTests(null);
  resetShedForTests();
  localStorage.clear();
  vi.clearAllMocks();
});

function renderZone(view: PlayerView, highlight?: Parameters<typeof Zone>[0]["highlight"], animating?: Parameters<typeof Zone>[0]["animating"]) {
  return render(
    <CatalogContext.Provider value={lookup}>
      <Zone view={view} side="you" row="units" lane={1} highlight={highlight} animating={animating} />
    </CatalogContext.Provider>,
  );
}

describe("R3342000 TileAura component", () => {
  it("R3342000 the aura is the zone's first child with tier, look, pattern; no defId leaks into HTML", () => {
    // core-100 is a Mythic unit
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-mythic-1" })] }),
    });
    renderZone(view);

    const zone = screen.getByTestId(testid.zone("you", "units", 1));
    const aura = zone.querySelector(".tile-aura");
    expect(aura).not.toBeNull();
    expect(zone.firstElementChild).toBe(aura);

    expect(aura?.getAttribute("data-tile-tier")).toBe("Mythic");
    expect(aura?.getAttribute("data-tile-look")).toBeDefined();
    expect(aura?.getAttribute("data-tile-pattern")).toBe("circuitry");
    expect(aura?.outerHTML).not.toContain("core-100");
  });

  it("R3342000 mouse hover and press triggers one ripple, auraTouch sound, no haptic, throttling rapid touches", async () => {
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-mythic-1" })] }),
    });
    renderZone(view);

    const zone = screen.getByTestId(testid.zone("you", "units", 1));
    const aura = zone.querySelector(".tile-aura")!;
    expect(aura).not.toBeNull();

    // Hover (pointerenter with mouse)
    fireEvent.pointerEnter(zone);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);
    expect(engine.playSfx).toHaveBeenCalledWith("auraTouch", expect.objectContaining({ hue: expect.any(Number) }));
    expect(touchHaptic).not.toHaveBeenCalled();
    expect(aura.querySelector(".tile-aura-ripple")).not.toBeNull();

    // Second touch inside gap is throttled
    fireEvent.pointerDown(zone);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);

    // After gap, pointerDown fires again
    vi.advanceTimersByTime(TILE_TOUCH_GAP_MS + 20);
    fireEvent.pointerDown(zone);
    expect(engine.playSfx).toHaveBeenCalledTimes(2);
    expect(touchHaptic).not.toHaveBeenCalled(); // mouse pointerdown does not call touchHaptic
  });

  it("R3342000 touch pointerdown calls touchHaptic", async () => {
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-mythic-1" })] }),
    });
    renderZone(view);

    const zone = screen.getByTestId(testid.zone("you", "units", 1));

    vi.advanceTimersByTime(TILE_TOUCH_GAP_MS + 10);

    const touchEvent = new Event("pointerdown", { bubbles: true });
    Object.defineProperty(touchEvent, "pointerType", { value: "touch" });
    fireEvent(zone, touchEvent);

    expect(touchHaptic).toHaveBeenCalledTimes(1);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);
  });

  it("R3342000 animating damage sets hit, destroyed sets out, selected sets lit, slumber sets dim", () => {
    const unitId = "u-state-1";
    const cardTestid = testid.card(unitId);

    // Damage -> hit
    const damageView = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: unitId })] }),
    });
    const { unmount: unmount1 } = renderZone(damageView, undefined, new Map([[cardTestid, "damage"]]));
    expect(screen.getByTestId(testid.zone("you", "units", 1)).querySelector(".tile-aura")?.getAttribute("data-tile-hit")).toBe("true");
    unmount1();

    // Destroyed -> state="out"
    const { unmount: unmount2 } = renderZone(damageView, undefined, new Map([[cardTestid, "destroyed"]]));
    expect(screen.getByTestId(testid.zone("you", "units", 1)).querySelector(".tile-aura")?.getAttribute("data-tile-state")).toBe("out");
    unmount2();

    // Selected -> lit="true"
    const { unmount: unmount3 } = renderZone(damageView, {
      legal: new Set(),
      selected: new Set([cardTestid]),
    });
    const lit = screen.getByTestId(testid.zone("you", "units", 1)).querySelector(".tile-aura") as HTMLElement;
    expect(lit.getAttribute("data-tile-lit")).toBe("true");
    // The lit boost holds at rest too, not only while a pulse fires (R7602000 leaves R3342000's lit alone).
    expect(lit.getAttribute("data-tile-pulse")).toBe("off");
    expect(Number(lit.style.getPropertyValue("--tile-edge"))).toBeCloseTo(TILE_EDGE_REST_OPACITY + TILE_LIT_BOOST, 5);
    unmount3();

    // Slumber -> state="dim"
    const slumberView = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: unitId, slumber: {} })] }),
    });
    const { unmount: unmount4 } = renderZone(slumberView);
    expect(screen.getByTestId(testid.zone("you", "units", 1)).querySelector(".tile-aura")?.getAttribute("data-tile-state")).toBe("dim");
    unmount4();
  });

  it("R3342000 under setReducedMotion and reduceMotion setting: motion is still, no motes, no ripple, sound plays", async () => {
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-still-1" })] }),
    });

    // 1. via setReducedMotion(true)
    setReducedMotion(true);
    const { unmount: unmount1 } = renderZone(view);
    const zone1 = screen.getByTestId(testid.zone("you", "units", 1));
    const aura1 = zone1.querySelector(".tile-aura")!;
    expect(aura1.getAttribute("data-tile-motion")).toBe("still");
    expect(aura1.querySelectorAll(".tile-aura-mote")).toHaveLength(0);

    fireEvent.pointerEnter(zone1);
    expect(aura1.querySelectorAll(".tile-aura-ripple")).toHaveLength(0);
    expect(engine.playSfx).toHaveBeenCalledTimes(1);
    unmount1();

    // 2. via setting panel reduceMotion
    setReducedMotion(false);
    writeSettings({ reduceMotion: true });
    vi.advanceTimersByTime(10);

    const { unmount: unmount2 } = renderZone(view);
    const zone2 = screen.getByTestId(testid.zone("you", "units", 1));
    const aura2 = zone2.querySelector(".tile-aura")!;
    expect(aura2.getAttribute("data-tile-motion")).toBe("still");
    expect(aura2.querySelectorAll(".tile-aura-mote")).toHaveLength(0);
    unmount2();
  });

  it("R3342000 intensity off renders no .tile-aura", () => {
    setFxSettings({ intensity: "off" });
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-off-1" })] }),
    });
    renderZone(view);

    const zone = screen.getByTestId(testid.zone("you", "units", 1));
    expect(zone.querySelector(".tile-aura")).toBeNull();
  });

  it("R3342000 at width 390 motes in a 20-tile board stay within budget", () => {
    const singleBudget = tileMoteBudget("Mythic", 20, 1, 390);
    expect(20 * singleBudget).toBeLessThanOrEqual(Math.floor(TILE_PARTICLE_SHARE * FX_PARTICLE_CAP_MOBILE));
  });
});

describe("R7602000 a tile aura rests low and pulses occasionally", () => {
  const mythicView = (): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-pulse-1" })] }),
    });

  const auraOf = (): HTMLElement => {
    const zone = screen.getByTestId(testid.zone("you", "units", 1));
    const aura = zone.querySelector(".tile-aura");
    expect(aura).not.toBeNull();
    return aura as HTMLElement;
  };

  it("R7602000 the edge and pattern no longer loop: they rest low, flare on a pulse and fade back", () => {
    // No endless tile-pulse loop runs on either.
    const css = readSheet("src/fx/aura/tile.css");
    expect(css).not.toContain("@keyframes tile-pulse");
    expect(css).not.toMatch(/tile-pulse[^;{]*infinite/);
    renderZone(mythicView());
    const aura = auraOf();
    expect(aura.getAttribute("data-tile-motion")).toBe("on");
    expect(aura.getAttribute("data-tile-pulse")).toBe("off");
    expect(aura.style.getPropertyValue("--tile-edge")).toBe(String(TILE_EDGE_REST_OPACITY));
    expect(aura.style.getPropertyValue("--tile-pattern-opacity")).toBe(String(TILE_PATTERN_REST_OPACITY));
    // Inside the longest interval a pulse flares the edge and the pattern to their peaks.
    act(() => {
      vi.advanceTimersByTime(TILE_PULSE_MAX_MS);
    });
    expect(aura.getAttribute("data-tile-pulse")).toBe("on");
    expect(aura.style.getPropertyValue("--tile-edge")).toBe(String(TILE_EDGE.Mythic));
    expect(aura.style.getPropertyValue("--tile-pattern-opacity")).toBe(String(TILE_PATTERN_OPACITY));
    act(() => {
      vi.advanceTimersByTime(TILE_PULSE_ACTIVE_MS + 100);
    });
    expect(aura.getAttribute("data-tile-pulse")).toBe("off");
    expect(aura.style.getPropertyValue("--tile-edge")).toBe(String(TILE_EDGE_REST_OPACITY));
  });

  it("R7602000 one card pulses the same way every game, and still tiles never pulse", () => {
    const run = (): (string | null)[] => {
      renderZone(mythicView());
      const aura = auraOf();
      const states: (string | null)[] = [aura.getAttribute("data-tile-pulse")];
      for (const step of [1000, 2000, 2000, 2000, 2000, 2000]) {
        act(() => {
          vi.advanceTimersByTime(step);
        });
        states.push(aura.getAttribute("data-tile-pulse"));
      }
      cleanup();
      return states;
    };
    const first = run();
    expect(first).toContain("on");
    expect(run()).toEqual(first);
    // Still tiles keep the rest edge with no timer: advancing changes nothing.
    setReducedMotion(true);
    renderZone(mythicView());
    const aura = auraOf();
    expect(aura.getAttribute("data-tile-motion")).toBe("still");
    expect(aura.getAttribute("data-tile-pulse")).toBe("off");
    expect(aura.style.getPropertyValue("--tile-edge")).toBe(String(TILE_EDGE_REST_OPACITY));
    act(() => {
      vi.advanceTimersByTime(TILE_PULSE_MAX_MS + TILE_PULSE_ACTIVE_MS);
    });
    expect(aura.getAttribute("data-tile-pulse")).toBe("off");
  });
});

describe("R3351000 the living game's shared shed order", () => {
  it("R3351000 at the far auras stage the tile halves its motes with the far auras", () => {
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-shed-1" })] }),
    });
    renderZone(view);
    const zone = screen.getByTestId(testid.zone("you", "units", 1));
    // A Mythic alone: five motes at full intensity (TILE_MOTES_MYTHIC), two shed.
    expect(zone.querySelectorAll(".tile-aura-mote")).toHaveLength(5);
    act(() => {
      setShedLevel(SHED_AURAS);
    });
    expect(zone.querySelectorAll(".tile-aura-mote")).toHaveLength(2);
    act(() => {
      setShedLevel(SHED_FULL);
    });
    expect(zone.querySelectorAll(".tile-aura-mote")).toHaveLength(5);
  });

  it("R3351000 R5390000 a shed to the loops, the still stage or the motes re-renders no tile aura; far auras does", () => {
    // #3674: a tile reads only the shed's aura scale, so the motes stage, the faces stage past it and the pointer cost no render.
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { defId: "core-100", instanceId: "u-shed-2" })] }),
    });
    let renders = 0;
    const { container } = render(
      <Profiler
        id="tile"
        onRender={() => {
          renders += 1;
        }}
      >
        <TileAura view={view} side="you" row="units" lane={1} />
      </Profiler>,
    );
    expect(container.querySelectorAll(".tile-aura-mote")).toHaveLength(5);
    const settled = renders;
    for (const stage of [SHED_LOOPS, SHED_STILL, SHED_MOTES]) {
      act(() => {
        setShedLevel(stage);
      });
    }
    act(() => {
      setShedPointer({ x: 10, y: 10 });
    });
    expect(renders).toBe(settled);
    act(() => {
      setShedLevel(SHED_AURAS);
    });
    expect(renders).toBe(settled + 1);
    expect(container.querySelectorAll(".tile-aura-mote")).toHaveLength(2);
    act(() => {
      setShedLevel(SHED_FACES);
    });
    expect(renders).toBe(settled + 1);
  });
});
