// The pack-opening scene and the card packs panel (#1308, §14.3, §14.4), with its token bars (#1663, R1953000,
// R1999000), the page's fresh read (#1309) and one spend at a time (R2378000). Nothing here rolls a pack: the
// fixtures are what `GET /api/packs` and `POST /api/packs/open` (one opening of `POST /api/packs/open-all`'s,
// R3212000) answer, and the audio engine is the recording fake the audio suite's own wiring test uses.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { CATALOG } from "@jackioh/cards";
import type { PrintedRarity } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GLOBAL_PACK_NAME, PACKS_OPEN_ALL_BATCH, PACK_SLOTS } from "@jackioh/server-config";

/** R5572000: the scene's fx director, recording every cue it is asked to play. */
const { playSpy, clearSpy } = vi.hoisted(() => ({ playSpy: vi.fn(), clearSpy: vi.fn() }));
vi.mock("../fx/director.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../fx/director.ts")>();
  return {
    ...actual,
    createFxDirector: () => ({
      play: playSpy,
      clear: clearSpy,
      cut: () => undefined,
      dismissBanner: () => undefined,
      release: () => undefined,
      pause: () => undefined,
      resume: () => undefined,
      active: () => 0,
      particles: () => 0,
      capacity: () => 0,
      shedLevel: () => 0,
      dispose: () => undefined,
    }),
  };
});

import { setAudioEngineForTests } from "../audio/engine.ts";
import { SFX } from "../audio/sfx.ts";
import { fakeAudioEngine, type FakeAudioEngine } from "../audio/test/fakeAudio.ts";
import {
  DEFAULT_CARD_COSMETICS,
  readCardPicks,
  readCosmetics,
  resetCosmeticsForTests,
  writeCardFullArt,
  writeCardPick,
  writeCosmetics,
} from "../cards/cosmetics.ts";
import { hasUnseen, unseenForCard } from "../collection/newLevels.ts";
import { flightsMs } from "../economy/bars.ts";
import { grantTestid } from "../economy/GrantReveal.tsx";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import type { FxCue, FxRaysCue } from "../fx/types.ts";
import { HAPTIC_MIN_GAP_MS, HAPTIC_PATTERNS, resetSharedHapticsForTests } from "../haptics/haptics.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { keptPaths, type CollectionResponse, type OpenedPackResponse, type PackSlot, type PacksResponse } from "../net/api.ts";
import { expireRead } from "../net/readCache.ts";
import { whileSpending } from "../net/spending.ts";
import { writeHapticsSettings } from "../haptics/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { cosmeticName } from "../shop/shop.ts";
import { expectEmptyState } from "../test/empty.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { refusal, stubServer, type Reply } from "../test/stubServer.ts";
import { openedPack, packsInfo } from "./fixtures.ts";
import { resetTrayForTests } from "./HeldPacksTray.tsx";
import PackOpening, { PackScene, type PackSceneProps } from "./PackOpening.tsx";
import {
  GRANT_TAKEOVER_SHORT_MS,
  PACK_ALTAR_REST_MS,
  PACK_BURST_BY_PACK,
  PACK_BURST_SIZE_PX,
  PACK_BURST_SPEED,
  PACK_BURSTS,
  PACK_CHARGE_SETTLE_MS,
  PACK_CHARGE_TICK_MS,
  PACK_DEAL_MS,
  PACK_DISSOLVE_MS,
  PACK_HAUL_STAGGER_FACES,
  PACK_HAUL_STAGGER_MS,
  PACK_HEAP_CARDS,
  PACK_HEAP_MS,
  PACK_HOLD_LEGENDARY_MS,
  PACK_HOLD_MS,
  PACK_HOLD_MYTHIC_MS,
  PACK_RARE_BURST_DELAY_MS,
  PACK_RARE_CHARGE_MS,
  PACK_RARE_COOL_MS,
  PACK_RARE_EDGE_MS,
  PACK_RARE_FACE_MS,
  PACK_RARE_TURN_MS,
  PACK_RAYS_MS,
  PACK_SLOT_GLOW_EPIC_PX,
  PACK_SLOT_GLOW_LEGENDARY_PX,
  PACK_SLOT_GLOW_MYTHIC_PX,
  PACK_SLOT_GLOW_RARE_PX,
  PACK_SLOT_HOVER_SCALE,
  PACK_STAMP_MS,
  PACK_TEAR_COMMIT_FRACTION,
  PACK_TEAR_FEEDBACK_STEP,
  PACK_TEAR_MS,
  bestRarity,
  bestRaysCues,
  burstPacks,
  chargeCues,
  chargeMomentFor,
  COSMETIC_PACK,
  DUNGEON_BOSS_PACK,
  DUNGEON_ENEMY_PACK,
  DUNGEON_FILTER_PACK,
  DUNGEON_RANDOM_PACK,
  haulEntries,
  haulTally,
  holdMsFor,
  holdsToFlip,
  legendaryFlareCues,
  orderGrantsRarestLast,
  packBurstCues,
  packBurstDelayMs,
  packTestid as T,
  packWrapTestid,
  percent,
  playStinger,
  revealCues,
  slotOutcome,
  treatmentOf,
  withOpening,
} from "./packs.ts";
import { shopPacks } from "../shop/shop.ts";
import { FX_INTENSITY_SCALE, FX_MAX_PARTICLE_LIFE_MS, FX_PARTICLE_CAP_MOBILE } from "../fx/constants.ts";
import { createParticleSystem } from "../fx/particles.ts";
import { PARTICLE_PRESETS } from "../fx/presets.ts";
import { createRng } from "../fx/rng.ts";

const TOKEN = "token-1";
const NO_PACK = "no unopened pack of that kind";
const GARY = "Gary the Gambler full art";
const SPENT = "Duplicate: +4 card token bar, +4 cosmetic token bar";

let engine: FakeAudioEngine;

beforeEach(() => {
  engine = fakeAudioEngine();
  setAudioEngineForTests(engine);
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetSharedHapticsForTests();
  resetTrayForTests();
  playSpy.mockClear();
  clearSpy.mockClear();
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetSharedHapticsForTests();
  resetLocaleForTests();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("#1308 the pack model", () => {
  it("percent says a rate to a tenth of a point", () => {
    expect(percent(0.29)).toBe("29%");
    expect(percent(0.082)).toBe("8.2%");
    expect(percent(0.005)).toBe("0.5%");
  });

  it("the best rarity is the highest slot's, and Epic and above hold to flip", () => {
    const { slots } = openedPack();
    expect(bestRarity(slots)).toBe("Mythic");
    expect(bestRarity(slots.slice(1))).toBe("Epic");
    expect(bestRarity(slots.slice(2, 4))).toBe("Rare");
    expect(bestRarity(slots.slice(4))).toBe("Common");
    expect(bestRarity([])).toBe("Common");
    expect(["Common", "Rare", "Epic", "Legendary", "Mythic"].map((rarity) => holdsToFlip(rarity as "Common"))).toEqual([
      false,
      false,
      true,
      true,
      true,
    ]);
  });

  it("R5573000 holds last longer the rarer the card, and only Epic and above hold", () => {
    expect(holdMsFor("Common")).toBeNull();
    expect(holdMsFor("Rare")).toBeNull();
    expect(holdMsFor("Epic")).toBe(PACK_HOLD_MS);
    expect(holdMsFor("Legendary")).toBe(PACK_HOLD_LEGENDARY_MS);
    expect(holdMsFor("Mythic")).toBe(PACK_HOLD_MYTHIC_MS);
    expect(PACK_HOLD_LEGENDARY_MS).toBeGreaterThan(PACK_HOLD_MS);
    expect(PACK_HOLD_MYTHIC_MS).toBeGreaterThan(PACK_HOLD_LEGENDARY_MS);
    expect(chargeMomentFor("Common")).toBeNull();
    expect(chargeMomentFor("Rare")).toBeNull();
    expect(chargeMomentFor("Epic")).toBe("packChargeEpic");
    expect(chargeMomentFor("Legendary")).toBe("packChargeLegendary");
    expect(chargeMomentFor("Mythic")).toBe("packChargeMythic");
  });

  it("R5573000 each charge tick draws one short inward projectile", () => {
    expect(chargeCues("Common", "pack-slot-0", 1)).toEqual([]);
    expect(chargeCues("Rare", "pack-slot-0", 1)).toEqual([]);
    for (const [rarity, preset] of [
      ["Epic", "arcane"],
      ["Legendary", "gold"],
      ["Mythic", "prismatic"],
    ] as const) {
      expect(chargeCues(rarity, "pack-slot-2", 1), rarity).toEqual([
        {
          kind: "projectile",
          preset,
          from: { kind: "testid", testid: "pack-scene" },
          to: { kind: "testid", testid: "pack-slot-2" },
          delayMs: 0,
          flightMs: PACK_CHARGE_TICK_MS,
          density: 1,
        },
      ]);
    }
    expect(chargeCues("Epic", "pack-slot-2", 0.5)[0]).toMatchObject({ density: 0.5 });
  });

  it("each grant says what the slot became", () => {
    const [, , cosmetic, , card] = openedPack().slots;
    expect(slotOutcome(card!, 0)).toBe("New card");
    expect(slotOutcome(cosmetic!, 0)).toBe(`New cosmetic: ${GARY}`);
    expect(cosmeticName("full-art-gary-the-gambler")).toBe(GARY);
    expect(cosmeticName("not-in-the-registry")).toBe("not-in-the-registry");
    expect(
      slotOutcome(
        {
          rarity: "Common",
          cardId: "core-004",
          grant: { kind: "cosmetic", cosmeticId: "not-in-the-registry", cosmeticRarity: "Common" },
        },
        0,
      ),
    ).toBe("New cosmetic: not-in-the-registry");
  });

  it("R711000 a cosmetic slot names its Chinese name for a Chinese reader", async () => {
    vi.useFakeTimers();
    await setLocale("zh-CN");
    const [, , cosmetic] = openedPack().slots;
    expect(slotOutcome(cosmetic!, 0)).toBe("新外观：赌徒加里全画");
    expect(
      slotOutcome(
        {
          rarity: "Common",
          cardId: "core-004",
          grant: { kind: "cosmetic", cosmeticId: "not-in-the-registry", cosmeticRarity: "Common" },
        },
        0,
      ),
    ).toBe("新外观：not-in-the-registry");
    const opened = openedPack();
    torn({ opened });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent("新外观：赌徒加里全画");
  });

  it("R1953000 a spent duplicate says the points the server gave each bar", () => {
    const bars = openedPack().slots[3]!;
    expect(slotOutcome(bars, 4)).toBe(SPENT);
    expect(slotOutcome(bars, 10)).toBe("Duplicate: +10 card token bar, +10 cosmetic token bar");
  });

  it("an opening moves the panel to the server's counters and count", () => {
    const info = packsInfo();
    const after = withOpening(info, openedPack());
    expect(after.pity).toEqual({ epic: 0, legendary: 14, mythic: 0 });
    expect(after.unopened).toEqual([
      { pack: GLOBAL_PACK_NAME, count: 1 },
      { pack: "Core", count: 1 },
    ]);
    expect(after.odds).toEqual(info.odds);
    expect(info.pity, "the response it was given is not changed").toEqual({ epic: 7, legendary: 13, mythic: 21 });

    const last = withOpening(after, { ...openedPack(), unopened: 0 });
    expect(last.unopened).toEqual([{ pack: GLOBAL_PACK_NAME, count: 1 }]);
  });

  it("a reveal's effects grow with its rarity", () => {
    const at = { kind: "testid", testid: "pack-slot-0" };
    expect(revealCues("Common", "pack-slot-0", 1)).toEqual([]);

    const rare = revealCues("Rare", "pack-slot-0", 1);
    expect(rare).toEqual([
      {
        kind: "burst",
        preset: "sparkle",
        at,
        delayMs: PACK_RARE_BURST_DELAY_MS,
        count: PACK_BURSTS.Rare.count,
        spread: "area",
        power: PACK_BURSTS.Rare.power,
      },
    ]);
    const epic = revealCues("Epic", "pack-slot-0", 1);
    expect(epic.map((cue) => cue.kind === "burst" && cue.preset)).toEqual(["arcane"]);

    const legendary = revealCues("Legendary", "pack-slot-0", 1);
    expect(legendary.map((cue) => cue.kind)).toEqual(["rays", "burst"]);
    expect(legendary[0]).toMatchObject({ kind: "rays", tone: "legendary", at });
    expect(legendary[1]).toMatchObject({ kind: "burst", preset: "gold" });
    const mythic = revealCues("Mythic", "pack-slot-0", 1);
    expect(mythic[0]).toMatchObject({ kind: "rays", tone: "mythic" });
    expect(mythic[1]).toMatchObject({ kind: "burst", preset: "prismatic" });

    const counts = [rare, epic, legendary, mythic].map((cues) => {
      const burst = cues.find((cue) => cue.kind === "burst");
      return burst?.kind === "burst" ? burst.count : 0;
    });
    expect(counts).toEqual([PACK_BURSTS.Rare.count, PACK_BURSTS.Epic.count, PACK_BURSTS.Legendary.count, PACK_BURSTS.Mythic.count]);
    expect([...counts].sort((a, b) => a - b)).toEqual(counts);

    const half = revealCues("Epic", "pack-slot-0", 0.5)[0];
    expect(half?.kind === "burst" ? half.count : 0, "the count follows the intensity").toBe(PACK_BURSTS.Epic.count / 2);
  });

  it("each rarity plays its stinger", () => {
    for (const rarity of ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const) playStinger(rarity);
    expect(engine.playSfx.mock.calls).toEqual([
      ["sting"],
      ["sting", { tier: "rare" }],
      ["sting", { tier: "epic" }],
      ["entrance"],
      ["entrance", { mythic: true }],
    ]);
  });

  it("R3349000 grants reveal rarest last, ties keeping their order", () => {
    const items = [
      { cosmeticId: "table-wood", cardId: null as string | null, rarity: "Common" as const },
      { cosmeticId: "version-alt-full-art", cardId: "core-004", rarity: "Legendary" as const },
      { cosmeticId: "version-alt-art", cardId: "core-004", rarity: "Rare" as const },
      { cosmeticId: "version-sketch", cardId: "core-004", rarity: "Rare" as const },
    ];
    expect(orderGrantsRarestLast(items).map((item) => item.cosmeticId)).toEqual([
      "table-wood",
      "version-alt-art",
      "version-sketch",
      "version-alt-full-art",
    ]);
    expect(
      items.map((item) => item.cosmeticId),
      "the order given is not changed",
    ).toEqual(["table-wood", "version-alt-full-art", "version-alt-art", "version-sketch"]);
  });

  it("R3349000 each rarity takes its treatment, and a chase takes the screen from Legendary up", () => {
    expect(treatmentOf("Common", false)).toBe("panel");
    expect(treatmentOf("Rare", false)).toBe("panel");
    expect(treatmentOf("Epic", false)).toBe("panel");
    expect(treatmentOf("Legendary", false)).toBe("grow");
    expect(treatmentOf("Mythic", false)).toBe("takeover");
    expect(treatmentOf("Epic", true)).toBe("panel");
    expect(treatmentOf("Legendary", true)).toBe("takeover");
    expect(treatmentOf("Mythic", true)).toBe("takeover");
  });

  it("R3349000 a Legendary flare is its reveal's rays and rising burst", () => {
    const at = { kind: "testid", testid: "pack-slot-0" };
    const flare = legendaryFlareCues("pack-slot-0", 1);
    expect(flare.map((cue) => cue.kind)).toEqual(["rays", "burst"]);
    expect(flare[0]).toMatchObject({ kind: "rays", tone: "legendary", at });
    expect(flare[1]).toMatchObject({ kind: "burst", preset: "gold" });
  });

  it("every pack that opens has a burst entry", () => {
    const ids = [...shopPacks(), COSMETIC_PACK, DUNGEON_ENEMY_PACK, DUNGEON_BOSS_PACK, DUNGEON_RANDOM_PACK, DUNGEON_FILTER_PACK];
    expect(new Set(ids).size, "one entry per id, no doubles").toBe(ids.length);
    expect([...burstPacks()].sort()).toEqual([...ids].sort());
    for (const pack of ids) {
      expect(PACK_BURST_BY_PACK[pack], `${pack} has a burst`).toBeDefined();
      expect(packBurstCues(pack, "pack-object", 1, PACK_TEAR_MS).length, pack).toBeGreaterThan(0);
    }
    expect(packBurstCues("no-such-pack", "pack-object", 1, PACK_TEAR_MS), "an unknown pack bursts nothing").toEqual([]);
  });

  it("R10190000 a pack's burst throws its set's look past the pack's edges", () => {
    for (const pack of burstPacks()) {
      const expected = PACK_BURST_BY_PACK[pack]!;
      const cues = packBurstCues(pack, "pack-object", 1, PACK_TEAR_MS);
      expect(cues, pack).toHaveLength(expected.throws.length);
      let count = 0;
      for (const [index, cue] of cues.entries()) {
        expect(cue.kind, pack).toBe("burst");
        if (cue.kind !== "burst") continue;
        expect(cue.at, `${pack} bursts from the part that swells`).toEqual({ kind: "testid", testid: "pack-object-wrap" });
        expect(cue.spread, `${pack} is thrown outward from the edge`).toBe("ring");
        expect(cue.delayMs, pack).toBe(packBurstDelayMs(PACK_TEAR_MS));
        const spec = PARTICLE_PRESETS[cue.preset];
        expect(spec.speed[1] * cue.power, `${pack}: every preset flies at one speed`).toBeCloseTo(PACK_BURST_SPEED);
        expect(spec.size[1] * (cue.scale ?? 1), `${pack}: and is large enough to see`).toBeGreaterThanOrEqual(PACK_BURST_SIZE_PX - 1e-9);
        expect(cue.count, pack).toBe(expected.throws[index]!.count);
        expect(cue.colors, pack).toEqual(expected.throws[index]!.colors);
        count += cue.count;
      }
      expect(count * FX_INTENSITY_SCALE.high, `${pack}'s burst fits a phone's particle cap whole`).toBeLessThanOrEqual(FX_PARTICLE_CAP_MOBILE);
    }
    const half = packBurstCues("Core", "pack-object", 0.5, PACK_TEAR_MS);
    expect(half[0]?.kind === "burst" ? half[0].count : 0, "the count follows the intensity").toBe(
      Math.round(PACK_BURST_BY_PACK["Core"]!.throws[0]!.count * 0.5),
    );
  });

  it("R10190000 every burst clears the swollen pack while its particles still fly", () => {
    const pack = { x: 440, y: 20, width: 400, height: 560 };
    for (const id of burstPacks()) {
      const particles = createParticleSystem({ capacity: FX_PARTICLE_CAP_MOBILE, rng: createRng(1) });
      let thrown = 0;
      for (const cue of packBurstCues(id, "pack-object", 1, PACK_TEAR_MS)) {
        if (cue.kind !== "burst") continue;
        thrown += particles.emit(cue.preset, 0, 0, { count: cue.count, spread: cue.spread, box: pack, power: cue.power });
      }
      for (let ms = 0; ms < 160; ms += 16) particles.step(16);
      const past = particles
        .inspect()
        .filter(({ x, y }) => x < pack.x || x > pack.x + pack.width || y < pack.y || y > pack.y + pack.height);
      expect(past.length, `${id}: most of its burst is past the edges`).toBeGreaterThan(thrown / 2);
    }
  });

  it("R10190000 a burst waits for the pack to swell, and is out by the time the last card lands", () => {
    const swiped = PACK_TEAR_MS * (1 - PACK_TEAR_COMMIT_FRACTION);
    for (const tearMs of [PACK_TEAR_MS, swiped]) {
      const delayMs = packBurstDelayMs(tearMs);
      expect(delayMs, "after the commit").toBeGreaterThan(0);
      expect(delayMs, "while the pack is still there").toBeLessThan(tearMs);
      expect(delayMs + FX_MAX_PARTICLE_LIFE_MS).toBeLessThanOrEqual(tearMs + PACK_DEAL_MS);
    }
    expect(packBurstDelayMs(0), "never before the commit").toBe(0);
  });

  it("R5572000 only a Legendary or Mythic best plays its rays at the scene", () => {
    const at = { kind: "testid", testid: "pack-scene" };
    expect(bestRaysCues("Common", "pack-scene")).toEqual([]);
    expect(bestRaysCues("Rare", "pack-scene")).toEqual([]);
    expect(bestRaysCues("Epic", "pack-scene")).toEqual([]);
    for (const [best, tone] of [
      ["Legendary", "legendary"],
      ["Mythic", "mythic"],
    ] as const) {
      const cues = bestRaysCues(best, "pack-scene");
      expect(cues, best).toHaveLength(1);
      expect(cues[0], best).toMatchObject({ kind: "rays", tone, at, delayMs: 0 });
    }
  });

  function atRarity(rarity: PrintedRarity): OpenedPackResponse {
    const fixture = openedPack();
    return {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, rarity, grant: { kind: "card" } as const })),
    };
  }

  it("R5570000 haul entries sort rarest first, pack order within a rarity", () => {
    const batch = [atRarity("Epic"), atRarity("Mythic"), atRarity("Epic")];
    const before = batch.map((opening) => opening.slots.map((slot) => slot.rarity));
    const entries = haulEntries(batch);
    expect(entries).toHaveLength(3 * PACK_SLOTS);
    expect(entries.map((entry) => [entry.openingIndex, entry.slotIndex])).toEqual([
      [1, 0],
      [1, 1],
      [1, 2],
      [1, 3],
      [1, 4],
      [0, 0],
      [0, 1],
      [0, 2],
      [0, 3],
      [0, 4],
      [2, 0],
      [2, 1],
      [2, 2],
      [2, 3],
      [2, 4],
    ]);
    expect(entries[0]?.slot.rarity).toBe("Mythic");
    expect(
      batch.map((opening) => opening.slots.map((slot) => slot.rarity)),
      "the openings given are not changed",
    ).toEqual(before);
    expect(haulEntries([])).toEqual([]);
  });

  it("R5570000 the haul's stagger is one named constant", () => {
    expect(PACK_HAUL_STAGGER_MS).toBe(60);
    expect(PACK_HAUL_STAGGER_FACES).toBe(15);
  });

  it("R5570000 the tally counts rarities and grant kinds", () => {
    const tally = haulTally([openedPack()]);
    expect(tally.rarities).toEqual({ Common: 2, Rare: 1, Epic: 1, Legendary: 0, Mythic: 1 });
    expect(tally.newCards, "the three card grants").toBe(3);
    expect(tally.newCosmetics, "the cosmetic grant").toBe(1);
    expect(haulTally([openedPack(), atRarity("Legendary")]).rarities.Legendary).toBe(PACK_SLOTS);
  });
  it("R5569000 each sealed back's rim glow in packs.css is its PACK_SLOT_GLOW_*_PX", () => {
    const css = readFileSync(resolve(import.meta.dirname, "packs.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const glows: [string, number][] = [
      ["Rare", PACK_SLOT_GLOW_RARE_PX],
      ["Epic", PACK_SLOT_GLOW_EPIC_PX],
      ["Legendary", PACK_SLOT_GLOW_LEGENDARY_PX],
      ["Mythic", PACK_SLOT_GLOW_MYTHIC_PX],
    ];
    for (const [rarity, px] of glows) {
      expect(css, rarity).toMatch(new RegExp(`\\.pack-slot__back\\[data-glow="${rarity}"\\]\\s*\\{[^}]*box-shadow:\\s*0 0 ${String(px)}px`));
    }
    expect(css).toMatch(
      new RegExp(`\\.pack-slot__back\\[data-glow="Mythic"\\]::after\\s*\\{[^}]*box-shadow:\\s*0 0 ${String(PACK_SLOT_GLOW_MYTHIC_PX)}px`),
    );
  });
});

function props(over: Partial<PackSceneProps> = {}): PackSceneProps {
  return {
    pack: "Core",
    opened: null,
    busy: false,
    error: null,
    left: 0,
    batch: [],
    onTear: vi.fn(),
    onNext: vi.fn(),
    onClose: vi.fn(),
    ...over,
  };
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function setPackWidth(width = 100): void {
  screen.getByTestId(T.object).getBoundingClientRect = () => ({ left: 0, top: 0, width, height: width * 1.4 }) as DOMRect;
}

function dragTear(progress: number, release = true): void {
  const width = 100;
  setPackWidth(width);
  const tear = screen.getByTestId(T.tear);
  const pack = screen.getByTestId(T.pack);
  fireEvent.pointerDown(tear, { clientX: 0, pointerId: 1 });
  fireEvent.pointerMove(pack, { clientX: width * progress, pointerId: 1 });
  if (release) fireEvent.pointerUp(pack, { clientX: width * progress, pointerId: 1 });
}

/** R10189000: places the pack by a tap and tears it by hand as it rests, so a real-clock test waits no rest out. */
function placeAndTear(): void {
  fireEvent.click(screen.getByTestId(T.pack));
  dragTear(PACK_TEAR_COMMIT_FRACTION);
}

/** R10189000: a finish button's press, and the dissolve it waits for. */
function finish(testid: string): void {
  const faked = vi.isFakeTimers();
  if (!faked) vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  fireEvent.click(screen.getByTestId(testid));
  advance(PACK_DISSOLVE_MS);
  if (!faked) vi.useRealTimers();
}

const nonTearCalls = (): unknown[][] => engine.playSfx.mock.calls.filter(([id]) => id !== "tapParchment");

function torn(over: Partial<PackSceneProps> = {}): PackSceneProps {
  const given = props({ opened: openedPack(), ...over });
  render(<PackScene {...given} />);
  advance(PACK_TEAR_MS);
  const takeover = screen.queryByTestId(T.takeover);
  if (takeover !== null) fireEvent.click(takeover);
  // R10189000: the cards land before the bars or a flare play over them.
  advance(PACK_DEAL_MS);
  return given;
}

const revealed = (index: number): boolean =>
  screen.queryByTestId(T.outcome(index)) !== null || screen.queryByTestId(T.stamp(index)) !== null;

/** R5572000: one opening whose every slot rolled `rarity`, so it is also the pack's best. */
function singleRarity(rarity: PrintedRarity): OpenedPackResponse {
  const fixture = openedPack();
  return {
    ...fixture,
    slots: fixture.slots.map((slot) => ({ ...slot, rarity, grant: { kind: "card" } as const })),
  };
}

/** R5572000: every rays cue the scene's director has been asked to play so far. */
function playedRays(): FxRaysCue[] {
  return playSpy.mock.calls
    .flatMap((call: unknown[]) => call[0] as FxCue[])
    .filter((cue): cue is FxRaysCue => cue.kind === "rays");
}

function readSheet(name: string): string {
  for (const candidate of [`src/packs/${name}`, `apps/web/src/packs/${name}`]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  }
  throw new Error(`${name} not found from ${process.cwd()}`);
}

describe("#1308 the pack-opening scene", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  it("R5568000 a drag commits once at sixty percent and a short release spends nothing", () => {
    const given = props({ error: NO_PACK });
    const { rerender } = render(<PackScene {...given} />);
    const pack = screen.getByTestId(T.pack);
    expect(pack).toHaveAttribute("data-state", "sealed");
    expect(pack).toHaveTextContent("Swipe or tap to open");

    dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP);
    expect(given.onTear, "a short drag spends nothing").not.toHaveBeenCalled();
    expect(pack).toHaveAttribute("data-state", "sealed");

    dragTear(PACK_TEAR_COMMIT_FRACTION);
    expect(given.onTear).toHaveBeenCalledTimes(1);
    rerender(<PackScene {...given} error={null} busy />);
    fireEvent.click(pack, { detail: 1 });
    expect(given.onTear, "the drag's synthetic click is a second spend answered with nothing").toHaveBeenCalledTimes(1);
    expect(pack).toHaveAttribute("data-state", "tearing");
    expect(screen.queryByTestId(T.slots)).toBeNull();
  });

  it("R5568000 a short drag spends nothing and a later tap with jitter still opens", () => {
    const given = props({ error: NO_PACK });
    render(<PackScene {...given} />);
    const pack = screen.getByTestId(T.pack);

    dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP);
    expect(given.onTear, "a short drag spends nothing").not.toHaveBeenCalled();
    fireEvent.click(pack, { detail: 1 });
    expect(given.onTear, "the short drag's synthetic click is suppressed").not.toHaveBeenCalled();

    // A later tap whose pointer jitters a pixel still opens through its click.
    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 2 });
    fireEvent.pointerMove(pack, { clientX: 1, pointerId: 2 });
    fireEvent.pointerUp(pack, { clientX: 1, pointerId: 2 });
    fireEvent.click(pack, { detail: 1 });
    expect(given.onTear).toHaveBeenCalledTimes(1);
    expect(pack).toHaveAttribute("data-state", "tearing");
  });

  it("R5568000 a touch short drag with no click leaves the next body tap unblocked", () => {
    const given = props({ error: NO_PACK });
    render(<PackScene {...given} />);
    const pack = screen.getByTestId(T.pack);

    // The touch order: a short strip drag fires no click, so nothing consumes the suppression yet.
    dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP);
    expect(given.onTear, "a short drag spends nothing").not.toHaveBeenCalled();

    // The next tap lands on the object body, not the tear strip, and opens the pack.
    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.object), { clientX: 50, pointerId: 2 });
    fireEvent.pointerUp(screen.getByTestId(T.pack), { clientX: 50, pointerId: 2 });
    fireEvent.click(screen.getByTestId(T.pack), { detail: 1 });
    expect(given.onTear).toHaveBeenCalledTimes(1);
    expect(pack).toHaveAttribute("data-state", "tearing");
  });

  it("R5568000 a pointermove arriving after Reveal all answered keeps the grid", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 1 });
    fireEvent.pointerMove(screen.getByTestId(T.pack), { clientX: 20, pointerId: 1 });
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(given.onTear).toHaveBeenCalledTimes(1);

    rerender(<PackScene {...given} busy />);
    fireEvent.pointerMove(screen.getByTestId(T.pack), { clientX: 30, pointerId: 1 });
    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
  });

  it("R5568000 a release arriving after Reveal all keeps the answer face-up", () => {
    // #5675 (docs/implicit-states.md §24, I10): the stale drag's end must leave `skipped` alone.
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 1 });
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(given.onTear).toHaveBeenCalledTimes(1);

    rerender(<PackScene {...given} busy />);
    fireEvent.pointerUp(screen.getByTestId(T.pack), { clientX: 0, pointerId: 1 });
    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
  });

  it("R5568000 a pointercancel arriving after Reveal all keeps the answer face-up", () => {
    // #5675 (docs/implicit-states.md §24, I10): the stale drag's end must leave `skipped` alone.
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 1 });
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(given.onTear).toHaveBeenCalledTimes(1);

    rerender(<PackScene {...given} busy />);
    fireEvent.pointerCancel(screen.getByTestId(T.pack), { clientX: 0, pointerId: 1 });
    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
  });

  it("R5568000 click, Enter and Space keep the canned tear", async () => {
    vi.useRealTimers();
    const activate = async (input: "click" | "{Enter}" | " "): Promise<void> => {
      const given = props({ error: NO_PACK });
      const { rerender } = render(<PackScene {...given} />);
      const pack = screen.getByTestId(T.pack);
      if (input === "click") {
        fireEvent.click(pack);
      } else {
        pack.focus();
        const user = userEvent.setup();
        await user.keyboard(input);
      }
      expect(given.onTear, input).toHaveBeenCalledTimes(1);
      rerender(<PackScene {...given} error={null} busy />);
      expect(pack, input).toHaveAttribute("data-state", "tearing");
      cleanup();
    };

    await activate("click");
    await activate("{Enter}");
    await activate(" ");
  });

  it("R5568000 a completed tear waits for a late answer and a refusal reseals", () => {
    setFxSettings({ bigMoments: "off" });
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    placeAndTear();
    advance(PACK_TEAR_MS * (1 - PACK_TEAR_COMMIT_FRACTION));
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "waiting");
    expect(screen.queryByTestId(T.slots)).toBeNull();

    rerender(<PackScene {...given} opened={openedPack()} />);
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();

    cleanup();
    const refused = props();
    const next = render(<PackScene {...refused} />);
    placeAndTear();
    next.rerender(<PackScene {...refused} error={NO_PACK} />);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.object).style.getPropertyValue("--tear-progress")).toBe("0");
  });

  it("R5568000 drag progress emits bounded tear grains and tick/commit haptics", () => {
    const vibrate = vi.fn(() => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    try {
      render(<PackScene {...props({ error: NO_PACK })} />);
      setPackWidth();
      const tear = screen.getByTestId(T.tear);
      const pack = screen.getByTestId(T.pack);
      fireEvent.pointerDown(tear, { clientX: 0, pointerId: 1 });
      for (const clientX of [10, 20, 30]) fireEvent.pointerMove(pack, { clientX, pointerId: 1 });
      advance(HAPTIC_MIN_GAP_MS);
      fireEvent.pointerMove(pack, { clientX: PACK_TEAR_COMMIT_FRACTION * 100, pointerId: 1 });

      const grains = engine.playSfx.mock.calls.filter(([id]) => id === "tapParchment");
      expect(grains.length).toBeGreaterThan(1);
      expect(grains.length).toBeLessThanOrEqual(Math.round(1 / PACK_TEAR_FEEDBACK_STEP) + 1);
      expect(grains.at(-1)).toEqual(["tapParchment", { variation: 1 }, PACK_TEAR_MS * (1 - PACK_TEAR_COMMIT_FRACTION)]);
      expect(vibrate.mock.calls).toEqual([[[...HAPTIC_PATTERNS.packTearTick]], [[...HAPTIC_PATTERNS.packTearCommit]]]);
    } finally {
      Reflect.deleteProperty(navigator, "vibrate");
      resetSharedHapticsForTests();
    }
  });

  it("the sealed pack waits for the server: busy, it says so and cannot be torn again", () => {
    const given = props({ busy: true });
    render(<PackScene {...given} />);
    const pack = screen.getByTestId(T.pack);
    expect(pack).toBeDisabled();
    expect(pack).toHaveAttribute("data-state", "sealed");
    expect(pack).toHaveTextContent("Opening…");
    expect(screen.getByTestId(T.close)).toBeDisabled();
    expect(screen.getByTestId(T.skipAll)).toBeDisabled();
  });

  it("the best rarity tints the pack's glow before the reveal", () => {
    render(<PackScene {...props({ opened: openedPack() })} />);
    const pack = screen.getByTestId(T.pack);
    expect(pack).toHaveAttribute("data-state", "tearing");
    expect(pack).toHaveAttribute("data-best", "Mythic");
    expect(screen.queryByTestId(T.slots)).toBeNull();

    advance(PACK_TEAR_MS);
    fireEvent.click(screen.getByTestId(T.takeover));
    expect(screen.queryByTestId(T.pack)).toBeNull();
    for (let index = 0; index < 5; index += 1) {
      expect(screen.getByTestId(T.slot(index))).toHaveAttribute("data-revealed", "false");
      expect(screen.getByTestId(T.flip(index))).toBeInTheDocument();
    }
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-rarity", "Mythic");
  });

  it("R5572000 the backdrop stays neutral after the answer while the seam and the pack carry the best rarity", () => {
    for (const rarity of ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const) {
      const { rerender } = render(<PackScene {...props()} />);
      expect(screen.getByTestId(T.scene), `${rarity} before the answer`).not.toHaveAttribute("data-best");
      expect(screen.getByTestId(T.object), `${rarity} seam before the answer`).not.toHaveAttribute("data-best");
      expect(screen.getByTestId(T.pack), `${rarity} pack before the answer`).not.toHaveAttribute("data-best");

      fireEvent.click(screen.getByTestId(T.pack));
      rerender(<PackScene {...props({ opened: singleRarity(rarity) })} />);
      advance(PACK_ALTAR_REST_MS);
      expect(screen.getByTestId(T.scene), `${rarity} backdrop after the answer`).not.toHaveAttribute("data-best");
      expect(screen.getByTestId(T.pack), `${rarity} pack after the answer`).toHaveAttribute("data-best", rarity);
      expect(screen.getByTestId(T.object), `${rarity} seam after the answer`).toHaveAttribute("data-best", rarity);
      cleanup();
    }
  });

  it("R5572000 no stylesheet tints the scene, its wall or its dimming by rarity", () => {
    // jsdom applies none of these sheets, so their text is what says no rarity reaches the backdrop.
    const packs = readSheet("packs.css");
    const altar = readSheet("altar.css");
    for (const sheet of [packs, altar]) {
      expect(sheet).not.toContain("--pack-tint");
      expect(sheet).not.toContain(".pack-scene[data-best");
    }
    expect(packs).toMatch(/\n\.pack-scene \{[^}]*background: color-mix\(in srgb, var\(--pal-wood-950\) 92%, transparent\);/);
    expect(altar).toMatch(/\n\.pack-room__stone \{\s*fill: var\(--pal-wood-900\);\s*\}/);
    expect(altar).toMatch(/\n\.pack-room__dim \{[^}]*background: var\(--pal-wood-950\);/);
  });

  it("R5572000 only a Legendary or Mythic pack plays its rays through the director", () => {
    // An ambient layer, not a set-piece beat: `bigMoments` off does not gate it.
    setFxSettings({ bigMoments: "off" });
    for (const rarity of ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const) {
      playSpy.mockClear();
      render(<PackScene {...props({ opened: singleRarity(rarity) })} />);
      expect(playedRays(), `${rarity} before the tear`).toEqual([]);
      advance(PACK_TEAR_MS);

      const atScene = playedRays().filter((cue) => cue.at.kind === "testid" && cue.at.testid === T.scene);
      if (rarity === "Legendary" || rarity === "Mythic") {
        expect(atScene.map((cue) => cue.tone), `${rarity} rays`).toEqual([rarity.toLowerCase()]);
        advance(PACK_TEAR_MS);
        expect(
          playedRays().filter((cue) => cue.at.kind === "testid" && cue.at.testid === T.scene),
          `${rarity} plays once`,
        ).toHaveLength(1);
      } else {
        expect(playedRays(), `${rarity} plays no rays`).toEqual([]);
      }
      cleanup();
    }
  });

  it("R5572000 no rays at intensity off", () => {
    setFxSettings({ intensity: "off" });
    render(<PackScene {...props({ opened: singleRarity("Mythic") })} />);
    expect(screen.getByTestId(T.object), "the seam glows during the tear").toHaveAttribute("data-best", "Mythic");
    expect(screen.getByTestId(T.scene), "the backdrop stays neutral").not.toHaveAttribute("data-best");
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.scene), "the backdrop stays neutral").not.toHaveAttribute("data-best");
    expect(playSpy, "no cue at intensity off").not.toHaveBeenCalled();
  });

  it("R5572000 reduced motion keeps the backdrop neutral with no rays", () => {
    writeSettings({ reduceMotion: true });
    render(<PackScene {...props({ opened: singleRarity("Mythic") })} />);
    expect(screen.getByTestId(T.scene), "the backdrop stays neutral").not.toHaveAttribute("data-best");
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(playSpy, "no cue under reduced motion").not.toHaveBeenCalled();
  });

  it("R5627000 a pack skipped sealed to the haul is never torn: no tear grains, no buzz, no rays", () => {
    const vibrate = vi.fn(() => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    try {
      // The best pull of the skipped pack is Legendary or Mythic: the rays the tear would have fanned.
      for (const rarity of ["Legendary", "Mythic"] as const) {
        // Next pack remounts the scene, so a sealed pack Skip to haul is pressed on starts with `skipped` false.
        const shown = singleRarity(rarity);
        const batch = [singleRarity("Common"), shown, singleRarity("Rare")];
        const given = props({ batch, left: 1 });
        const { rerender } = render(<PackScene {...given} />);
        playSpy.mockClear();
        engine.playSfx.mockClear();
        vibrate.mockClear();

        fireEvent.click(screen.getByTestId(T.skipHaul));
        expect(given.onTear, `${rarity} takes the queued opening`).toHaveBeenCalledTimes(1);
        // The panel's `tear` hands the queued opening over at once.
        rerender(<PackScene {...given} opened={shown} />);
        advance(PACK_TEAR_MS * 2);

        expect(screen.getByTestId(T.haul), `${rarity} lands on the haul`).toBeInTheDocument();
        expect(screen.queryByTestId(T.slots), `${rarity} shows no slots`).toBeNull();
        expect(
          engine.playSfx.mock.calls.filter(([id]) => id === "tapParchment"),
          `${rarity} plays no tear grain`,
        ).toEqual([]);
        expect(vibrate, `${rarity} buzzes no tear commit`).not.toHaveBeenCalledWith([...HAPTIC_PATTERNS.packTearCommit]);
        expect(playedRays(), `${rarity} plays no rays`).toEqual([]);
        cleanup();
      }
    } finally {
      Reflect.deleteProperty(navigator, "vibrate");
      resetSharedHapticsForTests();
    }
  });

  /** The scene on the haul of `packs` openings of the fixture, with each face's `--haul-index` in order. */
  function haulOf(packs: number): { haul: HTMLElement; delays: number[] } {
    const batch = Array.from({ length: packs }, () => openedPack());
    render(<PackScene {...props({ opened: batch[0]!, batch })} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    const haul = screen.getByTestId(T.haul);
    const delays = Array.from(haul.querySelectorAll<HTMLElement>(".pack-haul__face"), (face) =>
      Number(face.style.getPropertyValue("--haul-index")),
    );
    return { haul, delays };
  }

  const oneAtATime = Array.from({ length: PACK_HAUL_STAGGER_FACES }, (_, index) => index);

  it("R5570000 a haul of 100 packs deals in within the ceiling", () => {
    const { delays } = haulOf(100);
    expect(delays).toHaveLength(100 * PACK_SLOTS);
    expect(Math.max(...delays)).toBe(PACK_HAUL_STAGGER_FACES - 1);
    expect(delays.slice(0, PACK_HAUL_STAGGER_FACES)).toEqual(oneAtATime);
  });

  it("R5570000 a haul of three packs deals in one face at a time", () => {
    expect(haulOf(3).delays).toEqual(oneAtATime);
  });

  it("R5570000 the tally and the best pull's line come before the first face", () => {
    const { haul } = haulOf(2);
    const [tally, line, first] = Array.from(haul.children);
    expect(tally).toBe(screen.getByTestId(T.haulTally));
    expect(tally?.textContent).toBe("Common 4 · Rare 2 · Epic 2 · Legendary 0 · Mythic 2 · New cards: 6 · New cosmetics: 2");
    expect(line?.textContent).toBe("New card");
    expect(first).toBe(screen.getByTestId(T.haulSlot(0)));
  });

  function flipSlot(opened: OpenedPackResponse, index: number): void {
    const back = screen.getByTestId(T.flip(index));
    const holdMs = holdMsFor(opened.slots[index]!.rarity);
    if (holdMs === null) {
      fireEvent.click(back);
      // R10191000: a hand-turned Rare cools over its turn before its stamp, line or roll lands.
      if (opened.slots[index]!.rarity === "Rare") advance(PACK_RARE_TURN_MS);
    } else {
      fireEvent.pointerDown(back);
      advance(holdMs);
    }
  }

  it("R3349000 a Legendary pull flares before it flips", () => {
    const fixture = openedPack();
    const [first, second, third, fourth, fifth] = fixture.slots;
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: [
        { ...first!, rarity: "Epic" },
        { ...second!, rarity: "Legendary" },
        { ...third!, grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler-animated", cosmeticRarity: "Legendary" } },
        fourth!,
        fifth!,
      ],
    };
    torn({ opened });
    const flared = screen.getByTestId(T.slot(1));
    expect(flared).toHaveAttribute("data-flare", "true");
    expect(flared, "the flaring tile stays sealed").toHaveAttribute("data-revealed", "false");
    expect(screen.getByTestId(T.slot(0)), "an Epic pull does not flare").not.toHaveAttribute("data-flare");
    expect(screen.getByTestId(T.slot(2)), "a Legendary roll on a Common card has its own reveal, not the card's flare").not.toHaveAttribute(
      "data-flare",
    );

    flipSlot(opened, 1);
    expect(screen.getByTestId(T.stamp(1))).toHaveTextContent("NEW");
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-revealed", "true");
    expect(screen.getByTestId(T.slot(1))).not.toHaveAttribute("data-flare");
  });

  it("R5569000 each face-down back carries its rarity's glow, Common none", () => {
    const opened = openedPack();
    torn({ opened });
    for (const [index, slot] of opened.slots.entries()) {
      const back = screen.getByTestId(T.flip(index));
      if (slot.rarity === "Common") {
        expect(back, `slot ${String(index)}`).not.toHaveAttribute("data-glow");
      } else {
        expect(back, `slot ${String(index)}`).toHaveAttribute("data-glow", slot.rarity);
      }
    }
    // The glow reads the slot's card rarity, never its cosmetic roll.
    expect(screen.getByTestId(T.flip(2))).not.toHaveAttribute("data-glow");
  });

  it("R5569000 hovering a sealed Legendary back hums once per visit", () => {
    torn({ opened: singleRarity("Legendary") });
    const back = screen.getByTestId(T.flip(0));
    const hums = (): unknown[][] => engine.playSfx.mock.calls.filter(([id]) => id === "packHum");
    fireEvent.pointerEnter(back);
    expect(engine.playSfx).toHaveBeenCalledWith("packHum");
    expect(hums()).toHaveLength(1);
    fireEvent.pointerEnter(back);
    expect(hums(), "still inside: no replay").toHaveLength(1);
    fireEvent.pointerLeave(back);
    advance(SFX.packHum.durationMs);
    expect(hums(), "silence after the pointer leaves").toHaveLength(1);
    fireEvent.pointerEnter(back);
    expect(hums(), "re-entry replays").toHaveLength(2);
    fireEvent.pointerLeave(back);
    fireEvent.focus(back);
    expect(hums(), "focus hums too").toHaveLength(3);
    fireEvent.blur(back);
    fireEvent.focus(back);
    expect(hums(), "blur frees a refocus to replay").toHaveLength(4);
  });

  it("R5569000 a Rare back plays no hum", () => {
    torn({ opened: singleRarity("Rare") });
    const back = screen.getByTestId(T.flip(0));
    fireEvent.pointerEnter(back);
    fireEvent.pointerLeave(back);
    fireEvent.focus(back);
    fireEvent.blur(back);
    expect(engine.playSfx.mock.calls.filter(([id]) => id === "packHum")).toHaveLength(0);
  });

  it("R5569000 the flip buttons' names include the localized rarity", async () => {
    const given = props({ opened: openedPack() });
    const { rerender } = render(<PackScene {...given} />);
    advance(PACK_TEAR_MS);
    fireEvent.click(screen.getByTestId(T.takeover));
    expect(screen.getByTestId(T.flip(1))).toHaveAccessibleName("Hold to reveal Epic card 2");
    expect(screen.getByTestId(T.flip(4))).toHaveAccessibleName("Reveal Common card 5");
    await setLocale("zh-CN");
    rerender(<PackScene {...given} />);
    expect(screen.getByTestId(T.flip(1))).toHaveAccessibleName("按住以翻开史诗第 2 张卡");
    expect(screen.getByTestId(T.flip(4))).toHaveAccessibleName("翻开普通第 5 张卡");
  });

  function rolling(cosmeticId: string, cosmeticRarity: "Rare" | "Epic" | "Legendary" | "Mythic"): OpenedPackResponse {
    const fixture = openedPack();
    return {
      ...fixture,
      slots: fixture.slots.map((slot, index) => (index === 2 ? { ...slot, grant: { kind: "cosmetic", cosmeticId, cosmeticRarity } } : slot)),
    };
  }

  it("R3349000 a duplicate's roll reveals the card wearing its new level when its slot flips", () => {
    const opened = rolling("full-art-gary-the-gambler", "Epic");
    torn({ opened });
    expect(screen.queryByTestId(grantTestid.scene), "nothing plays before the slot is opened").toBeNull();

    flipSlot(opened, 2);
    // Rare and Epic play on the panel: the card in its previous look first, the new level named beneath it.
    const scene = screen.getByTestId(grantTestid.scene);
    expect(scene).toHaveAttribute("data-treatment", "panel");
    expect(screen.getByTestId(grantTestid.before(0))).toBeInTheDocument();
    expect(screen.getByTestId(grantTestid.name(0))).toHaveTextContent(`${GARY} · Epic`);
    fireEvent.click(scene);
    expect(screen.getByTestId(grantTestid.after(0))).toBeInTheDocument();
    expect(screen.getByTestId(grantTestid.name(0))).toHaveTextContent(`${GARY} · Epic`);

    fireEvent.click(scene);
    expect(screen.queryByTestId(grantTestid.scene)).toBeNull();
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent(`New cosmetic: ${GARY}`);
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-revealed", "false");
  });

  it("R3349000 a roll takes its level's own rarity's treatment, not its card's", () => {
    const treatments: [string, "Legendary" | "Mythic", string][] = [
      ["full-art-gary-the-gambler-animated", "Legendary", "grow"],
      ["full-art-gary-the-gambler-signed", "Mythic", "takeover"],
    ];
    for (const [cosmeticId, rarity, treatment] of treatments) {
      const opened = rolling(cosmeticId, rarity);
      torn({ opened });
      flipSlot(opened, 2);
      expect(screen.getByTestId(grantTestid.scene), cosmeticId).toHaveAttribute("data-treatment", treatment);
      // The slot's card is Common, so neither is the card's treatment: a Mythic roll on it takes the screen.
      expect(screen.getByTestId(T.slot(2))).toHaveAttribute("data-rarity", "Common");
      if (treatment === "takeover") expect(screen.getByTestId(grantTestid.scene).querySelector('[data-testid="fullscreen-art"]')).not.toBeNull();
      cleanup();
    }
  });

  it("R3349000 a Mythic pull tears into its takeover", () => {
    const given = props({ opened: openedPack() });
    render(<PackScene {...given} />);
    advance(PACK_TEAR_MS);

    const takeover = screen.getByTestId(T.takeover);
    expect(takeover).toHaveAttribute("data-card", "core-096");
    expect(takeover.querySelector('[data-testid="fullscreen-art"]')).not.toBeNull();
    expect(screen.queryByTestId(T.slots)).toBeNull();

    fireEvent.click(takeover);
    expect(screen.queryByTestId(T.takeover)).toBeNull();
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-revealed", "false");
  });

  it("R3349000 bigMoments off stills the Mythic takeover to the grid", () => {
    setFxSettings({ bigMoments: "off" });
    const given = props({ opened: openedPack() });
    render(<PackScene {...given} />);
    advance(PACK_TEAR_MS);
    expect(screen.queryByTestId(T.takeover)).toBeNull();
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-revealed", "false");
  });

  it("R3349000 bigMoments short holds the Mythic takeover briefly", () => {
    setFxSettings({ bigMoments: "short" });
    const given = props({ opened: openedPack() });
    render(<PackScene {...given} />);
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.takeover)).toBeInTheDocument();
    advance(GRANT_TAKEOVER_SHORT_MS);
    expect(screen.queryByTestId(T.takeover)).toBeNull();
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
  });

  it("R3349000 no slot shows before it is opened", () => {
    const opened = openedPack();
    torn({ opened });
    for (let index = 0; index < 5; index += 1) {
      expect(screen.getByTestId(T.slot(index))).toHaveAttribute("data-revealed", "false");
    }
    for (let index = 0; index < 5; index += 1) {
      flipSlot(opened, index);
      expect(screen.getByTestId(T.slot(index))).toHaveAttribute("data-revealed", "true");
      for (let other = index + 1; other < 5; other += 1) {
        expect(screen.getByTestId(T.slot(other))).toHaveAttribute("data-revealed", "false");
      }
    }
  });

  it("cards are revealed one at a time, each saying what it became", () => {
    torn();
    fireEvent.click(screen.getByTestId(T.flip(4)));
    expect(revealed(4)).toBe(true);
    expect([0, 1, 2, 3].some(revealed), "only the card turned shows").toBe(false);
    expect(screen.getByTestId(T.stamp(4))).toHaveTextContent("NEW");
    expect(screen.getByTestId(T.slot(4))).toHaveTextContent(CATALOG["core-002"]!.name);
    expect(engine.playSfx).toHaveBeenCalledWith("sting");

    fireEvent.click(screen.getByTestId(T.flip(3)));
    // R10191000: the Rare's line waits for its turn to cool.
    expect(screen.queryByTestId(T.outcome(3))).toBeNull();
    advance(PACK_RARE_TURN_MS);
    expect(screen.getByTestId(T.outcome(3))).toHaveTextContent(SPENT);
    expect(engine.playSfx).toHaveBeenCalledWith("sting", { tier: "rare" });

    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent(`New cosmetic: ${GARY}`);
    expect(screen.getByTestId(T.slot(2))).toHaveTextContent(CATALOG["core-004"]!.name);
    expect(screen.getByTestId(T.slot(2))).toHaveAttribute("data-grant", "cosmetic");
    expect(screen.queryByTestId(T.next), "cards are still face down").toBeNull();
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
  });

  it("R5571000 every card grant gets the NEW stamp, and cosmetic and bars grants get none", () => {
    const opened = openedPack();
    torn({ opened });
    for (const index of [0, 1, 2, 3, 4]) flipSlot(opened, index);

    for (const index of [0, 1, 4]) {
      const stamp = screen.getByTestId(T.stamp(index));
      expect(stamp, `slot ${String(index)}`).toHaveTextContent("NEW");
      expect(stamp, `slot ${String(index)}`).toHaveAccessibleName("New card");
      expect(screen.queryByTestId(T.outcome(index)), `slot ${String(index)}`).toBeNull();
    }
    for (const index of [2, 3]) {
      expect(screen.queryByTestId(T.stamp(index)), `slot ${String(index)}`).toBeNull();
    }
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent(`New cosmetic: ${GARY}`);
    expect(screen.getByTestId(T.outcome(3))).toHaveTextContent(SPENT);
    expect(
      engine.playSfx.mock.calls.filter(([id]) => id === "packStamp"),
      "one stamp sound per flipped card",
    ).toHaveLength(3);
  });

  it("R1827000 a slot that dropped a portrait shows its name and its art", () => {
    const opened = openedPack();
    const [first, second, third, ...rest] = opened.slots;
    torn({
      opened: {
        ...opened,
        slots: [
          first!,
          second!,
          { ...third!, grant: { kind: "cosmetic", cosmeticId: "portrait-gary", cosmeticRarity: "Epic" } },
          ...rest,
        ],
      },
    });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent("New cosmetic: Gary the Gambler portrait");
    const slot = screen.getByTestId(T.slot(2));
    const art = slot.querySelector('.pack-slot__face [data-portrait-art="gary"]');
    expect(art).not.toBeNull();
    expect(art).toHaveClass("pack-slot__portrait");
    // The portrait is in the slot card's place: an account cosmetic sits on no card.
    expect(slot.querySelector(".pack-slot__face .cf")).toBeNull();
  });

  it("R1833000 a slot that dropped a new chase shows its name, rarity and look", () => {
    const opened = openedPack();
    const [first, second, third, fourth, ...rest] = opened.slots;
    torn({
      opened: {
        ...opened,
        slots: [
          first!,
          second!,
          { ...third!, grant: { kind: "cosmetic", cosmeticId: "foil-void-shimmer", cosmeticRarity: "Mythic" } },
          { ...fourth!, grant: { kind: "cosmetic", cosmeticId: "card-back-clockwork", cosmeticRarity: "Legendary" } },
          ...rest,
        ],
      },
    });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    fireEvent.click(screen.getByTestId(T.flip(3)));
    // R10191000: the Rare's line waits for its turn to cool.
    advance(PACK_RARE_TURN_MS);
    const foil = screen.getByTestId(T.slot(2));
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent("New cosmetic: Void shimmer");
    expect(foil).toHaveTextContent("Mythic · Chase");
    // Its own rarity, never its card's (R1333000).
    expect(foil).toHaveAttribute("data-cosmetic-rarity", "Mythic");
    const face = foil.querySelector(".pack-slot__face .cosmetic-look .cf");
    expect(face).toHaveAttribute("data-cosmetic-foil", "foil-void-shimmer");
    expect(face).toHaveTextContent(CATALOG[third!.cardId]?.name ?? "no card");
    // A card back sits on no card: its look is the back.
    const back = screen.getByTestId(T.slot(3));
    expect(screen.getByTestId(T.outcome(3))).toHaveTextContent("New cosmetic: Clockwork");
    expect(back).toHaveTextContent("Legendary · Chase");
    expect(back.querySelector(".pack-slot__face .cf-back")).toHaveAttribute("data-card-back", "card-back-clockwork");
    expect(back.querySelector(".pack-slot__face .cf")).toBeNull();
    expect(screen.getByTestId(T.slot(0))).not.toHaveAttribute("data-cosmetic-rarity");
  });

  it("Epic and above flip only after a hold", () => {
    torn();
    const epic = screen.getByTestId(T.flip(1));
    expect(epic).toHaveAccessibleName("Hold to reveal Epic card 2");
    expect(screen.getByTestId(T.flip(4))).toHaveAccessibleName("Reveal Common card 5");

    fireEvent.click(epic, { detail: 1 });
    expect(revealed(1), "a click is not a hold").toBe(false);

    fireEvent.pointerDown(epic);
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-holding", "true");
    advance(PACK_HOLD_MS - 1);
    fireEvent.pointerUp(epic);
    advance(PACK_HOLD_MS);
    expect(revealed(1), "released early").toBe(false);
    expect(screen.getByTestId(T.slot(1))).not.toHaveAttribute("data-holding");

    fireEvent.pointerDown(epic);
    fireEvent.pointerLeave(epic);
    advance(PACK_HOLD_MS);
    expect(revealed(1), "a pointer that left").toBe(false);

    fireEvent.pointerDown(epic);
    advance(PACK_HOLD_MS);
    expect(revealed(1)).toBe(true);
    expect(engine.playSfx).toHaveBeenCalledWith("sting", { tier: "epic" });
    expect(screen.getByTestId(T.stamp(1))).toHaveTextContent("NEW");

    // A keyboard press has no pointer to hold with, so it turns the Mythic.
    fireEvent.click(screen.getByTestId(T.flip(0)), { detail: 0 });
    expect(revealed(0)).toBe(true);
    expect(engine.playSfx).toHaveBeenCalledWith("entrance", { mythic: true });
  });

  it("R5573000 a Legendary hold reveals only after the Legendary hold, an Epic after its own", () => {
    torn({ opened: singleRarity("Legendary") });
    const back = screen.getByTestId(T.flip(0));

    fireEvent.pointerDown(back);
    advance(PACK_HOLD_MS);
    expect(revealed(0), "the Epic hold is not enough for a Legendary").toBe(false);
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-holding", "true");
    advance(PACK_HOLD_LEGENDARY_MS - PACK_HOLD_MS);
    expect(revealed(0)).toBe(true);

    cleanup();
    torn();
    const epic = screen.getByTestId(T.flip(1));
    fireEvent.pointerDown(epic);
    fireEvent.pointerUp(epic);
    advance(PACK_CHARGE_SETTLE_MS);
    expect(revealed(1), "released before the hold reveals nothing").toBe(false);
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-revealed", "false");
    expect(screen.getByTestId(T.slot(1))).not.toHaveAttribute("data-holding");
    expect(screen.getByTestId(T.slot(1))).not.toHaveAttribute("data-charge");
  });

  it("R5573000 the charge ramps 0 to 1 over the hold and resets on cancel", () => {
    torn();
    const slot = (): HTMLElement => screen.getByTestId(T.slot(1));
    fireEvent.pointerDown(screen.getByTestId(T.flip(1)));
    expect(slot()).toHaveAttribute("data-charge", "0.00");

    advance(PACK_HOLD_MS / 2);
    expect(slot()).toHaveAttribute("data-charge", "0.50");

    fireEvent.pointerUp(screen.getByTestId(T.flip(1)));
    advance(PACK_CHARGE_SETTLE_MS);
    expect(slot()).not.toHaveAttribute("data-charge");
    expect(slot()).toHaveAttribute("data-revealed", "false");
  });

  it("R5573000 the riser starts on the hold and stops on cancel, with no stinger", () => {
    torn();
    const grains = (): unknown[][] => engine.playSfx.mock.calls.filter(([id]) => id === "packCharge");
    const back = screen.getByTestId(T.flip(1));

    fireEvent.pointerDown(back);
    expect(grains()).toEqual([["packCharge", { variation: 0 }]]);
    advance(PACK_CHARGE_TICK_MS * 2);
    const variations = grains().map((call) => (call[1] as { variation: number }).variation);
    expect(variations).toEqual([0, 0.1, 0.2]);

    fireEvent.pointerUp(back);
    advance(PACK_HOLD_MS);
    expect(grains()).toHaveLength(3);
    expect(engine.playSfx.mock.calls.some(([id]) => id === "sting" || id === "entrance"), "no stinger on cancel").toBe(
      false,
    );
  });

  it("R5573000 letting go early plays no later charge cue", () => {
    torn();
    playSpy.mockClear();
    const back = screen.getByTestId(T.flip(1));
    fireEvent.pointerDown(back);
    advance(PACK_CHARGE_TICK_MS * 3);
    const projectiles = playSpy.mock.calls
      .flatMap((call: unknown[]) => call[0] as FxCue[])
      .filter((cue): cue is Extract<FxCue, { kind: "projectile" }> => cue.kind === "projectile");
    expect(projectiles.length).toBeGreaterThan(0);
    for (const cue of projectiles) expect(cue.flightMs, "each charge tick is short").toBe(PACK_CHARGE_TICK_MS);
    const calls = playSpy.mock.calls.length;

    fireEvent.pointerUp(back);
    advance(PACK_HOLD_MS + PACK_RAYS_MS);
    expect(playSpy.mock.calls.length, "no cue after the release").toBe(calls);
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-revealed", "false");
    expect(screen.getByTestId(T.slot(1))).not.toHaveAttribute("data-holding");
  });

  it("R5573000 the hover lift and the charge never animate one element", () => {
    const sheet = readSheet("packs.css");
    // The element each matching rule styles: its selectors' last compound, attributes and pseudos stripped.
    const owners = (test: (body: string) => boolean): string[] => {
      const found = new Set<string>();
      for (const chunk of sheet.split("}")) {
        const open = chunk.lastIndexOf("{");
        if (open < 0 || !test(chunk.slice(open + 1))) continue;
        const head = chunk.slice(0, open);
        for (const selector of head.slice(head.lastIndexOf("{") + 1).split(",")) {
          const compound = selector.trim().split(/\s+/).pop() ?? "";
          found.add((compound.split("[")[0] ?? "").split(":")[0] ?? "");
        }
      }
      return [...found].sort();
    };
    expect(owners((body) => body.includes("translateY(calc(var(--pack-slot-lift-px)"))).toEqual([".pack-slot__back"]);
    expect(owners((body) => /animation:\s*pack-charge(-settle)?\s/.test(body))).toEqual([".pack-slot__charge"]);
  });

  it("R5573000 the settle's timer and its keyframe's --motion-fast are one length", () => {
    // The timer drops `data-settling` after PACK_CHARGE_SETTLE_MS; the keyframe runs on `--motion-fast`.
    // Were they apart, the settle would be cut short (a snap) or hold its last frame.
    expect(readSheet("../motion.css")).toMatch(new RegExp(`--motion-fast:\\s*${String(PACK_CHARGE_SETTLE_MS)}ms;`));
    expect(readSheet("packs.css")).toContain("animation: pack-charge-settle var(--motion-fast)");
  });

  it("R5573000 releasing an Epic hold early marks the slot settling for PACK_CHARGE_SETTLE_MS, then clears it", () => {
    torn();
    const flip = screen.getByTestId(T.flip(1));
    const slot = (): HTMLElement => screen.getByTestId(T.slot(1));
    expect(flip).toContainElement(screen.getByTestId(T.charge(1)));
    engine.playSfx.mockClear();

    fireEvent.pointerDown(flip);
    advance(PACK_HOLD_MS / 2);
    fireEvent.pointerUp(flip);
    expect(slot()).toHaveAttribute("data-settling", "true");
    expect(slot()).not.toHaveAttribute("data-holding");
    expect(slot()).not.toHaveAttribute("data-charge");
    expect(slot().style.getPropertyValue("--charge"), "the settle eases from the last charge").toBe("0.5");

    advance(PACK_CHARGE_SETTLE_MS - 1);
    expect(slot()).toHaveAttribute("data-settling", "true");
    advance(1);
    expect(slot()).not.toHaveAttribute("data-settling");
    expect(slot().style.getPropertyValue("--charge")).toBe("0");
    expect(slot()).toHaveAttribute("data-revealed", "false");
    expect(revealed(1)).toBe(false);
    expect(engine.playSfx.mock.calls.some(([id]) => id === "sting" || id === "entrance"), "no stinger").toBe(false);
  });

  it("R5573000 a pointer leaving right after the release keeps the settle", () => {
    torn();
    const flip = screen.getByTestId(T.flip(1));
    const slot = (): HTMLElement => screen.getByTestId(T.slot(1));
    fireEvent.pointerDown(flip);
    advance(PACK_HOLD_MS / 2);
    fireEvent.pointerUp(flip);
    fireEvent.pointerLeave(flip);
    expect(slot()).toHaveAttribute("data-settling", "true");

    advance(PACK_CHARGE_SETTLE_MS);
    expect(slot()).not.toHaveAttribute("data-settling");
    expect(revealed(1)).toBe(false);
  });

  it("R5573000 a new press ends a settle, and a completed hold never settles", () => {
    torn();
    const flip = screen.getByTestId(T.flip(1));
    const slot = (): HTMLElement => screen.getByTestId(T.slot(1));
    fireEvent.pointerDown(flip);
    advance(PACK_CHARGE_TICK_MS);
    fireEvent.pointerUp(flip);
    expect(slot()).toHaveAttribute("data-settling", "true");

    fireEvent.pointerDown(flip);
    expect(slot()).toHaveAttribute("data-holding", "true");
    expect(slot()).toHaveAttribute("data-charge", "0.00");
    expect(slot()).not.toHaveAttribute("data-settling");
    expect(slot().style.getPropertyValue("--charge")).toBe("0");

    advance(PACK_HOLD_MS);
    expect(revealed(1)).toBe(true);
    expect(slot()).not.toHaveAttribute("data-settling");
    advance(PACK_CHARGE_SETTLE_MS);
    expect(slot()).not.toHaveAttribute("data-settling");
  });

  it("R5573000 the hold buzzes its rarity's charge and the flip its heavy thump, unless haptics are off", () => {
    const vibrate = vi.fn(() => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    try {
      torn();
      // The canned tear's own spend-point buzz came first; the hold starts on a clear gap clock.
      vibrate.mockClear();
      advance(HAPTIC_MIN_GAP_MS);
      fireEvent.pointerDown(screen.getByTestId(T.flip(1)));
      expect(vibrate.mock.calls).toEqual([[[...HAPTIC_PATTERNS.packChargeEpic]]]);

      advance(PACK_HOLD_MS);
      expect(vibrate.mock.calls).toEqual([
        [[...HAPTIC_PATTERNS.packChargeEpic]],
        [[...HAPTIC_PATTERNS.packFlipHeavy]],
      ]);
      expect(revealed(1)).toBe(true);

      cleanup();
      resetSharedHapticsForTests();
      vibrate.mockClear();
      writeHapticsSettings({ vibration: false });
      torn();
      fireEvent.pointerDown(screen.getByTestId(T.flip(1)));
      advance(PACK_HOLD_MS);
      expect(revealed(1), "the card still flips with haptics off").toBe(true);
      expect(vibrate).not.toHaveBeenCalled();
    } finally {
      Reflect.deleteProperty(navigator, "vibrate");
      resetSharedHapticsForTests();
    }
  });

  it("R5573000 a keyboard press and bigMoments off flip an Epic at once, with no charge", () => {
    torn();
    fireEvent.click(screen.getByTestId(T.flip(1)), { detail: 0 });
    expect(revealed(1), "a keyboard press holds nothing").toBe(true);
    expect(engine.playSfx).toHaveBeenCalledWith("sting", { tier: "epic" });

    cleanup();
    setFxSettings({ bigMoments: "off" });
    torn({ opened: singleRarity("Epic") });
    fireEvent.pointerDown(screen.getByTestId(T.flip(0)));
    expect(revealed(0), "bigMoments off skips the hold").toBe(true);
    expect(screen.getByTestId(T.slot(0))).not.toHaveAttribute("data-charge");
    expect(engine.playSfx).toHaveBeenCalledWith("sting", { tier: "epic" });
  });

  it("skip-all reveals all five at once", () => {
    const given = props({ opened: openedPack() });
    render(<PackScene {...given} />);
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    fireEvent.click(screen.getByTestId(T.skipAll));

    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(screen.queryByTestId(T.pack)).toBeNull();
    expect(screen.queryByTestId(T.skipAll)).toBeNull();
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    expect(nonTearCalls(), "one sting for the best card, one stamp for its cards").toEqual([
      ["entrance", { mythic: true }],
      ["packStamp"],
    ]);
    expect(given.onTear, "the pack was open already").not.toHaveBeenCalled();

    advance(PACK_TEAR_MS * 2);
    expect(nonTearCalls()).toHaveLength(2);
  });

  it("skip-all on a sealed pack opens it and shows everything when the answer comes", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(given.onTear).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(T.slots)).toBeNull();

    rerender(<PackScene {...given} busy />);
    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index)).toBe(true);
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    expect(nonTearCalls(), "the skipped answer stings once and stamps once").toEqual([
      ["entrance", { mythic: true }],
      ["packStamp"],
    ]);
  });

  it("R5626000 Reveal all plays no stamp when every card was flipped by hand, and one when a card is face down", () => {
    const stamps = (): number => engine.playSfx.mock.calls.filter(([id]) => id === "packStamp").length;
    const opened = openedPack();
    torn({ opened });
    // The fixture's card slots: the Mythic and Epic holds and the Common card; the cosmetic and
    // bars slots stay face down, so Reveal all is still offered.
    for (const index of [0, 1, 4]) flipSlot(opened, index);
    const handFlipped = stamps();
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(stamps(), "every NEW card already slammed its own stamp").toBe(handFlipped);

    cleanup();
    const fresh = openedPack();
    torn({ opened: fresh });
    for (const index of [0, 1]) flipSlot(fresh, index);
    const beforeSkip = stamps();
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(stamps(), "the one card still face down slams one stamp").toBe(beforeSkip + 1);
  });

  it("reduce motion skips the animation: the results show at once", () => {
    writeSettings({ reduceMotion: true });
    render(<PackScene {...props({ opened: openedPack() })} />);
    expect(screen.getByTestId(T.scene)).toHaveAttribute("data-motion", "reduce");
    expect(screen.queryByTestId(T.pack), "no tear").toBeNull();
    expect(screen.queryByTestId(T.fx), "no effects").toBeNull();
    for (let index = 0; index < 5; index += 1) {
      expect(revealed(index)).toBe(true);
      expect(screen.queryByTestId(T.flip(index)), "no flip").toBeNull();
    }
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    expect(nonTearCalls(), "reduced motion still stings once and stamps once").toEqual([
      ["entrance", { mythic: true }],
      ["packStamp"],
    ]);
  });

  it("motion on draws the effects layer, and a card still turns with it", () => {
    torn();
    expect(screen.getByTestId(T.scene)).toHaveAttribute("data-motion", "full");
    const layer = screen.getByTestId(T.fx);
    expect(layer.querySelector("canvas")).not.toBeNull();
    fireEvent.click(screen.getByTestId(T.flip(3)));
    expect(screen.getByTestId(T.slot(3))).toHaveAttribute("data-revealed", "true");
    // R10191000: the Rare's line still waits for its turn to cool.
    advance(PACK_RARE_TURN_MS);
    expect(revealed(3)).toBe(true);
  });

  it("a pack with packs left offers the next, the last Done", () => {
    const more = props({ opened: openedPack(), left: 1 });
    const { unmount } = render(<PackScene {...more} />);
    expect(screen.queryByTestId(T.next), "not before every card shows").toBeNull();
    fireEvent.click(screen.getByTestId(T.skipAll));
    const next = screen.getByTestId(T.next);
    expect(next).toHaveTextContent("Next pack (1 left)");
    fireEvent.click(next);
    expect(more.onNext, "the cards dissolve first").not.toHaveBeenCalled();
    expect(screen.getByTestId(T.scene)).toHaveAttribute("data-dissolving", "true");
    advance(PACK_DISSOLVE_MS);
    expect(more.onNext).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    fireEvent.click(screen.getByTestId(T.close));
    expect(more.onClose).toHaveBeenCalledTimes(1);
    unmount();

    const last = props({ opened: openedPack(), left: 0, onDone: vi.fn() });
    render(<PackScene {...last} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.queryByTestId(T.next)).toBeNull();
    finish(T.done);
    expect(last.onDone).toHaveBeenCalledTimes(1);
    expect(last.onClose, "Done goes back to the room").not.toHaveBeenCalled();
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
  });

  it("a failed open shows the server's words and keeps the pack sealed", () => {
    render(<PackScene {...props({ error: NO_PACK })} />);
    expect(screen.getByRole("alert")).toHaveTextContent(NO_PACK);
    expect(screen.getByTestId(T.error)).toHaveTextContent(NO_PACK);
    const pack = screen.getByTestId(T.pack);
    expect(pack).toHaveAttribute("data-state", "sealed");
    expect(pack).not.toBeDisabled();
    expect(screen.queryByTestId(T.slots)).toBeNull();
    expect(screen.getByTestId(T.close)).not.toBeDisabled();
  });

  it("a refused skip-all leaves the next try a plain tear", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    rerender(<PackScene {...given} error={NO_PACK} />);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} />);
    rerender(<PackScene {...given} opened={openedPack()} />);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "tearing");
    expect(screen.queryByTestId(T.slots)).toBeNull();
  });

  it("R5568000 a retry drag after a refusal tears under the finger and hides the old refusal", () => {
    const given = props({ error: NO_PACK });
    render(<PackScene {...given} />);
    dragTear(0.5, false);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "tracking");
    expect(screen.getByTestId(T.object).style.getPropertyValue("--tear-progress")).toBe("0.5");
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(given.onTear).not.toHaveBeenCalled();
  });

  it("R5568000 releasing a retry drag before commit springs back to sealed", () => {
    const given = props({ error: NO_PACK });
    render(<PackScene {...given} />);
    dragTear(0.5);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-state", "idle");
    expect(screen.getByTestId(T.object).style.getPropertyValue("--tear-progress")).toBe("0");
    expect(given.onTear).not.toHaveBeenCalled();
  });

  it("R5568000 a new refusal after a retry drag reseals the pack and shows its words", () => {
    const given = props({ error: NO_PACK });
    const { rerender } = render(<PackScene {...given} />);
    dragTear(0.5, false);
    rerender(<PackScene {...given} error={null} />);
    rerender(<PackScene {...given} error={NO_PACK} />);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.object).style.getPropertyValue("--tear-progress")).toBe("0");
    expect(screen.getByTestId(T.error)).toHaveTextContent(NO_PACK);
  });

  it("the sealed pack is a PackObject at scene size: tracking on its strip, tearing once an answer is supplied", () => {
    const given = props({ error: NO_PACK });
    const { rerender } = render(<PackScene {...given} />);
    const object = screen.getByTestId(T.object);
    expect(screen.getByTestId(T.pack)).toContainElement(object);
    expect(object).toHaveAttribute("data-pack", "Core");
    expect(object).toHaveAttribute("data-size", "scene");
    expect(object).toHaveAttribute("data-state", "idle");
    expect(object).toHaveTextContent("Core pack");

    setPackWidth();
    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 1 });
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-state", "tracking");
    fireEvent.pointerUp(screen.getByTestId(T.pack), { clientX: 0, pointerId: 1 });
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-state", "idle");

    fireEvent.pointerDown(screen.getByTestId(T.tear), { clientX: 0, pointerId: 1 });
    fireEvent.pointerCancel(screen.getByTestId(T.pack), { pointerId: 1 });
    expect(screen.getByTestId(T.object), "a canceled press lets go").toHaveAttribute("data-state", "idle");

    rerender(<PackScene {...given} error={null} opened={openedPack()} />);
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-state", "tearing");
    advance(PACK_TEAR_MS);
    expect(screen.queryByTestId(T.object), "the cards replace the pack").toBeNull();
  });

  it("under reduced motion the strip does not track and a click still reveals every answered slot", () => {
    writeSettings({ reduceMotion: true });
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-motion", "reduce");

    dragTear(PACK_TEAR_COMMIT_FRACTION + PACK_TEAR_FEEDBACK_STEP);
    expect(screen.getByTestId(T.object).style.getPropertyValue("--tear-progress")).toBe("0");
    expect(given.onTear).not.toHaveBeenCalled();
    expect(engine.playSfx).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(T.pack));
    expect(given.onTear).toHaveBeenCalledTimes(1);

    rerender(<PackScene {...given} opened={openedPack()} />);
    expect(screen.getByTestId(T.scene)).toHaveAttribute("data-motion", "reduce");
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(screen.queryByTestId(T.object)).toBeNull();
  });

  it("R1953000 the HUD sits at the bars' points before while the cards turn, and plays once every card shows", () => {
    render(<PackScene {...props()} />);
    expect(screen.queryByTestId(T.bars), "nothing before the server answers").toBeNull();
    expect(screen.getByTestId(T.scene)).not.toHaveAttribute("data-hud");
    cleanup();

    torn();
    const bars = screen.getByTestId(T.bars);
    expect(bars).toHaveClass("opening-hud");
    expect(screen.getByTestId(T.scene), "the scene starts below the HUD").toHaveAttribute("data-hud", "true");
    const card = (): HTMLElement => within(bars).getByTestId(`${T.bars}-card`);
    const cosmetic = (): HTMLElement => within(bars).getByTestId(`${T.bars}-cosmetic`);

    for (const index of [4, 3, 2, 1]) {
      fireEvent.click(screen.getByTestId(T.flip(index)), { detail: 0 });
      expect(bars, `after card ${String(index)}`).toHaveAttribute("data-phase", "waiting");
      expect(card()).toHaveTextContent("3 / 12");
      expect(cosmetic()).toHaveTextContent("5 / 30");
      expect(bars.querySelector(".bar-flight")).toBeNull();
    }
    fireEvent.click(screen.getByTestId(T.flip(0)), { detail: 0 });

    expect(bars).toHaveAttribute("data-phase", "flights");
    expect(bars.querySelectorAll(".bar-flight")).toHaveLength(1);
    const flight = within(bars).getByTestId(`${T.bars}-flight-3`);
    expect(flight).toHaveTextContent("+4");
    expect(flight).toHaveAttribute("data-rarity", "Rare");
    advance(flightsMs(1));
    expect(bars).toHaveAttribute("data-phase", "fill");
    expect(card()).toHaveAttribute("data-state", "filling");
    expect(card()).toHaveTextContent("7 / 12");
    expect(cosmetic()).toHaveTextContent("9 / 30");
  });

  it("R1953000 skip-all plays the HUD at once, and a reduced-motion scene shows it filled with the cards", () => {
    render(<PackScene {...props({ opened: openedPack() })} />);
    expect(screen.getByTestId(T.bars)).toHaveAttribute("data-phase", "waiting");
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.getByTestId(T.bars)).toHaveAttribute("data-phase", "flights");
    cleanup();

    writeSettings({ reduceMotion: true });
    render(<PackScene {...props({ opened: openedPack() })} />);
    const bars = screen.getByTestId(T.bars);
    expect(bars).toHaveAttribute("data-phase", "fill");
    expect(bars).toHaveAttribute("data-motion", "still");
    expect(bars.querySelector(".bar-flight")).toBeNull();
    expect(within(bars).getByTestId(`${T.bars}-card`)).toHaveAttribute("data-state", "resting");
    expect(within(bars).getByTestId(`${T.bars}-card`).querySelector("progress")).toHaveProperty("value", 7);
  });

  it("R1999000 an opening of all-new cards flies a flight from every slot and fills both bars", () => {
    // Every slot a new card, each with its card rarity's points (R1999000).
    const fixture = openedPack();
    const slotPoints = [10, 3, 1, 2, 1];
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, grant: { kind: "card" as const } })),
      bars: {
        card: { before: 3, after: 20, size: 40, pays: 0 },
        cosmetic: { before: 5, after: 22, size: 40, pays: 0 },
        cosmeticPaid: [],
        slotPoints,
      },
    };
    render(<PackScene {...props({ opened })} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    for (let index = 0; index < 5; index += 1) {
      expect(screen.getByTestId(T.stamp(index))).toHaveTextContent("NEW");
    }
    const bars = screen.getByTestId(T.bars);
    expect(bars).toHaveAttribute("data-phase", "flights");
    expect(bars.querySelectorAll(".bar-flight")).toHaveLength(5);
    opened.slots.forEach((slot, index) => {
      const flight = within(bars).getByTestId(`${T.bars}-flight-${String(index)}`);
      expect(flight, `slot ${String(index)}`).toHaveTextContent(`+${String(slotPoints[index])}`);
      expect(flight, `slot ${String(index)}`).toHaveAttribute("data-rarity", slot.rarity);
    });
    advance(flightsMs(5));
    expect(bars).toHaveAttribute("data-phase", "fill");
    expect(within(bars).getByTestId(`${T.bars}-card`)).toHaveTextContent("20 / 40");
    expect(within(bars).getByTestId(`${T.bars}-cosmetic`)).toHaveTextContent("22 / 40");
  });

  it("R1953000 an opening that moved neither bar still shows both, with nothing to fly", () => {
    // No slot gave the bars a point: since R1999000 the server answers none such, but the HUD draws
    // whatever it is told. The fixture's spent duplicate is a new card here.
    const still = { before: 4, after: 4, size: 12, pays: 0 };
    const fixture = openedPack();
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => (slot.grant.kind === "bars" ? { ...slot, grant: { kind: "card" } } : slot)),
      bars: { card: still, cosmetic: still, cosmeticPaid: [], slotPoints: [0, 0, 0, 0, 0] },
    };
    render(<PackScene {...props({ opened })} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(revealed(0)).toBe(true);
    const bars = screen.getByTestId(T.bars);
    expect(bars).toHaveAttribute("data-phase", "fill");
    expect(bars.querySelector(".bar-flight")).toBeNull();
    expect(within(bars).getByTestId(`${T.bars}-card`)).toHaveTextContent("4 / 12");
    expect(within(bars).getByTestId(`${T.bars}-cosmetic`)).toHaveTextContent("4 / 12");
  });

  it("the scene is a dialog named for its pack", () => {
    render(<PackScene {...props()} />);
    const dialog = screen.getByRole("dialog", { name: "Opening Core pack" });
    expect(within(dialog).getByRole("heading", { name: "Opening Core pack" })).toBeInTheDocument();
    cleanup();
    render(<PackScene {...props({ pack: GLOBAL_PACK_NAME })} />);
    expect(screen.getByRole("dialog", { name: "Opening Global pack" })).toBeInTheDocument();
  });
});

type Answers = { info?: Reply; open?: (call: number) => Reply; collection?: Reply };

/**
 * The three routes, answered from the fixtures unless a test says otherwise. R3212000: an open-all is
 * `open` once per pack, in order, all or nothing: one refused opening refuses the lot.
 */
function packsServer(answers: Answers = {}): ReturnType<typeof stubServer> {
  let opens = 0;
  const open = (): Reply => {
    opens += 1;
    return answers.open?.(opens) ?? { status: 200, body: openedPack() };
  };
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/collection" && answers.collection !== undefined) return answers.collection;
    if (call.method === "GET" && call.path === "/api/packs") return answers.info ?? { status: 200, body: packsInfo() };
    if (call.method === "POST" && call.path === "/api/packs/open") return open();
    if (call.method === "POST" && call.path === "/api/packs/open-all") {
      const { count } = call.body as { count: number };
      const openings: unknown[] = [];
      for (let pack = 0; pack < count; pack += 1) {
        const reply = open();
        if (reply.status !== 200) return reply;
        openings.push(reply.body);
      }
      return { status: 200, body: { openings } };
    }
    return undefined;
  });
}

async function panel(): Promise<void> {
  render(<PackOpening token={TOKEN} />);
  await waitFor(() => {
    expect(screen.queryByTestId(T.loading)).toBeNull();
  });
  const entry = screen.queryByTestId(T.trayEntry);
  if (entry !== null) fireEvent.click(entry);
}

const text = (id: string): string => screen.getByTestId(id).textContent ?? "";

describe("#1308 the card packs panel", () => {
  it("R3349000 an account cosmetic dropped in a pack reveals no card and marks none new", async () => {
    // Slot 0's card earned a playmat, the account's; slot 2's card earned a level of its own.
    const fixture = openedPack();
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot, index) =>
        index === 0 ? { ...slot, grant: { kind: "cosmetic", cosmeticId: "table-wood", cosmeticRarity: "Epic" } } : slot,
      ),
    };
    packsServer({ open: () => ({ status: 200, body: opened }) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.outcome(0));

    expect(unseenForCard(TOKEN, "core-096"), "the playmat marks no card").toEqual([]);
    expect(hasUnseen(TOKEN, "core-096")).toBe(false);
    expect(unseenForCard(TOKEN, "core-004"), "the level marks the card wearing it").toEqual(["full-art-gary-the-gambler"]);
  });

  it("the panel lists the packs held, before opening and after, and shows neither pity nor odds", async () => {
    const server = packsServer();
    await panel();

    expect(screen.getByRole("heading", { name: "Card packs" })).toBeInTheDocument();
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");
    expect(text(T.heldRow(GLOBAL_PACK_NAME))).toContain("Global pack: 1 unopened");
    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    expect(screen.queryByTestId(T.openAll(GLOBAL_PACK_NAME)), "one pack has no open-all").toBeNull();
    expect(screen.getByTestId(T.open(GLOBAL_PACK_NAME)), "its Open is brought forward").toBeInTheDocument();
    expect(server.to("GET", "/api/packs")).toHaveLength(1);
    expect(server.to("GET", "/api/packs")[0]?.headers.authorization).toBe(`Bearer ${TOKEN}`);

    const shownNeither = (): void => {
      expect(screen.queryByTestId(T.pityPanel)).toBeNull();
      expect(screen.queryByTestId(T.odds)).toBeNull();
      expect(screen.queryByTestId(T.duplicate)).toBeNull();
      expect(screen.queryByRole("heading", { name: "Pity" })).toBeNull();
      expect(screen.queryByRole("table")).toBeNull();
      expect(screen.getByTestId(T.panel).querySelector('[data-testid^="packs-pity"], [data-testid^="packs-odds"]')).toBeNull();
    };
    shownNeither();

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(await screen.findByTestId(T.stamp(0))).toHaveTextContent("NEW");

    const opens = server.to("POST", "/api/packs/open");
    expect(opens).toHaveLength(1);
    expect(opens[0]?.body).toEqual({ pack: "Core" });
    expect(opens[0]?.headers.authorization).toBe(`Bearer ${TOKEN}`);
    expect(text(T.heldRow("Core"))).toContain("Core pack: 1 unopened");
    shownNeither();
  });

  it("an account with no packs is told so", async () => {
    packsServer({ info: { status: 200, body: { ...packsInfo(), unopened: [] } satisfies PacksResponse } });
    await panel();
    expect(screen.getByTestId(T.none)).toHaveTextContent("No unopened packs.");
    expectEmptyState(screen.getByTestId(T.none));
    expect(screen.queryByTestId(T.trayEntry), "no held total to open").toBeNull();
    expect(screen.getByTestId(T.panel).querySelector('[data-testid^="packs-stack-"]'), "no stack on the shelf").toBeNull();
  });

  it("the tray lists each held kind with its server count", async () => {
    packsServer();
    render(<PackOpening token={TOKEN} />);
    await screen.findByTestId(T.trayEntry);
    expect(screen.getByTestId(T.trayEntry)).toHaveTextContent("Unopened packs: 3");
    expect(screen.queryByTestId(T.tray), "closed, the shelf is not drawn").toBeNull();
    expect(screen.queryByTestId(T.stack("Core"))).toBeNull();

    fireEvent.click(screen.getByTestId(T.trayEntry));
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");
    expect(text(T.heldRow(GLOBAL_PACK_NAME))).toContain("Global pack: 1 unopened");
    expect(screen.queryByTestId(T.open("Core")), "no stack chosen, nothing brought forward").toBeNull();

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    expect(screen.getByTestId(T.stack("Core"))).toHaveAttribute("data-selected", "true");
    expect(screen.getByTestId(T.stack("Core"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(T.open("Core"))).toBeInTheDocument();
    expect(screen.getByTestId(T.openAll("Core"))).toHaveTextContent("Open all 2");

    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    expect(screen.getByTestId(T.stack("Core"))).not.toHaveAttribute("data-selected", "true");
    expect(screen.queryByTestId(T.open("Core"))).toBeNull();
    expect(screen.getByTestId(T.open(GLOBAL_PACK_NAME))).toBeInTheDocument();
  });

  it("R3212000 the tray's Open and Open all send the same requests as today", async () => {
    const server = packsServer();
    await panel();

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    const alls = server.to("POST", "/api/packs/open-all");
    expect(alls).toHaveLength(1);
    expect(alls[0]?.body).toEqual({ pack: "Core", count: 2 });
    expect(alls[0]?.headers["idempotency-key"], "a spend").toBeDefined();
    fireEvent.click(screen.getByTestId(T.close));

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    const opens = server.to("POST", "/api/packs/open");
    expect(opens).toHaveLength(1);
    expect(opens[0]?.body).toEqual({ pack: "Core" });
    expect(opens[0]?.headers["idempotency-key"], "a spend").toBeDefined();
  });

  it("R3211000 the tray's counts after a close come from the answer with no extra read", async () => {
    const server = packsServer();
    await panel();
    expect(server.to("GET", "/api/packs")).toHaveLength(1);

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    fireEvent.click(screen.getByTestId(T.close));
    expect(text(T.heldRow("Core"))).toContain("Core pack: 1 unopened");
    expect(text(T.heldRow(GLOBAL_PACK_NAME))).toContain("Global pack: 1 unopened");
    expect(server.to("GET", "/api/packs"), "the answer folds, nothing is read").toHaveLength(1);
  });

  it("an empty inventory hides the tray's entry and offers no way on, the packs for sale sitting above", async () => {
    packsServer({ info: { status: 200, body: { ...packsInfo(), unopened: [] } satisfies PacksResponse } });
    render(<PackOpening token={TOKEN} />);
    await screen.findByTestId(T.none);
    expect(screen.queryByTestId(T.trayEntry), "no packs, no entry").toBeNull();
    expect(screen.getByTestId(T.none)).toHaveTextContent("No unopened packs.");
    const shelf = screen.getByTestId(T.tray);
    expect(within(shelf).queryByRole("link"), "R2108000: the packs for sale sit above, no link").toBeNull();
    expect(within(shelf).queryByRole("button"), "no button either").toBeNull();
  });

  it("a failed open shows a message and leaves the pack unopened on screen", async () => {
    const server = packsServer({ open: () => refusal(409, "conflict", NO_PACK) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    const pack = screen.getByTestId(T.pack);
    fireEvent.click(pack);

    expect(await screen.findByTestId(T.error)).toHaveTextContent(NO_PACK);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.queryByTestId(T.slots)).toBeNull();
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);

    fireEvent.click(screen.getByTestId(T.close));
    expect(screen.queryByTestId(T.scene)).toBeNull();
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");
  });

  it("#2053 a failed read says why in the reader's language", async () => {
    await setLocale("zh-CN");
    packsServer({ info: { status: 500 } });
    render(<PackOpening token={TOKEN} />);
    const failed = await screen.findByTestId(T.loadError);
    expect(failed).toHaveTextContent("卡包未能加载。");
    expect(failed).toHaveTextContent("错误 500");
  });

  it("#2053 a failed open says why in the reader's language", async () => {
    await setLocale("zh-CN");
    packsServer({ open: () => ({ status: 500 }) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.pack));

    expect(await screen.findByTestId(T.error)).toHaveTextContent("服务器返回了 500");
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
  });

  it("a tap after one tracked drag still opens the pack once", async () => {
    const server = packsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    const pack = screen.getByTestId(T.pack);
    placeAndTear();
    fireEvent.click(pack, { detail: 1 });
    await screen.findByTestId(T.pack);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
  });

  it("R3212000 Open all opens the packs in one request and shows them in a row, with skip-all between them", async () => {
    const server = packsServer({
      open: (call): Reply => ({ status: 200, body: { ...openedPack(), unopened: call === 1 ? 1 : 0 } satisfies OpenedPackResponse }),
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    expect(screen.getByTestId(T.openAll("Core"))).toHaveTextContent("Open all 2");

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    const next = screen.getByTestId(T.next);
    expect(next).toHaveTextContent("Next pack (1 left)");
    const sent = server.to("POST", "/api/packs/open-all");
    expect(sent).toHaveLength(1);
    expect(sent[0]?.body).toEqual({ pack: "Core", count: 2 });
    expect(sent[0]?.headers["idempotency-key"], "a spend").toBeDefined();

    finish(T.next);
    expect(screen.queryByTestId(T.outcome(0)), "a fresh pack, sealed").toBeNull();
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    fireEvent.click(screen.getByTestId(T.skipAll));
    // R5570000: the last pack's reveal-all ends on the haul.
    await screen.findByTestId(T.haul);
    expect(screen.queryByTestId(T.next)).toBeNull();
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    expect(server.to("POST", "/api/packs/open-all"), "the second pack was in the first answer").toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);

    fireEvent.click(screen.getByTestId(T.close));
    expect(screen.queryByTestId(T.heldRow("Core"))).toBeNull();
    expect(screen.getByTestId(T.heldRow(GLOBAL_PACK_NAME))).toBeInTheDocument();
  });

  for (const held of [PACKS_OPEN_ALL_BATCH + 5, 100]) {
    it(`R7052000 Open all opens every held pack in batches no larger than PACKS_OPEN_ALL_BATCH (${String(held)} held)`, async () => {
      const server = packsServer({
        info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: held }] } satisfies PacksResponse },
        open: (call): Reply => ({ status: 200, body: { ...openedPack(), unopened: held - call } satisfies OpenedPackResponse }),
      });
      await panel();
      fireEvent.click(screen.getByTestId(T.stack("Core")));
      expect(screen.getByTestId(T.openAll("Core"))).toHaveTextContent(`Open all ${String(held)}`);

      fireEvent.click(screen.getByTestId(T.stack("Core")));
      fireEvent.click(screen.getByTestId(T.openAll("Core")));
      fireEvent.click(screen.getByTestId(T.skipAll));
      await screen.findByTestId(T.stamp(0));
      const bodies = server.to("POST", "/api/packs/open-all").map((call) => call.body as { pack: string; count: number });
      expect(bodies.length).toBeGreaterThan(1);
      expect(bodies.reduce((sum, body) => sum + body.count, 0)).toBe(held);
      for (const body of bodies) {
        expect(body.pack).toBe("Core");
        expect(body.count).toBeLessThanOrEqual(PACKS_OPEN_ALL_BATCH);
      }
      expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
      expect(screen.queryByTestId(T.heldRow("Core")), "every pack opened").toBeNull();
    });
  }

  it("R7052000 a refusal partway keeps the earlier openings, shows the server's words and counts the rest", async () => {
    const held = PACKS_OPEN_ALL_BATCH + 5;
    let openedCount = 0;
    const server = packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: held }] } satisfies PacksResponse },
      open: (call): Reply => {
        // The second batch's first attempt is refused; its retry opens the rest.
        if (call === PACKS_OPEN_ALL_BATCH + 1) return refusal(409, "conflict", NO_PACK);
        openedCount += 1;
        return { status: 200, body: { ...openedPack(), unopened: held - openedCount } satisfies OpenedPackResponse };
      },
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    // The first batch shows as a normal opening, with the server's words beside it.
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
    const error = await screen.findByTestId(T.error);
    expect(error).toHaveTextContent(NO_PACK);
    expect(error).toHaveTextContent(`${String(held - PACKS_OPEN_ALL_BATCH)} left`);
    expect(text(T.heldRow("Core")), "the last good opening's count").toContain(
      `Core pack: ${String(held - PACKS_OPEN_ALL_BATCH)} unopened`,
    );
    expect(server.to("POST", "/api/packs/open-all").map((call) => call.body)).toEqual([
      { pack: "Core", count: PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: held - PACKS_OPEN_ALL_BATCH },
    ]);

    // The rest still opens afterwards: walking past the kept packs re-tears for what is left.
    // Each Next remounts the scene, so Reveal all is pressed again before the next one.
    for (let shown = 0; shown < PACKS_OPEN_ALL_BATCH; shown += 1) {
      finish(T.next);
      fireEvent.click(screen.getByTestId(T.skipAll));
    }
    await screen.findByTestId(T.stamp(0));
    expect(screen.queryByTestId(T.error), "the retry answered").toBeNull();
    expect(screen.queryByTestId(T.heldRow("Core")), "every pack opened").toBeNull();
    expect(
      server.to("POST", "/api/packs/open-all").map((call) => call.body),
    ).toEqual([
      { pack: "Core", count: PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: held - PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: held - PACKS_OPEN_ALL_BATCH },
    ]);
  });

  /** An Open all of a stack one batch and five packs deep, whose `open` answers each pack in turn. */
  async function openAllTwoBatches(open: (call: number) => Reply): Promise<void> {
    packsServer({
      info: {
        status: 200,
        body: { ...packsInfo(), unopened: [{ pack: "Core", count: PACKS_OPEN_ALL_BATCH + 5 }] } satisfies PacksResponse,
      },
      open,
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
  }

  /** The first batch opens; `second` answers the second one. */
  const secondBatch =
    (second: () => Reply) =>
    (call: number): Reply =>
      call > PACKS_OPEN_ALL_BATCH
        ? second()
        : { status: 200, body: { ...openedPack(), unopened: PACKS_OPEN_ALL_BATCH + 5 - call } satisfies OpenedPackResponse };

  const refuseIt = (): Reply => refusal(409, "conflict", NO_PACK);

  for (const [how, second, shown] of [
    ["a server refusal", refuseIt, "没有该种类的未开启卡包（还剩 5 包）"],
    [
      "a dropped connection",
      (): Reply => {
        throw new TypeError("Failed to fetch");
      },
      "无法连接 JackiOh。请检查网络连接后重试。（还剩 5 包）",
    ],
  ] as const) {
    it(`R7052000 R711000 a part-refused Open all reads in Chinese with the number left (${how})`, async () => {
      await setLocale("zh-CN");
      await openAllTwoBatches(secondBatch(second));
      expect((await screen.findByTestId(T.error)).textContent).toBe(shown);
    });
  }

  it("R7052000 R711000 a first-request refusal of an Open all in Chinese shows no count", async () => {
    await setLocale("zh-CN");
    await openAllTwoBatches(refuseIt);
    expect((await screen.findByTestId(T.error)).textContent).toBe("没有该种类的未开启卡包");
  });

  it("R7052000 a part-refused Open all's message is unchanged in English", async () => {
    await openAllTwoBatches(secondBatch(refuseIt));
    expect((await screen.findByTestId(T.error)).textContent).toBe(`${NO_PACK} (5 left)`);
  });

  it("R7052000 Open all asks for no more than the server's unopened count says it holds", async () => {
    const held = PACKS_OPEN_ALL_BATCH + 5;
    const server = packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: held }] } satisfies PacksResponse },
      // Three packs went in another tab after the tray's read: every opening's `unopened`
      // trails the tray's held count by three.
      open: (call): Reply => ({
        status: 200,
        body: { ...openedPack(), unopened: Math.max(0, held - 3 - call) } satisfies OpenedPackResponse,
      }),
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    // The second batch asks for the 2 the server's last opening says are left, not the 5
    // the tray's held count leaves: two requests, no refusal, no error.
    expect(server.to("POST", "/api/packs/open-all").map((call) => call.body)).toEqual([
      { pack: "Core", count: PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: 2 },
    ]);
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(screen.getByTestId(T.next)).toHaveTextContent(`Next pack (${String(held - 3 - 1)} left)`);

    // Every opening shows: walking past the last one ends on the haul with none held.
    for (let shown = 0; shown < held - 3 - 1; shown += 1) {
      finish(T.next);
      fireEvent.click(screen.getByTestId(T.skipAll));
    }
    await screen.findByTestId(T.haul);
    expect(screen.queryByTestId(T.next)).toBeNull();
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(screen.queryByTestId(T.heldRow("Core")), "every pack opened").toBeNull();
  });

  it("R7052000 a refusal after a stale held count says what the server's unopened leaves", async () => {
    const held = PACKS_OPEN_ALL_BATCH + 5;
    const server = packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: held }] } satisfies PacksResponse },
      open: (call): Reply =>
        // Three packs went in another tab after the tray's read; past the server's count it refuses.
        call > PACKS_OPEN_ALL_BATCH
          ? refusal(409, "conflict", NO_PACK)
          : { status: 200, body: { ...openedPack(), unopened: held - 3 - call } satisfies OpenedPackResponse },
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    // The last good opening says 2 are left, so the error counts 2, not the tray's 5.
    const error = await screen.findByTestId(T.error);
    expect(error).toHaveTextContent(NO_PACK);
    expect(error).toHaveTextContent("(2 left)");
    expect(text(T.heldRow("Core")), "the last good opening's count").toContain("Core pack: 2 unopened");
    expect(server.to("POST", "/api/packs/open-all").map((call) => call.body)).toEqual([
      { pack: "Core", count: PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: 2 },
    ]);

    // The re-tear after walking past the kept packs asks for those 2 again, not 5.
    for (let shown = 0; shown < PACKS_OPEN_ALL_BATCH; shown += 1) {
      finish(T.next);
      fireEvent.click(screen.getByTestId(T.skipAll));
    }
    await waitFor(() => {
      expect(server.to("POST", "/api/packs/open-all")).toHaveLength(3);
    });
    expect(
      server.to("POST", "/api/packs/open-all").map((call) => call.body),
    ).toEqual([
      { pack: "Core", count: PACKS_OPEN_ALL_BATCH },
      { pack: "Core", count: 2 },
      { pack: "Core", count: 2 },
    ]);
    // The retry opened nothing, so its refusal reads like a first refusal: the server's
    // words with no count beside them.
    await waitFor(() => {
      const retry = screen.getByTestId(T.error);
      expect(retry).toHaveTextContent(NO_PACK);
      expect(retry).not.toHaveTextContent("left)");
    });
  });

  it("R3212000 a refused Open all shows the server's words and keeps the pack sealed", async () => {
    const server = packsServer({ open: () => refusal(409, "conflict", NO_PACK) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.pack));

    expect(await screen.findByTestId(T.error)).toHaveTextContent(NO_PACK);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.pack), "nothing is out, so it can be torn again").toBeEnabled();
    expect(screen.queryByTestId(T.slots)).toBeNull();
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);

    fireEvent.click(screen.getByTestId(T.close));
    expect(text(T.heldRow("Core")), "nothing was opened").toContain("Core pack: 2 unopened");
  });

  it("a batch stops when the server holds fewer packs than it was told", async () => {
    packsServer({ open: () => ({ status: 200, body: { ...openedPack(), unopened: 0 } satisfies OpenedPackResponse }) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    // R5570000: the count left nothing after the first pack, so its reveal-all ends on the haul.
    await screen.findByTestId(T.haul);
    expect(screen.queryByTestId(T.next)).toBeNull();
  });

  function threePackBatch(): { first: OpenedPackResponse; second: OpenedPackResponse; third: OpenedPackResponse } {
    const fixture = openedPack();
    const second: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, rarity: "Legendary" as const, grant: { kind: "card" } as const })),
    };
    const third: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, rarity: "Rare" as const, grant: { kind: "card" } as const })),
    };
    return { first: fixture, second, third };
  }

  function threePackServer(): ReturnType<typeof packsServer> {
    const { first, second, third } = threePackBatch();
    const openings = [first, second, third];
    return packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: 3 }] } satisfies PacksResponse },
      open: (call): Reply => ({ status: 200, body: { ...openings[call - 1]!, unopened: 3 - call } satisfies OpenedPackResponse }),
    });
  }

  async function revealUpToLast(): Promise<void> {
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    finish(T.next);
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    finish(T.next);
  }

  async function hauledFaces(): Promise<HTMLElement[]> {
    await screen.findByTestId(T.haul);
    await waitFor(
      () => {
        expect(screen.getByTestId(T.haul).querySelectorAll(".pack-haul__face")).toHaveLength(3 * PACK_SLOTS);
      },
      { timeout: 5000 },
    );
    return [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14].map((index) => screen.getByTestId(T.haulSlot(index)));
  }

  it("R5570000 an Open all of three packs ends on the haul, rarest first", async () => {
    const server = threePackServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    await revealUpToLast();
    fireEvent.click(screen.getByTestId(T.skipAll));

    const faces = await hauledFaces();
    expect(screen.getByTestId(T.haul)).toBeInTheDocument();
    expect(screen.queryByTestId(T.next), "no pack is left").toBeNull();
    expect(screen.queryByTestId(T.skipAll), "the haul replaces the actions").toBeNull();
    const { first, second, third } = threePackBatch();
    const expected = haulEntries([first, second, third]).map((entry) => entry.slot.rarity);
    expect(expected).toEqual([
      "Mythic",
      "Legendary",
      "Legendary",
      "Legendary",
      "Legendary",
      "Legendary",
      "Epic",
      "Rare",
      "Rare",
      "Rare",
      "Rare",
      "Rare",
      "Rare",
      "Common",
      "Common",
    ]);
    expect(faces.map((face) => face.getAttribute("data-rarity"))).toEqual(expected);
    expect(faces[0]).toHaveAttribute("data-best-pull", "true");
    for (const face of faces.slice(1)) expect(face).not.toHaveAttribute("data-best-pull");
    expect(server.to("POST", "/api/packs/open-all"), "the batch was the one answer").toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R5570000 the tally matches the openings' slots", async () => {
    threePackServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    await revealUpToLast();
    fireEvent.click(screen.getByTestId(T.skipAll));
    await hauledFaces();

    const { first, second, third } = threePackBatch();
    const tally = haulTally([first, second, third]);
    const tallyText = screen.getByTestId(T.haulTally).textContent ?? "";
    for (const rarity of ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const) {
      expect(tallyText, rarity).toContain(`${rarity} ${String(tally.rarities[rarity])}`);
    }
    expect(tallyText).toContain(`New cards: ${String(tally.newCards)}`);
    expect(tallyText).toContain(`New cosmetics: ${String(tally.newCosmetics)}`);
    expect(screen.getByTestId(T.haul)).toHaveTextContent("New card");
  });

  it("R5570000 Skip to haul on the first pack shows the haul and sends nothing more", async () => {
    const server = threePackServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    placeAndTear();
    fireEvent.click(await screen.findByTestId(T.takeover, {}, { timeout: 5000 }));
    await screen.findByTestId(T.slots);
    expect(screen.queryByTestId(T.outcome(0)), "nothing revealed yet").toBeNull();

    fireEvent.click(screen.getByTestId(T.skipHaul));
    const faces = await hauledFaces();
    expect(faces).toHaveLength(3 * PACK_SLOTS);
    expect(screen.getByTestId(T.haulTally)).toBeInTheDocument();
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  function threePackBars(): { first: OpenedPackResponse; second: OpenedPackResponse; third: OpenedPackResponse } {
    const { first, second, third } = threePackBatch();
    return {
      first: {
        ...first,
        bars: {
          card: { before: 3, after: 7, size: 12, pays: 1 },
          cosmetic: { before: 5, after: 9, size: 30, pays: 0 },
          cosmeticPaid: [],
          slotPoints: [0, 0, 0, 4, 0],
        },
      },
      second: {
        ...second,
        bars: {
          card: { before: 7, after: 7, size: 12, pays: 0 },
          cosmetic: { before: 9, after: 4, size: 30, pays: 1 },
          cosmeticPaid: ["rare"],
          cosmeticSizes: [30, 30],
          slotPoints: [0, 0, 0, 0, 0],
        },
      },
      third: {
        ...third,
        bars: {
          card: { before: 7, after: 2, size: 12, pays: 0 },
          cosmetic: { before: 4, after: 12, size: 30, pays: 1 },
          cosmeticPaid: ["cosmeticPack"],
          cosmeticSizes: [30, 30],
          slotPoints: [0, 0, 0, 0, 0],
        },
      },
    };
  }

  function threePackBarsServer(): ReturnType<typeof packsServer> {
    const { first, second, third } = threePackBars();
    const openings = [first, second, third];
    return packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: 3 }] } satisfies PacksResponse },
      open: (call): Reply => ({ status: 200, body: { ...openings[call - 1]!, unopened: 3 - call } satisfies OpenedPackResponse }),
    });
  }

  async function restedBars(): Promise<{ card: HTMLElement; cosmetic: HTMLElement }> {
    const bars = screen.getByTestId(T.bars);
    const card = (): HTMLElement => within(bars).getByTestId(`${T.bars}-card`);
    const cosmetic = (): HTMLElement => within(bars).getByTestId(`${T.bars}-cosmetic`);
    await waitFor(
      () => {
        expect(card()).toHaveAttribute("data-state", "resting");
        expect(cosmetic()).toHaveAttribute("data-state", "resting");
      },
      { timeout: 15000 },
    );
    return { card: card(), cosmetic: cosmetic() };
  }

  it("R5627000 Skip to haul from pack 1 fills the bars to the last opening's after, revealing every reward", async () => {
    const server = threePackBarsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    placeAndTear();
    fireEvent.click(await screen.findByTestId(T.takeover, {}, { timeout: 5000 }));
    await screen.findByTestId(T.slots);
    expect(screen.queryByTestId(T.outcome(0)), "nothing revealed yet").toBeNull();

    fireEvent.click(screen.getByTestId(T.skipHaul));
    await hauledFaces();

    const { card, cosmetic } = await restedBars();
    expect(card).toHaveTextContent("2 / 12");
    expect(cosmetic).toHaveTextContent("12 / 30");
    expect(card).toHaveAttribute("data-bursts", "1");
    expect(cosmetic).toHaveAttribute("data-bursts", "2");
    expect(screen.getByTestId(`${T.bars}-rewards-card-1`)).toHaveTextContent("Card token");
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-1`)).toHaveTextContent("Rare token");
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-2`)).toHaveTextContent("Cosmetic pack");
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R5627000 Skip to haul after the shown pack's bars played starts the sweep at its after", async () => {
    const server = threePackBarsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    fireEvent.click(screen.getByTestId(T.skipHaul));
    await hauledFaces();

    const { card, cosmetic } = await restedBars();
    expect(card).toHaveTextContent("2 / 12");
    expect(cosmetic).toHaveTextContent("12 / 30");
    expect(card).toHaveAttribute("data-bursts", "0");
    expect(cosmetic).toHaveAttribute("data-bursts", "2");
    expect(screen.queryByTestId(`${T.bars}-rewards-card-1`), "pack 1's card token already revealed").toBeNull();
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-1`)).toHaveTextContent("Rare token");
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-2`)).toHaveTextContent("Cosmetic pack");
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R5627000 a sealed pack after Next pack offers Skip to haul, showing the haul with no request", async () => {
    const server = threePackBarsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    finish(T.next);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.queryByTestId(T.slots), "a fresh pack, sealed").toBeNull();
    expect(screen.getByTestId(T.skipHaul)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(T.skipHaul));
    const faces = await hauledFaces();
    expect(faces).toHaveLength(3 * PACK_SLOTS);
    expect(screen.getByTestId(T.haulTally)).toBeInTheDocument();
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R5627000 reduced motion fills the merged bars at once, every unplayed reward shown", async () => {
    writeSettings({ reduceMotion: true });
    const server = threePackBarsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.pack));
    await screen.findByTestId(T.slots);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    await hauledFaces();
    // No timer advanced: the first pack's bars already played at once, and the haul's merged sweep
    // over the rest rests at once too, with every unplayed reward revealed and none twice.
    const bars = screen.getByTestId(T.bars);
    expect(bars).toHaveAttribute("data-motion", "still");
    const card = within(bars).getByTestId(`${T.bars}-card`);
    const cosmetic = within(bars).getByTestId(`${T.bars}-cosmetic`);
    expect(card).toHaveAttribute("data-state", "resting");
    expect(cosmetic).toHaveAttribute("data-state", "resting");
    expect(card).toHaveTextContent("2 / 12");
    expect(cosmetic).toHaveTextContent("12 / 30");
    expect(screen.queryByTestId(`${T.bars}-rewards-card-1`), "pack 1's card token already revealed").toBeNull();
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-1`)).toHaveTextContent("Rare token");
    expect(screen.getByTestId(`${T.bars}-rewards-cosmetic-2`)).toHaveTextContent("Cosmetic pack");
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R5570000 a single-pack open never shows the haul", async () => {
    const server = packsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    expect(screen.queryByTestId(T.skipHaul), "no batch, no skip").toBeNull();
    expect(screen.queryByTestId(T.haul), "no batch, no haul").toBeNull();
    expect(screen.queryByTestId(T.next)).toBeNull();
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(0);
  });

  it("R5571000 when the collection read rejects, the stamps still show and the progress line is absent", async () => {
    const server = packsServer({ collection: refusal(503, "unavailable", "the collection is not reachable") });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    for (const index of [0, 1, 4]) {
      expect(screen.getByTestId(T.stamp(index)), `slot ${String(index)}`).toHaveTextContent("NEW");
    }
    expect(screen.queryByTestId(T.progress), "no collection in hand, no lines").toBeNull();
    expect(server.to("GET", "/api/collection").length, "the opening never waits on the read").toBeGreaterThan(0);
  });

  it("R5571000 the progress counter ends at before plus distinct new cards, for a set pack and a global pack", async () => {
    const coreTotal = Object.values(CATALOG).filter((def) => def.set === "Core" && !def.token).length;
    const classicTotal = Object.values(CATALOG).filter((def) => def.set === "Classic" && !def.token).length;
    const collection = {
      catalogVersion: "test",
      entries: [
        { cardId: "core-001", quantity: 1 },
        { cardId: "core-003", quantity: 2 },
      ],
    } satisfies CollectionResponse;
    const global: OpenedPackResponse = {
      ...openedPack(),
      pack: GLOBAL_PACK_NAME,
      unopened: 0,
      slots: [
        { rarity: "Common", cardId: "core-005", grant: { kind: "card" } },
        { rarity: "Common", cardId: "core-005", grant: { kind: "card" } },
        { rarity: "Rare", cardId: "classic-001", grant: { kind: "card" } },
        {
          rarity: "Common",
          cardId: "core-004",
          grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler", cosmeticRarity: "Epic" },
        },
        { rarity: "Rare", cardId: "classic-002", grant: { kind: "bars", cosmeticRarity: "Rare" } },
      ],
    };
    const server = packsServer({
      collection: { status: 200, body: collection },
      open: (call): Reply => ({ status: 200, body: call === 1 ? openedPack() : global }),
    });
    await panel();

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    placeAndTear();
    fireEvent.click(await screen.findByTestId(T.takeover, {}, { timeout: 5000 }));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 2 / ${String(coreTotal)}`);

    fireEvent.click(screen.getByTestId(T.flip(4)));
    expect(screen.getByTestId(T.stamp(4))).toHaveTextContent("NEW");
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 3 / ${String(coreTotal)}`);

    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(await screen.findByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 5 / ${String(coreTotal)}`);
    expect(screen.queryByTestId(T.progressLine("Classic"))).toBeNull();

    fireEvent.click(screen.getByTestId(T.close));

    // The global pack: one line per set it pulled a card of, the repeated card counted once,
    // the cosmetic and bars grants moving nothing.
    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    fireEvent.click(screen.getByTestId(T.open(GLOBAL_PACK_NAME)));
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(await screen.findByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 3 / ${String(coreTotal)}`);
    expect(screen.getByTestId(T.progressLine("Classic"))).toHaveTextContent(`Classic: 0 → 1 / ${String(classicTotal)}`);
    expect(within(screen.getByTestId(T.progress)).getAllByRole("listitem")).toHaveLength(2);
    expect(server.to("GET", "/api/collection").length, "each opening warms the read").toBeGreaterThanOrEqual(2);
  });

  it("R5626000 an Open all starts each pack's line where the pack before it left it", async () => {
    const coreTotal = Object.values(CATALOG).filter((def) => def.set === "Core" && !def.token).length;
    const collection = {
      catalogVersion: "test",
      entries: [
        { cardId: "core-001", quantity: 1 },
        { cardId: "core-003", quantity: 2 },
      ],
    } satisfies CollectionResponse;
    const fixture = openedPack();
    const cosmetic = fixture.slots[2]!;
    const bars = fixture.slots[3]!;
    const card = (cardId: string): PackSlot => ({ rarity: "Common", cardId, grant: { kind: "card" } });
    // Three packs of distinct new Core cards, all Common so nothing takes over; the other slots
    // are the fixture's cosmetic and bars grants.
    const openings: OpenedPackResponse[] = [
      { ...fixture, unopened: 2, slots: [card("core-010"), card("core-011"), card("core-012"), cosmetic, bars] },
      { ...fixture, unopened: 1, slots: [card("core-013"), card("core-014"), card("core-015"), cosmetic, bars] },
      { ...fixture, unopened: 0, slots: [card("core-016"), card("core-017"), cosmetic, bars, cosmetic] },
    ];
    packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: 3 }] } satisfies PacksResponse },
      collection: { status: 200, body: collection },
      open: (call): Reply => ({ status: 200, body: openings[call - 1]! }),
    });
    await panel();

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    // The first tear sends the batch request; the landed answer finishes its own tear.
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 2 / ${String(coreTotal)}`);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 5 / ${String(coreTotal)}`);

    finish(T.next);
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 5 → 5 / ${String(coreTotal)}`);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 5 → 8 / ${String(coreTotal)}`);

    finish(T.next);
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 8 → 8 / ${String(coreTotal)}`);
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 8 → 9 / ${String(coreTotal)}`);
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.haul);
  });

  it("R5626000 a global pack in an Open all counts the earlier packs' cards on each set line", async () => {
    const coreTotal = Object.values(CATALOG).filter((def) => def.set === "Core" && !def.token).length;
    const classicTotal = Object.values(CATALOG).filter((def) => def.set === "Classic" && !def.token).length;
    const collection = {
      catalogVersion: "test",
      entries: [
        { cardId: "core-001", quantity: 1 },
        { cardId: "core-003", quantity: 2 },
      ],
    } satisfies CollectionResponse;
    const fixture = openedPack();
    const cosmetic = fixture.slots[2]!;
    const bars = fixture.slots[3]!;
    const card = (cardId: string): PackSlot => ({ rarity: "Common", cardId, grant: { kind: "card" } });
    const first: OpenedPackResponse = {
      ...fixture,
      pack: GLOBAL_PACK_NAME,
      unopened: 1,
      slots: [card("core-010"), card("classic-001"), cosmetic, bars, cosmetic],
    };
    const second: OpenedPackResponse = {
      ...fixture,
      pack: GLOBAL_PACK_NAME,
      unopened: 0,
      slots: [card("core-011"), card("classic-002"), cosmetic, bars, cosmetic],
    };
    packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: GLOBAL_PACK_NAME, count: 2 }] } satisfies PacksResponse },
      collection: { status: 200, body: collection },
      open: (call): Reply => ({ status: 200, body: call === 1 ? first : second }),
    });
    await panel();

    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    fireEvent.click(screen.getByTestId(T.openAll(GLOBAL_PACK_NAME)));
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 2 / ${String(coreTotal)}`);
    expect(screen.getByTestId(T.progressLine("Classic"))).toHaveTextContent(`Classic: 0 → 0 / ${String(classicTotal)}`);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 2 → 3 / ${String(coreTotal)}`);
    expect(screen.getByTestId(T.progressLine("Classic"))).toHaveTextContent(`Classic: 0 → 1 / ${String(classicTotal)}`);

    finish(T.next);
    placeAndTear();
    await screen.findByTestId(T.flip(0), {}, { timeout: 5000 });
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 3 → 3 / ${String(coreTotal)}`);
    expect(screen.getByTestId(T.progressLine("Classic"))).toHaveTextContent(`Classic: 1 → 1 / ${String(classicTotal)}`);
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.progressLine("Core"))).toHaveTextContent(`Core: 3 → 4 / ${String(coreTotal)}`);
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.haul);
  });

  it("a failed read says why", async () => {
    packsServer({ info: refusal(503, "unavailable", "the packs are not reachable") });
    render(<PackOpening token={TOKEN} />);
    expect(await screen.findByTestId(T.loadError)).toHaveTextContent("the packs are not reachable");
    expect(screen.queryByTestId(T.tray), "no shelf, not even the empty one").toBeNull();
    expect(screen.queryByTestId(T.trayEntry)).toBeNull();
    expect(screen.queryByTestId(T.loading)).toBeNull();
  });

  it("R7364000 card packs that didn't load draw the failed state", async () => {
    packsServer({ info: refusal(503, "unavailable", "the packs are not reachable") });
    render(<PackOpening token={TOKEN} />);
    const root = expectLoadFailed(await screen.findByTestId(T.loadError), "The card packs didn't load.");
    expect(root).toHaveAttribute("role", "status");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(T.retry)).toBeEnabled();
    expect(root).toHaveTextContent("Error 503 · the packs are not reachable");
  });

  it("#1485 a failed read that works on the page's next revision shows the shop and drops the alert", async () => {
    const answers: Answers = { info: refusal(503, "unavailable", "the packs are not reachable") };
    packsServer(answers);
    const { rerender } = render(<PackOpening token={TOKEN} />);
    expect(await screen.findByTestId(T.loadError)).toHaveTextContent("the packs are not reachable");

    answers.info = { status: 200, body: packsInfo() };
    rerender(<PackOpening token={TOKEN} revision={1} />);

    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");
    expect(screen.queryByTestId(T.loadError)).toBeNull();
    expect(screen.queryByTestId(T.retry)).toBeNull();
  });

  it("#1485 Try again reads once more, cannot be pressed twice while the read is out, and drops the alert once it works", async () => {
    const answers: Answers = { info: refusal(503, "unavailable", "the packs are not reachable") };
    const server = packsServer(answers);
    render(<PackOpening token={TOKEN} />);
    await waitFor(() => {
      expect(screen.getByTestId(T.retry)).toBeEnabled();
    });
    expect(server.to("GET", "/api/packs")).toHaveLength(1);

    answers.info = { status: 200, body: packsInfo() };
    fireEvent.click(screen.getByTestId(T.retry));
    expect(screen.getByTestId(T.retry)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.retry));

    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");
    expect(screen.queryByTestId(T.loadError)).toBeNull();
    expect(server.to("GET", "/api/packs")).toHaveLength(2);
  });

  it("says it is loading until the server answers", async () => {
    packsServer();
    render(<PackOpening token={TOKEN} />);
    expect(screen.getByTestId(T.loading)).toHaveTextContent("Loading your packs…");
    expectSkeleton(screen.getByTestId(T.loading), "rows");
    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));
    expect(screen.queryByTestId(T.loading)).toBeNull();
  });

  it("#1309 an opening tells the page, a refused one does not, and the page's next revision reads the packs again", async () => {
    const onChanged = vi.fn<() => void>();
    const server = packsServer({
      open: (call) => (call === 1 ? refusal(409, "conflict", NO_PACK) : { status: 200, body: openedPack() }),
    });
    const { rerender } = render(<PackOpening token={TOKEN} onChanged={onChanged} />);
    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.pack));
    expect(await screen.findByTestId(T.error)).toHaveTextContent(NO_PACK);
    expect(onChanged, "a refusal changed nothing to tell the page").not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(T.close));
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(await screen.findByTestId(T.stamp(0))).toHaveTextContent("NEW");
    expect(onChanged).toHaveBeenCalledTimes(1);

    // Another panel bought a pack: the page asks this one to read again.
    expect(server.to("GET", "/api/packs")).toHaveLength(1);
    // R3206000: the kept packs are inside the window and the opening folded into them; this read is the one after it.
    expireRead(TOKEN, keptPaths.packs);
    rerender(<PackOpening token={TOKEN} revision={1} onChanged={onChanged} />);
    await waitFor(() => {
      expect(server.to("GET", "/api/packs")).toHaveLength(2);
    });
  });
});

describe("R2378000 one spend at a time", () => {
  const BUSY = "your last purchase or opening is still going through; try again in a moment";

  let release: () => void = () => undefined;
  let outside: Promise<void> = Promise.resolve();

  function spendOutside(): void {
    act(() => {
      outside = whileSpending(
        () =>
          new Promise<void>((resolve) => {
            release = resolve;
          }),
      );
    });
  }

  async function settleOutside(): Promise<void> {
    await act(async () => {
      release();
      await outside;
    });
  }

  afterEach(async () => {
    await settleOutside();
  });

  it("R2378000 while another spend is out, Open and Open all wait, turning a wheel", async () => {
    const server = packsServer();
    await panel();
    // The tray brings one kind forward at a time: each kind's pair is checked once chosen.
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    const buttons = [T.open("Core"), T.openAll("Core")];
    for (const id of buttons) expect(screen.getByTestId(id), id).toHaveAttribute("aria-busy", "false");

    spendOutside();
    for (const id of buttons) {
      expect(screen.getByTestId(id), id).toBeDisabled();
      expect(screen.getByTestId(id), id).toHaveAttribute("aria-busy", "true");
      expect(screen.getByTestId(id), id).toHaveClass("spend-wait");
    }
    fireEvent.click(screen.getByTestId(T.open("Core")));
    expect(screen.queryByTestId(T.scene), "a waiting Open opens nothing").toBeNull();

    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    expect(screen.getByTestId(T.open(GLOBAL_PACK_NAME))).toBeDisabled();
    expect(screen.getByTestId(T.open(GLOBAL_PACK_NAME))).toHaveAttribute("aria-busy", "true");

    await settleOutside();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    for (const id of buttons) {
      expect(screen.getByTestId(id), id).toBeEnabled();
      expect(screen.getByTestId(id), id).toHaveAttribute("aria-busy", "false");
    }
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
  });

  it("R2378000 a spend already out disables the tray's Open and Open all", async () => {
    packsServer();
    spendOutside();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    for (const id of [T.open("Core"), T.openAll("Core")]) {
      expect(screen.getByTestId(id), id).toBeDisabled();
      expect(screen.getByTestId(id), id).toHaveAttribute("aria-busy", "true");
      expect(screen.getByTestId(id), id).toHaveClass("spend-wait");
    }
    fireEvent.click(screen.getByTestId(T.open("Core")));
    expect(screen.queryByTestId(T.scene), "a waiting Open opens nothing").toBeNull();
  });

  it("R2378000 the sealed pack waits while another spend is out, then opens with one request", async () => {
    const server = packsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    spendOutside();

    const pack = screen.getByTestId(T.pack);
    expect(pack).toBeDisabled();
    expect(screen.getByTestId(T.skipAll)).toBeDisabled();
    fireEvent.click(pack);
    // A disabled button and its crimp cannot start a tracked spend.
    dragTear(PACK_TEAR_COMMIT_FRACTION);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(0);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");

    await settleOutside();
    expect(screen.getByTestId(T.pack)).toBeEnabled();
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(await screen.findByTestId(T.stamp(0))).toHaveTextContent("NEW");
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
  });

  it("R2378000 Next pack waits while another spend is out", async () => {
    packsServer({
      open: (call): Reply => ({ status: 200, body: { ...openedPack(), unopened: call === 1 ? 1 : 0 } satisfies OpenedPackResponse }),
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));

    spendOutside();
    expect(screen.getByTestId(T.next)).toBeDisabled();
    fireEvent.click(screen.getByTestId(T.next));
    expect(screen.getByTestId(T.stamp(0)), "the opened pack stays").toBeInTheDocument();

    await settleOutside();
    finish(T.next);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
  });

  it("R2378000 a refusal past the ones waiting their turn shows the server's words and leaves the pack sealed", async () => {
    const server = packsServer({ open: () => refusal(429, "rate_limited", BUSY) });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.pack));

    expect(await screen.findByTestId(T.error)).toHaveTextContent(BUSY);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.pack), "nothing is out, so it can be torn again").toBeEnabled();
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
  });
});

describe("#1757 the pack-opening scene's focus and keys", () => {
  /** fireEvent returns false when a handler called preventDefault. */
  function tabFrom(element: Element, shift = false): boolean {
    return fireEvent.keyDown(element, { key: "Tab", shiftKey: shift });
  }

  it("#1757 the scene takes the focus when it opens, and Tab and Shift+Tab wrap inside it", () => {
    render(
      <>
        <button type="button" data-testid="behind">
          behind
        </button>
        <PackScene {...props()} />
      </>,
    );
    const scene = screen.getByTestId(T.scene);
    const pack = screen.getByTestId(T.pack);
    const close = screen.getByTestId(T.close);
    expect(scene).toHaveFocus();

    expect(tabFrom(scene)).toBe(false);
    expect(pack).toHaveFocus();
    expect(tabFrom(pack, true)).toBe(false);
    expect(close).toHaveFocus();
    expect(tabFrom(close)).toBe(false);
    expect(pack).toHaveFocus();

    scene.focus();
    expect(tabFrom(scene, true)).toBe(false);
    expect(close).toHaveFocus();

    pack.focus();
    expect(tabFrom(pack), "a Tab between two controls inside is the browser's").toBe(true);

    const behind = screen.getByTestId("behind");
    behind.focus();
    expect(tabFrom(behind)).toBe(false);
    expect(pack).toHaveFocus();
  });

  it("#1757 while an open is out nothing in it can take the focus, so Tab and Shift+Tab keep it on the scene", () => {
    render(<PackScene {...props({ busy: true })} />);
    const scene = screen.getByTestId(T.scene);
    expect(scene).toHaveFocus();

    expect(tabFrom(scene)).toBe(false);
    expect(scene).toHaveFocus();
    expect(tabFrom(scene, true)).toBe(false);
    expect(scene).toHaveFocus();
  });

  it("#1757 Escape closes the scene, but not while an open is out, when the ✕ is disabled too", () => {
    const given = props({ busy: true });
    const { rerender } = render(<PackScene {...given} />);
    const scene = screen.getByTestId(T.scene);

    fireEvent.keyDown(scene, { key: "Escape" });
    expect(given.onClose).not.toHaveBeenCalled();
    expect(screen.getByTestId(T.close)).toBeDisabled();
    expect(scene).toHaveFocus();

    rerender(<PackScene {...given} busy={false} />);
    expect(screen.getByTestId(T.close)).toBeEnabled();
    fireEvent.keyDown(scene, { key: "Escape" });
    expect(given.onClose).toHaveBeenCalledTimes(1);
  });

  it("#1757 under reduced motion the scene takes the focus and Escape closes it the same", () => {
    writeSettings({ reduceMotion: true });
    const given = props({ opened: openedPack() });
    render(<PackScene {...given} />);
    const scene = screen.getByTestId(T.scene);
    expect(scene).toHaveAttribute("data-motion", "reduce");
    expect(scene).toHaveFocus();

    fireEvent.keyDown(scene, { key: "Escape" });
    expect(given.onClose).toHaveBeenCalledTimes(1);
  });

  it("#1757 focus goes back to the Open button that opened the scene, on Escape and on the ✕", async () => {
    packsServer();
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    const opener = screen.getByTestId(T.open("Core"));
    opener.focus();
    fireEvent.click(opener);
    expect(screen.getByTestId(T.scene)).toHaveFocus();

    fireEvent.keyDown(screen.getByTestId(T.scene), { key: "Escape" });
    expect(screen.queryByTestId(T.scene)).toBeNull();
    expect(opener).toHaveFocus();

    fireEvent.click(opener);
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    expect(screen.getByTestId(T.close)).toHaveAccessibleName("Close");
    fireEvent.click(screen.getByTestId(T.close));
    expect(screen.queryByTestId(T.scene)).toBeNull();
    expect(screen.getByTestId(T.open("Core")), "Core still holds a pack, so its row stays").toHaveFocus();
  });

  it("#1757 the next pack of a batch takes the focus again", async () => {
    packsServer({
      open: (call): Reply => ({ status: 200, body: { ...openedPack(), unopened: call === 1 ? 1 : 0 } satisfies OpenedPackResponse }),
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    finish(T.next);

    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(screen.getByTestId(T.scene)).toHaveFocus();
  });
});

describe("R1955000 a revealed new cosmetic is equipped from the scene", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    resetCosmeticsForTests();
  });

  afterEach(() => {
    resetCosmeticsForTests();
  });

  function granting(...grants: OpenedPackResponse["slots"][number]["grant"][]): OpenedPackResponse {
    const opened = openedPack();
    return { ...opened, slots: opened.slots.map((slot, index) => (grants[index - 2] === undefined ? slot : { ...slot, grant: grants[index - 2]! })) };
  }

  it("R1955000 a per-card cosmetic's Equip shows once its slot is turned and writes that card's pick", () => {
    torn({ opened: granting({ kind: "cosmetic", cosmeticId: "border-stone", cosmeticRarity: "Common" }) });
    expect(screen.queryByTestId(T.equip(2)), "face down").toBeNull();

    fireEvent.click(screen.getByTestId(T.flip(2)));
    const equip = screen.getByTestId(T.equip(2));
    expect(equip).toHaveTextContent("Equip");
    expect(equip).toBeEnabled();

    fireEvent.click(equip);
    expect(readCardPicks("core-004").border).toBe("border-stone");
    expect(readCosmetics().border, "the account's pick is not touched").toBe(DEFAULT_CARD_COSMETICS.border);
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(2))).toBeDisabled();
  });

  it("R1955000 R3015005 a retired full art's Equip, an opening's from before #3015, wears Full art's first level", () => {
    torn();
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(readCardPicks("core-004").fullArt).toBeUndefined();

    fireEvent.click(screen.getByTestId(T.equip(2)));
    expect(readCardPicks("core-004").fullArt).toBe("version-full-art");
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(2))).toBeDisabled();
  });

  it("R2655000 R3015005 a retired chase full art's Equip picks the level it maps to", () => {
    // The card wears its Epic already: the Mythic it drew before #3015 is still one to equip, as Full art's signed level.
    writeCardFullArt("core-004", true);
    torn({ opened: granting({ kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler-signed", cosmeticRarity: "Mythic" }) });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equip");
    expect(screen.getByTestId(T.equip(2))).toBeEnabled();

    fireEvent.click(screen.getByTestId(T.equip(2)));
    expect(readCardPicks("core-004").fullArt).toBe("version-full-art-signed");
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(2))).toBeDisabled();
  });

  it("R2715000 R3015005 a retired Animated art's Equip picks the Default variant's animated level", () => {
    // The card wears its Epic already: the Animated art it drew before #3015 is still one to equip, as Default's level 2.
    writeCardFullArt("core-004", true);
    torn({ opened: granting({ kind: "cosmetic", cosmeticId: "animated-gary-the-gambler", cosmeticRarity: "Epic" }) });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equip");
    expect(screen.getByTestId(T.equip(2))).toBeEnabled();

    fireEvent.click(screen.getByTestId(T.equip(2)));
    expect(readCardPicks("core-004").fullArt).toBe("version-animated");
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equipped");
    expect(screen.getByTestId(T.equip(2))).toBeDisabled();
  });

  it("R3015003 an out-of-order pull says it granted every level below it, an in-order one does not", () => {
    torn({
      opened: granting(
        {
          kind: "cosmetic",
          cosmeticId: "version-full-art-signed",
          cosmeticRarity: "Mythic",
          below: ["version-full-art", "version-full-art-animated"],
        },
        { kind: "cosmetic", cosmeticId: "version-full-art", cosmeticRarity: "Legendary" },
      ),
    });
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.getByTestId(T.below(2))).toHaveTextContent("and every level below it");
    expect(screen.queryByTestId(T.below(3)), "the next level alone").toBeNull();

    fireEvent.click(screen.getByTestId(T.equip(2)));
    expect(readCardPicks("core-004").fullArt, "the level granted, not one below it").toBe("version-full-art-signed");
  });

  it("R1955000 skip-all shows every Equip at once; an account cosmetic writes the account's pick, a portrait, a card and bars offer none", () => {
    const opened = openedPack();
    const account = (cosmeticId: string): OpenedPackResponse["slots"][number] => ({
      rarity: "Common",
      cardId: "core-002",
      grant: { kind: "cosmetic", cosmeticId, cosmeticRarity: "Epic" },
    });
    render(
      <PackScene
        {...props({
          opened: {
            ...opened,
            slots: [
              account("table-marble"),
              account("field-snow"),
              account("card-back-tidal"),
              account("portrait-gary"),
              opened.slots[3]!,
              opened.slots[4]!,
            ],
          },
        })}
      />,
    );
    fireEvent.click(screen.getByTestId(T.skipAll));

    for (const index of [0, 1, 2]) expect(screen.getByTestId(T.equip(index))).toHaveTextContent("Equip");
    fireEvent.click(screen.getByTestId(T.equip(0)));
    fireEvent.click(screen.getByTestId(T.equip(1)));
    fireEvent.click(screen.getByTestId(T.equip(2)));
    expect(readCosmetics()).toMatchObject({ table: "table-marble", field: "field-snow", cardBack: "card-back-tidal" });
    expect(readCardPicks("core-002"), "an account cosmetic is no card's pick").toEqual({});
    for (const index of [0, 1, 2]) expect(screen.getByTestId(T.equip(index))).toHaveTextContent("Equipped");
    for (const index of [3, 4, 5]) expect(screen.queryByTestId(T.equip(index))).toBeNull();
  });

  it("R1955000 a cosmetic the store already holds shows Equipped when revealed", () => {
    writeCardPick("core-004", "border", "border-stone");
    writeCosmetics({ cardBack: "card-back-tidal" });
    torn({
      opened: granting(
        { kind: "cosmetic", cosmeticId: "border-stone", cosmeticRarity: "Common" },
        { kind: "cosmetic", cosmeticId: "card-back-tidal", cosmeticRarity: "Epic" },
      ),
    });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    fireEvent.click(screen.getByTestId(T.flip(3)));
    // R10191000: the Rare's Equip waits for its turn to cool.
    advance(PACK_RARE_TURN_MS);
    for (const index of [2, 3]) {
      expect(screen.getByTestId(T.equip(index))).toHaveTextContent("Equipped");
      expect(screen.getByTestId(T.equip(index))).toBeDisabled();
    }
  });

  it("R1955000 under reduced motion the Equip shows with the results at once", () => {
    writeSettings({ reduceMotion: true });
    render(<PackScene {...props({ opened: openedPack() })} />);
    expect(screen.getByTestId(T.equip(2))).toHaveTextContent("Equip");
    for (const index of [0, 1, 3, 4]) expect(screen.queryByTestId(T.equip(index))).toBeNull();
  });
});

describe("R3211000 the panel folds the page's answers and tells it once when the scene closes", () => {
  it("R3211000 a bought pack's answer folds into the held packs with no read", async () => {
    const server = packsServer();
    const { rerender } = render(<PackOpening token={TOKEN} />);
    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));
    expect(text(T.heldRow("Core"))).toContain("Core pack: 2 unopened");

    rerender(<PackOpening token={TOKEN} bought={{ pack: "Core", jlore: 12, unopened: 5 }} />);
    await waitFor(() => {
      expect(text(T.heldRow("Core"))).toContain("Core pack: 5 unopened");
    });
    expect(text(T.heldRow(GLOBAL_PACK_NAME))).toContain("Global pack: 1 unopened");

    rerender(<PackOpening token={TOKEN} bought={{ pack: "Classic", jlore: 2, unopened: 1 }} />);
    await waitFor(() => {
      expect(text(T.heldRow("Classic"))).toContain("Classic pack: 1 unopened");
    });
    expect(text(T.heldRow("Core"))).toContain("Core pack: 5 unopened");
    expect(server.to("GET", "/api/packs"), "a bought answer needs no read").toHaveLength(1);
  });

  it("R3211000 the scene tells the page once when it closes after an opening, and never for a refused one", async () => {
    const onChanged = vi.fn<(opened: OpenedPackResponse) => void>();
    const onClosed = vi.fn<() => void>();
    const server = packsServer({
      open: (call): Reply =>
        call === 1
          ? refusal(409, "conflict", NO_PACK)
          : { status: 200, body: { ...openedPack(), unopened: call === 2 ? 1 : 0 } satisfies OpenedPackResponse },
    });
    render(<PackOpening token={TOKEN} onChanged={onChanged} onClosed={onClosed} />);
    await screen.findByTestId(T.trayEntry);
    fireEvent.click(screen.getByTestId(T.trayEntry));

    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.pack));
    expect(await screen.findByTestId(T.error)).toHaveTextContent(NO_PACK);
    fireEvent.click(screen.getByTestId(T.close));
    expect(onChanged).not.toHaveBeenCalled();
    expect(onClosed).not.toHaveBeenCalled();

    // A batch of two is one answer (R3212000): its last opening goes to the page once, and the close
    // once, after the last pack.
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(onChanged).toHaveBeenLastCalledWith(expect.objectContaining({ pack: "Core", unopened: 0 }));
    finish(T.next);
    fireEvent.click(screen.getByTestId(T.skipAll));
    // R5570000: the last pack's reveal-all ends on the haul, still settling once on close.
    await screen.findByTestId(T.haul);
    expect(onClosed, "the scene is still open between the packs of a batch").not.toHaveBeenCalled();
    expect(onChanged, "the second pack was in the first answer").toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(T.close));
    expect(onClosed).toHaveBeenCalledTimes(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
    expect(server.to("POST", "/api/packs/open-all")).toHaveLength(1);

    fireEvent.click(screen.getByTestId(T.stack(GLOBAL_PACK_NAME)));
    fireEvent.click(screen.getByTestId(T.open(GLOBAL_PACK_NAME)));
    fireEvent.click(screen.getByTestId(T.close));
    expect(onClosed).toHaveBeenCalledTimes(1);
    expect(server.to("GET", "/api/packs"), "nothing here read the packs again").toHaveLength(1);
  });
});

describe("R10189000 the pack is placed on the altar", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  const ALTAR = { left: 400, top: 100, right: 600, bottom: 300, width: 200, height: 200 };

  /** A press on the pack's body, a drag to a point, and the click a mouse ends it with. */
  function dragPackTo(clientX: number, clientY: number): void {
    screen.getByTestId(T.altar).getBoundingClientRect = () => ALTAR as DOMRect;
    const pack = screen.getByTestId(T.pack);
    fireEvent.pointerDown(pack, { clientX: 50, clientY: 50, pointerId: 1 });
    fireEvent.pointerMove(pack, { clientX, clientY, pointerId: 1 });
    fireEvent.pointerUp(pack, { clientX, clientY, pointerId: 1 });
    fireEvent.click(pack, { detail: 1 });
  }

  const spot = (): string | null => screen.getByTestId(T.pack).getAttribute("data-spot");
  const lit = (): string | null => screen.getByTestId(T.altar).getAttribute("data-lit");
  const sounds = (): unknown[] => engine.playSfx.mock.calls.map(([id]) => id);

  it("R10189000 dragging the pack onto the altar spends once, and a drop elsewhere spends nothing", () => {
    const given = props();
    render(<PackScene {...given} />);
    expect(spot()).toBe("tray");

    dragPackTo(200, 200);
    expect(given.onTear, "let go short of the altar").not.toHaveBeenCalled();
    expect(spot()).toBe("tray");
    expect(sounds()).toEqual(["pickUp", "returnToHand"]);

    const pack = screen.getByTestId(T.pack);
    fireEvent.pointerDown(pack, { clientX: 50, clientY: 50, pointerId: 1 });
    fireEvent.pointerMove(pack, { clientX: 500, clientY: 200, pointerId: 1 });
    fireEvent.pointerCancel(pack, { pointerId: 1 });
    expect(given.onTear, "a canceled drag").not.toHaveBeenCalled();
    expect(spot()).toBe("tray");

    dragPackTo(500, 200);
    expect(given.onTear, "the drag's own click is not a second spend").toHaveBeenCalledTimes(1);
    expect(spot()).toBe("altar");
    expect(screen.getByTestId(T.pack), "one element, never remounted").toBe(pack);
    expect(pack).toHaveAttribute("data-state", "sealed");
    expect(sounds().at(-1)).toBe("drop");
  });

  it("R10189000 a crimp pressed in the tray picks the pack up, and tears nothing", () => {
    const given = props();
    render(<PackScene {...given} />);
    dragTear(1, false);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-held", "dragging");
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(given.onTear).not.toHaveBeenCalled();
  });

  it("R10189000 a drag dropped while another spend is out spends nothing and leaves the pack in the tray", async () => {
    const given = props();
    render(<PackScene {...given} />);
    const pack = screen.getByTestId(T.pack);
    screen.getByTestId(T.altar).getBoundingClientRect = () => ALTAR as DOMRect;
    fireEvent.pointerDown(pack, { clientX: 50, clientY: 50, pointerId: 1 });
    fireEvent.pointerMove(pack, { clientX: 500, clientY: 200, pointerId: 1 });
    let release: () => void = () => undefined;
    let outside: Promise<void> = Promise.resolve();
    act(() => {
      outside = whileSpending(() => new Promise<void>((resolve) => (release = resolve)));
    });
    expect(pack, "a disabled button would never hear the finger lift").toBeEnabled();
    fireEvent.pointerUp(pack, { clientX: 500, clientY: 200, pointerId: 1 });
    expect(given.onTear).not.toHaveBeenCalled();
    expect(spot()).toBe("tray");
    expect(pack).toBeDisabled();
    await act(async () => {
      release();
      await outside;
    });
    expect(pack).toBeEnabled();
  });

  it("R10189000 a tap, Enter and Space each place the pack and spend once", async () => {
    vi.useRealTimers();
    for (const input of ["tap", "{Enter}", " "] as const) {
      const given = props();
      render(<PackScene {...given} />);
      const pack = screen.getByTestId(T.pack);
      if (input === "tap") {
        fireEvent.pointerDown(pack, { clientX: 50, clientY: 50, pointerId: 1 });
        fireEvent.pointerMove(pack, { clientX: 52, clientY: 51, pointerId: 1 });
        fireEvent.pointerUp(pack, { clientX: 52, clientY: 51, pointerId: 1 });
        fireEvent.click(pack, { detail: 1 });
      } else {
        pack.focus();
        await userEvent.setup().keyboard(input);
      }
      expect(given.onTear, input).toHaveBeenCalledTimes(1);
      expect(spot(), input).toBe("altar");
      expect(pack, `${input}: it rests, sealed`).toHaveAttribute("data-state", "sealed");
      expect(pack).toHaveTextContent("Opening…");

      fireEvent.click(pack, { detail: 1 });
      expect(given.onTear, `${input}: a tap on the resting pack`).toHaveBeenCalledTimes(1);
      expect(pack).toHaveAttribute("data-state", "sealed");
      cleanup();
    }
  });

  it("R10189000 picking the pack up or focusing it by keyboard lights the socket", () => {
    render(<PackScene {...props()} />);
    const pack = screen.getByTestId(T.pack);
    expect(lit()).toBe("false");
    fireEvent.pointerDown(pack, { clientX: 50, clientY: 50, pointerId: 1 });
    expect(lit(), "as the finger lands").toBe("true");
    fireEvent.pointerCancel(pack, { pointerId: 1 });
    expect(lit()).toBe("false");

    vi.spyOn(pack, "matches").mockImplementation((selector) => selector === ":focus-visible");
    fireEvent.focus(pack);
    expect(lit(), "the keyboard's focus").toBe("true");
    fireEvent.click(pack);
    expect(lit(), "the light drains once it is placed").toBe("false");
    fireEvent.blur(pack);
  });

  it("R10189000 the motes mark where the pack was, and none play with effects off", () => {
    const motes = (): number =>
      playSpy.mock.calls
        .flatMap((call: unknown[]) => call[0] as FxCue[])
        .filter((cue) => cue.kind === "burst" && cue.at.kind === "testid" && cue.at.testid === T.roomSpot).length;
    render(<PackScene {...props()} />);
    dragPackTo(500, 200);
    expect(motes()).toBe(1);
    cleanup();

    playSpy.mockClear();
    setFxSettings({ intensity: "off" });
    render(<PackScene {...props()} />);
    dragPackTo(500, 200);
    expect(motes()).toBe(0);
  });

  it("R10189000 a slow answer lengthens the rest, and the tear waits for it", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} busy />);
    const pack = screen.getByTestId(T.pack);
    advance(PACK_ALTAR_REST_MS * 5);
    expect(pack, "no answer, no tear").toHaveAttribute("data-state", "sealed");
    expect(pack).toHaveTextContent("Opening…");
    expect(screen.queryByTestId(T.error)).toBeNull();

    rerender(<PackScene {...given} opened={openedPack()} />);
    expect(pack, "the rest is long over").toHaveAttribute("data-state", "tearing");
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.takeover)).toBeInTheDocument();
    expect(given.onTear).toHaveBeenCalledTimes(1);
  });

  it("R10189000 an answer during the rest shows no rarity, glow or bars until the tear", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} opened={openedPack()} />);
    const tells = (): boolean[] => [
      screen.getByTestId(T.scene).hasAttribute("data-hud"),
      screen.getByTestId(T.pack).hasAttribute("data-best"),
      screen.getByTestId(T.object).hasAttribute("data-best"),
      screen.queryByTestId(T.bars) !== null,
      playedRays().length > 0,
    ];
    advance(PACK_ALTAR_REST_MS - 1);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "sealed");
    expect(tells()).toEqual([false, false, false, false, false]);

    // A crimp torn short of its commit is no tear either.
    dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP, false);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "tracking");
    advance(PACK_ALTAR_REST_MS);
    expect(screen.getByTestId(T.pack), "the finger on the crimp holds the pack's own tear").toHaveAttribute("data-state", "tracking");
    expect(tells()).toEqual([false, false, false, false, false]);

    fireEvent.pointerUp(screen.getByTestId(T.pack), { clientX: 50, pointerId: 1 });
    expect(screen.getByTestId(T.pack), "let go, it tears by itself").toHaveAttribute("data-state", "tearing");
    expect(tells().slice(0, 4)).toEqual([true, true, true, true]);
    expect(screen.getByTestId(T.scene), "the tear tells the backdrop nothing").not.toHaveAttribute("data-best");
  });

  it("R10189000 a swipe during the rest tears the pack and sends no second request", () => {
    setFxSettings({ bigMoments: "off" });
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} busy />);
    expect(screen.getByTestId(T.pack), "out of the tab order, but not dead to the finger").not.toBeDisabled();
    expect(screen.getByTestId(T.pack)).toHaveAttribute("aria-disabled", "true");
    dragTear(PACK_TEAR_COMMIT_FRACTION);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "tearing");
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.pack), "open, it waits for the answer").toHaveAttribute("data-state", "waiting");
    expect(given.onTear).toHaveBeenCalledTimes(1);

    rerender(<PackScene {...given} opened={openedPack()} />);
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
    expect(given.onTear).toHaveBeenCalledTimes(1);
  });

  it("R10189000 a refusal leaves the pack sealed on the altar, and a swipe retries it", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} busy />);
    rerender(<PackScene {...given} error={NO_PACK} />);
    const pack = screen.getByTestId(T.pack);
    expect(screen.getByTestId(T.error)).toHaveTextContent(NO_PACK);
    expect(spot()).toBe("altar");
    expect(pack).toHaveAttribute("data-state", "sealed");
    expect(pack).toBeEnabled();
    expect(pack).not.toHaveAttribute("aria-disabled");

    // A short swipe, with the click a mouse ends it with, spends nothing.
    dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP);
    fireEvent.click(pack, { detail: 1 });
    expect(given.onTear).toHaveBeenCalledTimes(1);

    dragTear(PACK_TEAR_COMMIT_FRACTION);
    expect(given.onTear, "past the threshold, the retry is a spend").toHaveBeenCalledTimes(2);
    expect(pack).toHaveAttribute("data-state", "tearing");
  });

  // A refused bypass is asked for again: neither may leave the crimp dead under "Swipe or tap to open".
  const bypasses: [string, string, Partial<PackSceneProps>][] = [
    ["Reveal all", T.skipAll, {}],
    ["Skip to haul", T.skipHaul, { left: 2, batch: [openedPack(), openedPack()] }],
  ];
  for (const [what, testid, over] of bypasses) {
    it(`R10189000 after a refused ${what}, a full swipe retries and a short one spends nothing`, () => {
      setFxSettings({ bigMoments: "off" });
      const given = props(over);
      const { rerender } = render(<PackScene {...given} />);
      fireEvent.click(screen.getByTestId(testid));
      rerender(<PackScene {...given} busy />);
      rerender(<PackScene {...given} error={NO_PACK} />);
      const pack = screen.getByTestId(T.pack);
      expect(given.onTear).toHaveBeenCalledTimes(1);

      dragTear(PACK_TEAR_COMMIT_FRACTION - PACK_TEAR_FEEDBACK_STEP);
      fireEvent.click(pack, { detail: 1 });
      expect(given.onTear, "the short swipe and its click spend nothing").toHaveBeenCalledTimes(1);
      expect(pack).toHaveAttribute("data-state", "sealed");

      dragTear(PACK_TEAR_COMMIT_FRACTION);
      expect(given.onTear, "the threshold is the retry's spend").toHaveBeenCalledTimes(2);
      expect(pack).toHaveAttribute("data-state", "tearing");

      // The retry is a plain opening: its cards come out face down.
      rerender(<PackScene {...given} busy />);
      rerender(<PackScene {...given} opened={openedPack()} />);
      advance(PACK_TEAR_MS);
      expect(screen.getByTestId(T.slots)).toBeInTheDocument();
      expect(revealed(0)).toBe(false);
    });
  }

  it("R10189000 a part-refused Open all's answer does not stop a tear under way", () => {
    setFxSettings({ bigMoments: "off" });
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    placeAndTear();
    rerender(<PackScene {...given} opened={openedPack()} error={NO_PACK} unopenedLeft={5} />);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-state", "tearing");
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.slots)).toBeInTheDocument();
    expect(screen.getByTestId(T.error)).toHaveTextContent("(5 left)");
  });

  it("R10189000 Reveal all from the tray skips the rest and the tear", () => {
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(given.onTear).toHaveBeenCalledTimes(1);
    expect(spot()).toBe("altar");
    rerender(<PackScene {...given} busy />);
    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(screen.getByTestId(T.slots), "dealt in place").not.toHaveAttribute("data-dealing");
    expect(sounds()).not.toContain("tapParchment");
  });

  it("R10189000 the Legendary flare waits for the cards to land", () => {
    render(<PackScene {...props({ opened: singleRarity("Legendary") })} />);
    const flares = (): number => playedRays().filter((cue) => cue.at.kind === "testid" && cue.at.testid === T.slot(0)).length;
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.slots)).toHaveAttribute("data-dealing", "true");
    advance(PACK_DEAL_MS - 1);
    expect(flares(), "still in the air").toBe(0);
    advance(1);
    expect(screen.getByTestId(T.slots)).not.toHaveAttribute("data-dealing");
    expect(flares()).toBe(1);
  });

  it("R10189000 the token flights wait for the cards to land", () => {
    setFxSettings({ bigMoments: "off" });
    render(<PackScene {...props({ opened: openedPack() })} />);
    advance(PACK_TEAR_MS);
    for (let index = 0; index < 5; index += 1) fireEvent.click(screen.getByTestId(T.flip(index)), { detail: 0 });
    expect(screen.getByTestId(T.bars)).toHaveAttribute("data-phase", "waiting");
    advance(PACK_DEAL_MS);
    expect(screen.getByTestId(T.bars)).toHaveAttribute("data-phase", "flights");
  });

  it("R10189000 reduced motion shows the results at once, with no travel, rest or dissolve", () => {
    writeSettings({ reduceMotion: true });
    const given = props({ onDone: vi.fn() });
    const { rerender } = render(<PackScene {...given} />);
    dragPackTo(500, 200);
    expect(given.onTear, "a drag may still place it").toHaveBeenCalledTimes(1);
    expect(sounds()).toEqual([]);

    rerender(<PackScene {...given} opened={openedPack()} />);
    for (let index = 0; index < 5; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(screen.getByTestId(T.slots)).not.toHaveAttribute("data-dealing");
    fireEvent.click(screen.getByTestId(T.done));
    expect(given.onDone).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(T.scene)).not.toHaveAttribute("data-dissolving");
  });

  it("R10189000 a pack placed under reduced motion still tears once motion is back before its answer", () => {
    writeSettings({ reduceMotion: true });
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    act(() => {
      writeSettings({ reduceMotion: false });
    });
    rerender(<PackScene {...given} opened={openedPack()} />);
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.takeover)).toBeInTheDocument();
  });

  it("R10189000 cards that could not step come back, and closing mid-dissolve steps nothing", () => {
    const given = props({ opened: openedPack(), left: 1 });
    const { unmount } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    finish(T.next);
    expect(given.onNext).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(T.scene), "the panel stepped nowhere").not.toHaveAttribute("data-dissolving");

    fireEvent.click(screen.getByTestId(T.next));
    fireEvent.click(screen.getByTestId(T.next));
    unmount();
    advance(PACK_DISSOLVE_MS);
    expect(given.onNext).toHaveBeenCalledTimes(1);
  });
});

describe("R10189000 the room keeps the held packs", () => {
  it("R10189000 Done dissolves the cards and brings the next held pack forward, reading nothing until the scene closes", async () => {
    const onClosed = vi.fn<() => void>();
    const server = packsServer();
    render(<PackOpening token={TOKEN} onClosed={onClosed} />);
    fireEvent.click(await screen.findByTestId(T.trayEntry));
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    expect(text(T.roomCount)).toBe("Core pack: 2 unopened");
    expect(screen.getByTestId(T.roomStack(GLOBAL_PACK_NAME))).toBeEnabled();

    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(text(T.roomCount), "one is on the altar").toBe("Core pack: 1 unopened");
    expect(screen.getByTestId(T.roomStack(GLOBAL_PACK_NAME)), "one pack at a time").toBeDisabled();
    await screen.findByTestId(T.stamp(0));
    expect(text(T.roomCount), "the answer counts the same").toBe("Core pack: 1 unopened");
    const collections = server.to("GET", "/api/collection").length;

    finish(T.done);
    expect(screen.getByTestId(T.pack)).toHaveAttribute("data-spot", "tray");
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-pack", "Core");
    expect(text(T.roomCount)).toBe("Core pack: 1 unopened");
    expect(screen.getByTestId(T.scene)).toHaveFocus();
    expect(onClosed).not.toHaveBeenCalled();
    expect(server.to("GET", "/api/packs")).toHaveLength(1);
    expect(server.to("GET", "/api/collection"), "the next pack's progress starts from a fresh read").toHaveLength(collections + 1);

    // Another kind in the tray comes forward at a press.
    fireEvent.click(screen.getByTestId(T.roomStack(GLOBAL_PACK_NAME)));
    expect(screen.getByTestId(T.object)).toHaveAttribute("data-pack", GLOBAL_PACK_NAME);
    expect(screen.getByTestId(T.roomStack("Core"))).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.close));
    expect(onClosed).toHaveBeenCalledTimes(1);
    expect(server.to("POST", "/api/packs/open")).toHaveLength(1);
  });

  it("R10189000 after the last pack the altar says so and offers the Shop", async () => {
    const onClosed = vi.fn<() => void>();
    packsServer({
      info: { status: 200, body: { ...packsInfo(), unopened: [{ pack: "Core", count: 1 }] } satisfies PacksResponse },
      open: () => ({ status: 200, body: { ...openedPack(), unopened: 0 } satisfies OpenedPackResponse }),
    });
    render(<PackOpening token={TOKEN} onClosed={onClosed} />);
    fireEvent.click(await screen.findByTestId(T.trayEntry));
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.open("Core")));
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    finish(T.done);

    expect(screen.queryByTestId(T.pack)).toBeNull();
    expect(screen.queryByTestId(T.skipAll)).toBeNull();
    expect(screen.getByRole("dialog", { name: "Card packs" })).toHaveFocus();
    expect(screen.getByTestId(T.altarEmpty)).toHaveTextContent("No unopened packs.");
    expect(onClosed).not.toHaveBeenCalled();
    fireEvent.click(within(screen.getByTestId(T.scene)).getByRole("button", { name: "Get packs in the Shop" }));
    expect(screen.queryByTestId(T.scene)).toBeNull();
    expect(onClosed).toHaveBeenCalledTimes(1);
  });

  it("R10189000 an Open all run counts its sealed packs in the tray", async () => {
    packsServer({
      info: {
        status: 200,
        body: { ...packsInfo(), unopened: [{ pack: "Core", count: 3 }, { pack: GLOBAL_PACK_NAME, count: 1 }] } satisfies PacksResponse,
      },
      open: (call): Reply => ({ status: 200, body: { ...openedPack(), unopened: 3 - call } satisfies OpenedPackResponse }),
    });
    await panel();
    fireEvent.click(screen.getByTestId(T.stack("Core")));
    fireEvent.click(screen.getByTestId(T.openAll("Core")));
    expect(text(T.roomCount)).toBe("Core pack: 3 unopened");
    fireEvent.click(screen.getByTestId(T.skipAll));
    await screen.findByTestId(T.stamp(0));
    expect(text(T.roomCount), "the server opened all three, two still sealed here").toBe("Core pack: 2 unopened");

    finish(T.next);
    expect(text(T.roomCount)).toBe("Core pack: 2 unopened");
    expect(screen.getByTestId(T.roomStack(GLOBAL_PACK_NAME)), "the run's packs come first").toBeDisabled();
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(text(T.roomCount)).toBe("Core pack: 1 unopened");
    finish(T.next);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.queryByTestId(T.roomCount)).toBeNull();
    expect(screen.getByTestId(T.haul)).toBeInTheDocument();
    expect(screen.queryByTestId(T.done), "the haul keeps the ✕ alone").toBeNull();
  });
});

describe("R10191000 a Rare turns white-hot, new cards keep an outline, and an Open all lands as a heap", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  /** Like the scene's own `flipSlot`: a hold turns an Epic-or-better card, a click a lower one, and a
      hand-turned Rare cools over its turn. */
  function turnSlot(opened: OpenedPackResponse, index: number): void {
    const back = screen.getByTestId(T.flip(index));
    const holdMs = holdMsFor(opened.slots[index]!.rarity);
    if (holdMs === null) {
      fireEvent.click(back);
      if (opened.slots[index]!.rarity === "Rare") advance(PACK_RARE_TURN_MS);
    } else {
      fireEvent.pointerDown(back);
      advance(holdMs);
    }
  }

  it("R10191000 a Common keeps its plain flip and a Rare turns white-hot over PACK_RARE_TURN_MS", () => {
    expect(PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS + PACK_RARE_FACE_MS + PACK_RARE_COOL_MS).toBe(PACK_RARE_TURN_MS);
    expect(PACK_RARE_TURN_MS).toBe(700);
    expect(PACK_RARE_BURST_DELAY_MS).toBe(PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS);
    expect(PACK_BURSTS.Rare.count).toBeLessThan(PACK_BURSTS.Epic.count);

    torn();
    // The Common turns plainly at the press: no turn attribute, its stamp at once, no burst.
    // The tear's own burst (R10190000) was thrown before the press.
    playSpy.mockClear();
    fireEvent.click(screen.getByTestId(T.flip(4)));
    expect(screen.getByTestId(T.slot(4))).not.toHaveAttribute("data-rare-turn");
    expect(screen.getByTestId(T.stamp(4))).toHaveTextContent("NEW");
    const commonCues = playSpy.mock.calls.flatMap((call: unknown[]) => call[0] as FxCue[]);
    expect(commonCues.filter((cue) => cue.kind === "burst")).toHaveLength(0);
    cleanup();

    torn({ opened: singleRarity("Rare") });
    engine.playSfx.mockClear();
    playSpy.mockClear();
    fireEvent.click(screen.getByTestId(T.flip(0)));
    const slot = screen.getByTestId(T.slot(0));
    // The state flips at the press, and the turn owns the slot: the decorative old back and the white
    // it cools from, neither hearing the pointer nor joining the accessible tree.
    expect(slot).toHaveAttribute("data-revealed", "true");
    expect(slot).toHaveAttribute("data-rare-turn", "true");
    const past = slot.querySelector(".pack-slot__past");
    expect(past).not.toBeNull();
    expect(past).toHaveAttribute("aria-hidden", "true");
    expect(past?.querySelector("button, [data-testid]")).toBeNull();
    const white = slot.querySelector(".pack-slot__white");
    expect(white).not.toBeNull();
    expect(white).toHaveAttribute("aria-hidden", "true");
    // Nothing of the reveal lands yet: no stamp, and the sting stays at the press while the slam waits.
    expect(screen.queryByTestId(T.stamp(0))).toBeNull();
    expect(engine.playSfx.mock.calls).toEqual([
      ["sting", { tier: "rare" }],
      ["packStamp", undefined, PACK_RARE_TURN_MS],
    ]);
    const bursts = playSpy.mock.calls
      .flatMap((call: unknown[]) => call[0] as FxCue[])
      .filter((cue): cue is Extract<FxCue, { kind: "burst" }> => cue.kind === "burst");
    expect(bursts).toHaveLength(1);
    expect(bursts[0]).toMatchObject({ preset: "sparkle", delayMs: PACK_RARE_BURST_DELAY_MS });
    expect(bursts[0]?.count).toBe(PACK_BURSTS.Rare.count);
    advance(PACK_RARE_TURN_MS - 1);
    expect(screen.queryByTestId(T.stamp(0)), "still turning").toBeNull();
    advance(1);
    expect(screen.getByTestId(T.stamp(0))).toHaveTextContent("NEW");
    // The slam was the press's delayed one: cooling schedules no second sound.
    expect(engine.playSfx.mock.calls).toHaveLength(2);
  });

  it("R10191000 Reveal all neither turns a Rare white-hot nor turns one again", () => {
    torn({ opened: singleRarity("Rare") });
    fireEvent.click(screen.getByTestId(T.skipAll));
    for (let index = 0; index < PACK_SLOTS; index += 1) {
      expect(screen.getByTestId(T.slot(index))).not.toHaveAttribute("data-rare-turn");
      expect(screen.getByTestId(T.stamp(index))).toHaveTextContent("NEW");
    }

    cleanup();
    torn({ opened: singleRarity("Rare") });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-rare-turn", "true");
    fireEvent.click(screen.getByTestId(T.skipAll));
    // The attribute stays, so the turn is not dropped and replayed; the stamp lands at once.
    expect(screen.getByTestId(T.slot(0))).toHaveAttribute("data-rare-turn", "true");
    expect(screen.getByTestId(T.stamp(0))).toHaveTextContent("NEW");
    advance(PACK_RARE_TURN_MS);
    expect(screen.queryByTestId(grantTestid.scene), "no roll was waiting").toBeNull();
  });

  it("R10191000 with effects off or Low graphics on a Rare flips plainly", () => {
    setFxSettings({ intensity: "off" });
    torn({ opened: singleRarity("Rare") });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.slot(0))).not.toHaveAttribute("data-rare-turn");
    expect(screen.getByTestId(T.stamp(0))).toHaveTextContent("NEW");
    expect(engine.playSfx).toHaveBeenCalledWith("packStamp");
    cleanup();

    writeSettings({ lowGraphics: true });
    torn({ opened: singleRarity("Rare") });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.slot(0))).not.toHaveAttribute("data-rare-turn");
    expect(screen.getByTestId(T.stamp(0))).toHaveTextContent("NEW");
  });

  it("R10191000 a Rare's roll waits for its turn, and two turned together both play", () => {
    const fixture = openedPack();
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot, index) =>
        index === 0
          ? { ...slot, rarity: "Rare" as const, grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler", cosmeticRarity: "Epic" as const } }
          : index === 1
            ? { ...slot, rarity: "Rare" as const, grant: { kind: "cosmetic", cosmeticId: "version-alt-art", cosmeticRarity: "Epic" as const } }
            : { ...slot, rarity: "Rare" as const, grant: { kind: "card" } as const },
      ),
    };
    torn({ opened });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.queryByTestId(grantTestid.scene), "the roll waits for the turn").toBeNull();
    fireEvent.click(screen.getByTestId(T.flip(1)));
    advance(PACK_RARE_TURN_MS);
    // Both rolls play, rarest last with ties in slot order.
    expect(screen.getByTestId(grantTestid.scene)).toBeInTheDocument();
    expect(screen.getByTestId(grantTestid.item(0))).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.getByTestId(grantTestid.after(0))).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.getByTestId(grantTestid.item(1))).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.queryByTestId(grantTestid.scene)).toBeNull();
    expect(screen.getByTestId(T.outcome(0))).toHaveTextContent(`New cosmetic: ${GARY}`);
  });

  it("R10191000 a hold that ends while a Rare's roll is open plays its own roll after it", () => {
    const fixture = openedPack();
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot, index) =>
        index === 0
          ? { ...slot, rarity: "Rare" as const, grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler", cosmeticRarity: "Epic" as const } }
          : index === 1
            ? { ...slot, rarity: "Epic" as const, grant: { kind: "cosmetic", cosmeticId: "version-alt-art", cosmeticRarity: "Epic" as const } }
            : { ...slot, rarity: "Common" as const, grant: { kind: "card" } as const },
      ),
    };
    torn({ opened });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    advance(PACK_RARE_TURN_MS - PACK_HOLD_MS / 2);
    fireEvent.pointerDown(screen.getByTestId(T.flip(1)));
    advance(PACK_HOLD_MS / 2);
    const first = screen.getByTestId(grantTestid.name(0)).textContent;
    expect(first).toContain(GARY);
    expect(screen.getByTestId(T.slot(1)), "still held").toHaveAttribute("data-revealed", "false");
    advance(PACK_HOLD_MS / 2);
    expect(screen.getByTestId(T.slot(1))).toHaveAttribute("data-revealed", "true");
    expect(screen.getByTestId(grantTestid.name(0)), "the Rare's roll stays open").toHaveTextContent(first!);
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.getByTestId(grantTestid.name(1)).textContent).not.toBe(first);
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.queryByTestId(grantTestid.scene), "each roll plays once").toBeNull();
  });

  it("R10191000 reduced motion turned on after a Rare's turn leaves its plain face", () => {
    for (const elapsed of [PACK_RARE_CHARGE_MS, PACK_RARE_TURN_MS]) {
      torn({ opened: singleRarity("Rare") });
      fireEvent.click(screen.getByTestId(T.flip(0)));
      advance(elapsed);
      const slot = screen.getByTestId(T.slot(0));
      expect(slot.querySelector(".pack-slot__past")).not.toBeNull();
      // Motion turned back on turns nothing again.
      for (const reduceMotion of [true, false]) {
        act(() => {
          writeSettings({ reduceMotion });
        });
        expect(slot).not.toHaveAttribute("data-rare-turn");
        expect(slot.querySelector(".pack-slot__past, .pack-slot__white")).toBeNull();
        expect(screen.getByTestId(T.stamp(0))).toHaveTextContent("NEW");
      }
      cleanup();
    }
  });

  it("R10191000 Reveal all, a finish button and unmount drop a waiting Rare turn", () => {
    const fixture = openedPack();
    const opened: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) =>
        slot.grant.kind === "cosmetic"
          ? { ...slot, rarity: "Rare" as const }
          : { ...slot, rarity: "Rare" as const, grant: { kind: "card" } as const },
      ),
    };
    torn({ opened });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    fireEvent.click(screen.getByTestId(T.skipAll));
    advance(PACK_RARE_TURN_MS * 2);
    expect(screen.queryByTestId(grantTestid.scene), "Reveal all drops the waiting roll").toBeNull();
    expect(screen.getByTestId(T.outcome(2))).toHaveTextContent(`New cosmetic: ${GARY}`);

    cleanup();
    const finishable = torn({ opened, left: 1 });
    for (let index = 0; index < PACK_SLOTS; index += 1) fireEvent.click(screen.getByTestId(T.flip(index)));
    fireEvent.click(screen.getByTestId(T.next));
    advance(PACK_DISSOLVE_MS);
    expect(finishable.onNext).toHaveBeenCalledTimes(1);
    advance(PACK_RARE_TURN_MS * 2);
    expect(screen.queryByTestId(grantTestid.scene), "a finish button drops the waiting rolls").toBeNull();

    cleanup();
    torn({ opened });
    fireEvent.click(screen.getByTestId(T.flip(2)));
    cleanup();
    advance(PACK_RARE_TURN_MS * 2);
  });

  it("R10191000 a new card keeps its outline in its slot and in the haul, and an owned one has none", () => {
    const opened = openedPack();
    torn({ opened });
    for (let index = 0; index < PACK_SLOTS; index += 1) turnSlot(opened, index);
    for (const index of [0, 1, 4]) {
      const outline = screen.getByTestId(T.slot(index)).querySelector(".pack-slot__new");
      expect(outline, `slot ${String(index)}`).not.toBeNull();
      expect(outline, `slot ${String(index)} is silent beside its stamp`).toHaveAttribute("aria-hidden", "true");
    }
    for (const index of [2, 3]) {
      expect(screen.getByTestId(T.slot(index)).querySelector(".pack-slot__new"), `slot ${String(index)}`).toBeNull();
    }
    // The outline fades in after the stamp lands.
    expect(screen.getByTestId(T.slot(4)).querySelector(".pack-slot__new")?.getAttribute("style")).toContain(
      `${String(PACK_STAMP_MS)}ms`,
    );
    cleanup();

    torn({ opened: singleRarity("Rare") });
    fireEvent.click(screen.getByTestId(T.flip(0)));
    expect(screen.getByTestId(T.slot(0)).querySelector(".pack-slot__new")?.getAttribute("style")).toContain(
      `${String(PACK_RARE_TURN_MS + PACK_STAMP_MS)}ms`,
    );
    cleanup();

    const first = openedPack();
    const second = openedPack();
    render(<PackScene {...props({ opened: second, batch: [first, second], left: 0 })} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    const haul = screen.getByTestId(T.haul);
    for (const face of Array.from(haul.querySelectorAll(".pack-haul__face"))) {
      const outline = face.querySelector(".pack-slot__new");
      if (face.getAttribute("data-grant") === "card") {
        expect(outline, "a new card's haul face").not.toBeNull();
        expect(outline).toHaveAttribute("role", "img");
        expect(outline).toHaveAccessibleName("New card");
      } else {
        expect(outline, "an owned pull's haul face").toBeNull();
      }
    }
  });

  it("R10191000 an Open all lands as a heap with its total, then deals the whole haul", () => {
    expect(PACK_HEAP_MS).toBe(900);
    expect(PACK_HEAP_CARDS).toBe(15);
    const first = openedPack();
    const second = openedPack();
    render(<PackScene {...props({ opened: first, batch: [first, second], left: 1 })} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    const heap = screen.getByTestId(T.heap);
    expect(heap.tagName).toBe("BUTTON");
    expect(heap).toHaveAccessibleName("10 cards · Skip");
    expect(screen.getByTestId(T.heapTotal)).toHaveTextContent("10 cards");
    expect(heap.querySelectorAll(".pack-heap__card")).toHaveLength(2 * PACK_SLOTS);
    // The haul stays mounted whole from the first frame: its order, tally and faces match after the deal.
    const haul = screen.getByTestId(T.haul);
    expect(haul).toHaveAttribute("data-heaped", "true");
    const during = Array.from(haul.children).map((child) => child.textContent);
    const tallyDuring = screen.getByTestId(T.haulTally).textContent;
    advance(PACK_HEAP_MS - 1);
    expect(screen.queryByTestId(T.heap), "still holding").not.toBeNull();
    advance(1);
    expect(screen.queryByTestId(T.heap)).toBeNull();
    expect(screen.getByTestId(T.haul)).not.toHaveAttribute("data-heaped");
    expect(Array.from(screen.getByTestId(T.haul).children).map((child) => child.textContent)).toEqual(during);
    expect(screen.getByTestId(T.haulTally).textContent).toBe(tallyDuring);
    expect(screen.getByTestId(T.haul).querySelectorAll(".pack-haul__face")).toHaveLength(2 * PACK_SLOTS);

    // The heap draws at most PACK_HEAP_CARDS backs, whatever the haul holds.
    cleanup();
    const batch = [openedPack(), openedPack(), openedPack(), openedPack()];
    render(<PackScene {...props({ opened: batch[3]!, batch, left: 0 })} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    expect(screen.getByTestId(T.heap).querySelectorAll(".pack-heap__card")).toHaveLength(PACK_HEAP_CARDS);

    // Low graphics still plays it: only reduced motion never shows it.
    cleanup();
    writeSettings({ lowGraphics: true });
    render(<PackScene {...props({ opened: first, batch: [first, second], left: 1 })} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    expect(screen.getByTestId(T.heap)).toBeInTheDocument();
    cleanup();

    // A single pack shows no heap.
    render(<PackScene {...props({ opened: openedPack(), batch: [], left: 0 })} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(screen.queryByTestId(T.heap)).toBeNull();
    expect(screen.queryByTestId(T.haul)).toBeNull();
  });

  it("R10191000 a press, Enter or Space skips the heap, and focus stays in the scene", async () => {
    vi.useRealTimers();
    const first = openedPack();
    const second = openedPack();
    for (const input of ["press", "{Enter}", " "] as const) {
      render(<PackScene {...props({ opened: first, batch: [first, second], left: 1 })} />);
      fireEvent.click(screen.getByTestId(T.skipHaul));
      const heap = screen.getByTestId(T.heap);
      expect(heap, "the heap takes the focus").toHaveFocus();
      if (input === "press") {
        fireEvent.click(heap);
      } else {
        heap.focus();
        await userEvent.setup().keyboard(input);
      }
      expect(screen.queryByTestId(T.heap), input).toBeNull();
      expect(screen.getByTestId(T.haul)).not.toHaveAttribute("data-heaped");
      expect(screen.getByTestId(T.scene), input).toHaveFocus();
      cleanup();
    }
  });

  it("R10191000 the heap waits under a cosmetic's reveal", () => {
    const base = singleRarity("Common");
    const first: OpenedPackResponse = {
      ...base,
      slots: base.slots.map((slot, index) =>
        index === 2
          ? { ...slot, grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler", cosmeticRarity: "Epic" as const } }
          : slot,
      ),
    };
    const second = openedPack();
    render(<PackScene {...props({ opened: first, batch: [first, second], left: 1 })} />);
    // The grid deals face down, so a hand flip can open its roll before the haul.
    advance(PACK_TEAR_MS);
    advance(PACK_DEAL_MS);
    fireEvent.click(screen.getByTestId(T.flip(2)));
    expect(screen.getByTestId(grantTestid.scene)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(T.skipHaul));
    expect(screen.getByTestId(T.heap)).toBeInTheDocument();
    advance(PACK_HEAP_MS);
    expect(screen.queryByTestId(T.heap), "the heap's clock waits").not.toBeNull();
    // The reveal walked its before on its own clock; one tap walks it off, then the heap deals.
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.queryByTestId(grantTestid.scene)).toBeNull();
    advance(PACK_HEAP_MS);
    expect(screen.queryByTestId(T.heap)).toBeNull();
  });

  it("R10191000 a Rare turned last in an Open all finishes its turn and its roll before the heap runs", () => {
    const base = singleRarity("Common");
    const last: OpenedPackResponse = {
      ...base,
      slots: base.slots.map((slot, index) =>
        index === 2
          ? {
              ...slot,
              rarity: "Rare" as const,
              grant: { kind: "cosmetic", cosmeticId: "full-art-gary-the-gambler", cosmeticRarity: "Epic" as const },
            }
          : slot,
      ),
    };
    render(<PackScene {...props({ opened: last, batch: [openedPack(), last], left: 0 })} />);
    advance(PACK_TEAR_MS);
    advance(PACK_DEAL_MS);
    for (const index of [0, 1, 3, 4, 2]) fireEvent.click(screen.getByTestId(T.flip(index)));
    // Every card is up, but the turn keeps its slot: no haul, no heap, and no Done that would skip them.
    advance(PACK_RARE_TURN_MS - 1);
    expect(screen.getByTestId(T.slot(2)).querySelector(".pack-slot__white")).not.toBeNull();
    expect(screen.queryByTestId(T.haul)).toBeNull();
    expect(screen.queryByTestId(T.heap)).toBeNull();
    expect(screen.queryByTestId(T.done)).toBeNull();
    expect(screen.queryByTestId(grantTestid.scene)).toBeNull();
    // It cools: the roll opens with the haul, and the heap has not spent any of its beat.
    advance(1);
    expect(screen.getByTestId(grantTestid.scene)).toBeInTheDocument();
    expect(screen.getByTestId(T.haul)).toHaveAttribute("data-heaped", "true");
    advance(PACK_HEAP_MS);
    expect(screen.queryByTestId(T.heap), "the heap waits for the roll").not.toBeNull();
    fireEvent.click(screen.getByTestId(grantTestid.scene));
    expect(screen.queryByTestId(grantTestid.scene)).toBeNull();
    advance(PACK_HEAP_MS - 1);
    expect(screen.queryByTestId(T.heap), "a whole beat of its own").not.toBeNull();
    advance(1);
    expect(screen.queryByTestId(T.heap)).toBeNull();
    expect(screen.queryByTestId(grantTestid.scene), "the roll plays once").toBeNull();
  });

  it("R10191000 a Rare whose finish was refused comes back cooled", () => {
    // `onNext` steps nothing here, as when another spend went out meanwhile.
    torn({ opened: singleRarity("Rare"), left: 1 });
    for (let index = 0; index < PACK_SLOTS; index += 1) fireEvent.click(screen.getByTestId(T.flip(index)));
    fireEvent.click(screen.getByTestId(T.next));
    expect(screen.queryByTestId(T.stamp(0))).toBeNull();
    advance(PACK_DISSOLVE_MS);
    for (let index = 0; index < PACK_SLOTS; index += 1) expect(screen.getByTestId(T.stamp(index))).toHaveTextContent("NEW");
  });

  it("R10191000 reduced motion shows no heap and no turn, only a still outline", () => {
    writeSettings({ reduceMotion: true });
    const opened = singleRarity("Rare");
    render(<PackScene {...props({ opened })} />);
    for (let index = 0; index < PACK_SLOTS; index += 1) {
      expect(screen.getByTestId(T.slot(index))).not.toHaveAttribute("data-rare-turn");
    }
    for (let index = 0; index < PACK_SLOTS; index += 1) {
      expect(screen.getByTestId(T.slot(index)).querySelector(".pack-slot__new"), `slot ${String(index)}`).not.toBeNull();
    }
    cleanup();

    const first = openedPack();
    const second = openedPack();
    const scene = props({ opened: first, batch: [first, second], left: 1 });
    const { rerender } = render(<PackScene {...scene} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    expect(screen.getByTestId(T.haul)).toBeInTheDocument();
    expect(screen.queryByTestId(T.heap), "reduced motion never shows it").toBeNull();
    // Restoring motion with the haul up starts none.
    writeSettings({ reduceMotion: false });
    rerender(<PackScene {...scene} />);
    expect(screen.queryByTestId(T.heap)).toBeNull();
    expect(screen.getByTestId(T.haul)).toBeInTheDocument();
  });

  it("R10191000 every face-down back grows under the pointer and the focus, and Epic and above still lift", () => {
    expect(PACK_SLOT_HOVER_SCALE).toBe(1.04);
    const css = readSheet("packs.css");
    expect(css).toMatch(/\.pack-slot__back:hover,\s*\.pack-slot__back:focus-visible\s*\{\s*transform:\s*scale\(var\(--pack-slot-hover-scale\)\);\s*\}/);
    for (const rarity of ["Epic", "Legendary", "Mythic"]) {
      expect(css, rarity).toContain(`.pack-slot__back[data-glow="${rarity}"]:hover`);
      expect(css, rarity).toContain(`.pack-slot__back[data-glow="${rarity}"]:focus-visible`);
    }
    expect(css).toMatch(/translateY\(calc\(var\(--pack-slot-lift-px\) \* -1px\)\) scale\(var\(--pack-slot-hover-scale\)\)/);
  });
});

describe("R10190000 each set's pack swells, strains and bursts in its own way", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  /** The burst throws at the torn pack, never a reveal's or the room's motes. */
  const burstAtPack = (): FxCue[] =>
    playSpy.mock.calls
      .flatMap((call: unknown[]) => call[0] as FxCue[])
      .filter((cue) => cue.kind === "burst" && cue.at.kind === "testid" && cue.at.testid === packWrapTestid(T.object));

  it("R10190000 the tear commits its set's burst past the pack's edges", () => {
    const given = props({ pack: "Stinkyscape", error: NO_PACK });
    render(<PackScene {...given} />);
    expect(burstAtPack()).toEqual([]);

    dragTear(PACK_TEAR_COMMIT_FRACTION);
    expect(given.onTear, "the commit is the retry's spend").toHaveBeenCalledTimes(1);
    const cues = burstAtPack();
    expect(cues).toHaveLength(PACK_BURST_BY_PACK["Stinkyscape"]!.throws.length);
    for (const cue of cues) {
      expect(cue.kind).toBe("burst");
      if (cue.kind !== "burst") continue;
      expect(cue.spread, "thrown past the pack's edges").toBe("ring");
      expect(cue.delayMs, "timed to the tear the swipe left").toBeCloseTo(packBurstDelayMs(PACK_TEAR_MS * (1 - PACK_TEAR_COMMIT_FRACTION)));
    }
    expect(screen.getByTestId(packWrapTestid(T.object)), "the burst finds the swelling pack").toBeInTheDocument();
    expect(
      Number(screen.getByTestId(T.object).style.getPropertyValue("--tear-from")),
      "the swell goes on from the finger's strain",
    ).toBeCloseTo(PACK_TEAR_COMMIT_FRACTION);
  });

  it("R10190000 a refusal that lands mid-tear takes the burst back with the tear", () => {
    const given = props({ error: NO_PACK });
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} error={null} busy />);
    expect(burstAtPack(), "the retry's burst is on its way").not.toEqual([]);
    clearSpy.mockClear();
    advance(packBurstDelayMs(PACK_TEAR_MS) / 2);
    rerender(<PackScene {...given} />);
    expect(screen.getByTestId(T.pack), "resealed").toHaveAttribute("data-state", "sealed");
    expect(clearSpy, "no burst from a sealed pack").toHaveBeenCalledTimes(1);
  });

  it("R10190000 a tap past a refusal tears like the first and bursts", () => {
    const given = props({ error: NO_PACK });
    render(<PackScene {...given} />);
    expect(screen.getByTestId(T.error)).toHaveTextContent(NO_PACK);

    fireEvent.click(screen.getByTestId(T.pack));
    expect(given.onTear, "the tap is the retry's spend").toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(T.pack), "the retry tears under the finger").toHaveAttribute("data-state", "tearing");
    expect(screen.queryByTestId(T.error), "the refusal hides for the tear").toBeNull();
    expect(burstAtPack(), "the retry bursts in its pack's look").toHaveLength(PACK_BURST_BY_PACK["Core"]!.throws.length);
  });

  it("R10190000 skipped, hauled and reduced tears play no burst", () => {
    writeSettings({ reduceMotion: true });
    const still = props();
    const { rerender } = render(<PackScene {...still} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...still} opened={openedPack()} />);
    expect(screen.queryByTestId(T.object), "reduced motion shows the answer at once").toBeNull();
    expect(burstAtPack(), "the reduced tear bursts nothing").toEqual([]);
    cleanup();
    __resetSettingsForTests();

    playSpy.mockClear();
    const skipped = props();
    const skippedRender = render(<PackScene {...skipped} />);
    fireEvent.click(screen.getByTestId(T.skipAll));
    expect(skipped.onTear).toHaveBeenCalledTimes(1);
    skippedRender.rerender(<PackScene {...skipped} busy />);
    skippedRender.rerender(<PackScene {...skipped} opened={openedPack()} />);
    for (let index = 0; index < PACK_SLOTS; index += 1) expect(revealed(index), `slot ${String(index)}`).toBe(true);
    expect(burstAtPack(), "a skipped tear bursts nothing").toEqual([]);
    cleanup();

    playSpy.mockClear();
    const batch = [openedPack(), openedPack()];
    const sealed = props({ left: 1, batch });
    const sealedRender = render(<PackScene {...sealed} />);
    fireEvent.click(screen.getByTestId(T.skipHaul));
    expect(sealed.onTear, "the sealed haul asks for the batch").toHaveBeenCalledTimes(1);
    sealedRender.rerender(<PackScene {...sealed} opened={batch[0]!} />);
    expect(screen.getByTestId(T.haul), "the pack landed straight in the haul, never torn").toBeInTheDocument();
    expect(burstAtPack(), "a hauled tear bursts nothing").toEqual([]);
  });

  it("R10190000 opening to landed keeps its bound", () => {
    const slots = openedPack().slots.map((slot) => ({ ...slot, rarity: "Epic" as const, grant: { kind: "card" } as const }));
    const answered = { ...openedPack(), slots };
    const given = props();
    const { rerender } = render(<PackScene {...given} />);
    fireEvent.click(screen.getByTestId(T.pack));
    rerender(<PackScene {...given} opened={answered} />);

    advance(PACK_ALTAR_REST_MS);
    expect(screen.getByTestId(T.pack), "the rest over, the pack tears by itself").toHaveAttribute("data-state", "tearing");
    advance(PACK_TEAR_MS);
    expect(screen.getByTestId(T.slots), "the tear done, the cards fly out").toBeInTheDocument();
    advance(PACK_DEAL_MS);
    expect(screen.getByTestId(T.slots), "the flight done, the cards have landed").not.toHaveAttribute("data-dealing");
    expect(PACK_TEAR_MS + PACK_DEAL_MS, "no new stage: the tear-to-landed envelope").toBeLessThanOrEqual(1700);
  });
});
