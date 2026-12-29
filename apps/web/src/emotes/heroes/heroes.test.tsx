// #10040's heroes (R10040001, R10040002): each has a card, a look, five lines and a registry entry; only a Legendary or
// Mythic one has an entrance, only a Mythic one dresses its plate and changes face, and none moves the plate.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import type { GameEventType, PlayerView, PortraitId } from "@jackioh/shared";

import { DEALT_PORTRAIT_IDS, PORTRAIT_IDS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { loadSoundTables } from "../../audio/soundTablesLoader.ts";
import { writeCardSettings } from "../../cards/settings.ts";
import Hero from "../../game/Hero.tsx";
import { testid } from "../../game/contract.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { withCatalog } from "../../test/board.tsx";
import { baseView, emptySide } from "../../test/fixtures.ts";
import { COSMETICS } from "../../wire/generated/cosmetics.ts";
import { portraitCosmeticId } from "../portraitCosmetic.ts";
import { emoteShowInfo } from "../play.ts";
import { PortraitArt } from "../PortraitArt.tsx";
import { PORTRAIT_LOOKS } from "../portraitLook.ts";
import { portraitDefs } from "../portraits.ts";
import { hasEntrance, HERO_BUSTS, heroRarity, isMythicHero } from "./index.ts";

const NEW_HEROES = PORTRAIT_IDS.filter((id) => !(DEALT_PORTRAIT_IDS as readonly PortraitId[]).includes(id));
const ENTRANCE_MS = 1000;

beforeAll(async () => {
  await loadSoundTables();
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  __resetSettingsForTests();
  writeCardSettings({ opponentCosmetics: true });
});

type GameResult = NonNullable<PlayerView["result"]>;
type Board = { portrait: PortraitId; side?: "you" | "opponent"; animating?: GameEventType; result?: GameResult | null; entranceMs?: number; legal?: boolean };

function hero({ portrait, side = "you", animating, result = null, entranceMs, legal = false }: Board): HTMLElement {
  const id = testid.hero(side);
  render(
    withCatalog(
      <Hero
        view={baseView({ result })}
        side={side}
        portrait={portrait}
        entranceMs={entranceMs}
        animating={new Map(animating === undefined ? [] : [[id, animating]])}
        highlight={{ legal: new Set(legal ? [id] : []), selected: new Set() }}
      />,
    ),
  );
  return screen.getByTestId(id);
}

const mood = (): string | null => document.querySelector(".hero-bust")?.getAttribute("data-mood") ?? null;

describe("R10040001 the roster", () => {
  it("R10040001 every hero has a portrait, a look, five lines and a registry entry", () => {
    expect(NEW_HEROES).toHaveLength(12);
    const lines = new Set<string>();
    for (const id of PORTRAIT_IDS) {
      expect(portraitDefs()[id].def.name, id).not.toBe("");
      expect(PORTRAIT_LOOKS[id], id).toBeDefined();
      expect(COSMETICS.filter((cosmetic) => cosmetic.id === portraitCosmeticId(id) && cosmetic.kind === "portrait"), id).toHaveLength(1);
      for (const emote of VOICE_EMOTE_IDS) {
        const { text } = emoteShowInfo(id, emote);
        expect(text, `${id}'s ${emote}`).toMatch(/[a-z]/i);
        lines.add(String(text));
      }
      const { container, unmount } = render(<PortraitArt portrait={id} />);
      expect(container.querySelector(NEW_HEROES.includes(id) ? ".hero-bust svg path" : ".cf-art--oval"), id).not.toBeNull();
      unmount();
    }
    expect(lines.size, "no hero says another's line").toBe(PORTRAIT_IDS.length * VOICE_EMOTE_IDS.length);
  });

  it("R10040001 the twelve are six Epic, four Legendary and two Mythic, each with a bust no other has", () => {
    const count = (rarity: string): number => NEW_HEROES.filter((id) => heroRarity(id) === rarity).length;
    expect([count("Epic"), count("Legendary"), count("Mythic")]).toEqual([6, 4, 2]);
    expect(new Set(NEW_HEROES.map((id) => HERO_BUSTS[id])).size).toBe(NEW_HEROES.length);
  });
});

describe("R10040002 what a rarity shows", () => {
  it("R10040002 a Legendary or Mythic portrait moves and has an entrance; an Epic one does neither", () => {
    for (const id of NEW_HEROES) {
      const showy = heroRarity(id) !== "Epic";
      expect(hasEntrance(id), id).toBe(showy);
      hero({ portrait: id, entranceMs: ENTRANCE_MS });
      expect(document.querySelector(".hero-bust")?.hasAttribute("data-move"), id).toBe(showy);
      expect(screen.queryByTestId("hero-entrance") !== null, id).toBe(showy);
      expect(screen.queryByTestId("hero-dressing") !== null, id).toBe(isMythicHero(id));
      cleanup();
    }
  });

  it("R10040002 an entrance is there only while the opening deal runs", () => {
    hero({ portrait: "ky" });
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
  });

  it("R10040002 only a Mythic hero changes face on a hit, a win and a loss", () => {
    const states: [Omit<Board, "portrait">, string | null][] = [
      [{}, null],
      [{ animating: "damage" }, "hurt"],
      [{ animating: "healthLost" }, "hurt"],
      [{ animating: "healed" }, null],
      [{ result: { winner: "p1", reason: "hero-death" } }, "won"],
      [{ result: { winner: "p2", reason: "hero-death" } }, "out"],
      [{ result: { winner: "draw", reason: "hero-death" } }, null],
      [{ side: "opponent", result: { winner: "p2", reason: "hero-death" } }, "won"],
      // The last blow is a hit before it is a loss.
      [{ animating: "damage", result: { winner: "p2", reason: "hero-death" } }, "hurt"],
    ];
    for (const id of NEW_HEROES) {
      for (const [state, expected] of states) {
        hero({ portrait: id, ...state });
        expect(mood(), `${id} ${JSON.stringify(state)}`).toBe(isMythicHero(id) ? expected : null);
        cleanup();
      }
    }
  });

  it("R10040002 no entrance under Reduce motion or Low graphics", () => {
    for (const setting of [{ reduceMotion: true }, { lowGraphics: true }]) {
      writeSettings(setting);
      hero({ portrait: "zephrys", entranceMs: ENTRANCE_MS });
      expect(screen.queryByTestId("hero-entrance"), JSON.stringify(setting)).toBeNull();
      cleanup();
      __resetSettingsForTests();
    }
  });

  it("R10040002 with opponents' cosmetics off theirs shows its portrait alone, and yours is unchanged", () => {
    writeCardSettings({ opponentCosmetics: false });
    const theirs = hero({ portrait: "yile", side: "opponent", entranceMs: ENTRANCE_MS });
    expect(theirs.querySelector('[data-portrait-art="yile"]')).not.toBeNull();
    expect(screen.queryByTestId("hero-dressing")).toBeNull();
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
    cleanup();
    hero({ portrait: "yile", entranceMs: ENTRANCE_MS });
    expect(screen.getByTestId("hero-dressing")).toBeInTheDocument();
    expect(screen.getByTestId("hero-entrance")).toBeInTheDocument();
  });

  it("R10040002 a Jade Beauty wears no dressing and no entrance", () => {
    render(withCatalog(<Hero view={baseView({ you: emptySide("p1", { jadeBeauty: true }) })} side="you" portrait="ky" entranceMs={ENTRANCE_MS} />));
    expect(screen.queryByTestId("hero-dressing")).toBeNull();
    expect(screen.queryByTestId("hero-entrance")).toBeNull();
  });
});
