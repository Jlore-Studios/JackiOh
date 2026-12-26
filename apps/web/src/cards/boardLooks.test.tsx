// R9235000: a card in play shows the look it wears, full art or not: a Unit's `MinionFace` and a face-up backrow
// card's compact `CardFace` draw the look's picture, carry its `data-version` and, for Set showcase, its
// `data-set-look`, and wear their set's accent; with "Default looks on the board" on they draw the card's Default look
// with no foil, finish or border. The board's own wiring is game/cosmetics.test.tsx's, the pixels e2e's
// cypress/component/full-art-board.cy.tsx. Vitest stubs CSS, so the stylesheets' rules are read as text.

import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { resetFxSettingsForTests } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, emptySide, unit } from "../test/fixtures.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { readSheet, setReducedMotion } from "../test/setup.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";
import { COSMETIC_LEVELS } from "../wire/generated/cosmetics.ts";
import { CardFace } from "./CardFace.tsx";
import { cosmeticsOf, resetCosmeticsForTests, writeCardFullArt, writeCardLevel, writeCardPick, writeCosmetics, type CosmeticId, type CosmeticKind } from "./cosmetics.ts";
import { showcaseFamilyOf } from "./art/pictures.ts";
import { MinionFace } from "./MinionFace.tsx";
import { faceModel } from "./model.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "./settings.ts";
import {
  DEFAULT_VARIANT,
  VERSION_ALT_ART_ID,
  VERSION_COMIC_ID,
  VERSION_EXTENDED_ART_ID,
  VERSION_NEON_ID,
  VERSION_SET_SHOWCASE_ID,
  artPictureOf,
  defaultLookOf,
  isFullBleed,
  lookOfLevel,
} from "./versions.ts";

const DEFS = Object.values(CATALOG);
/** The owner's example: Trigor, a Rare Unit of Training Grounds. */
const TRIGOR = "traininggrounds-025";

/** Every level of a variant but the Default that is not full art and is offered on a Unit: the ones the board dropped. */
const LEVELS = Object.entries(COSMETIC_LEVELS)
  .filter(([id, level]) => level.variant !== DEFAULT_VARIANT && !isFullBleed(lookOfLevel(id).version))
  .map(([id]) => id)
  .filter((id) => (COSMETIC_OFFERS[id] ?? []).some((card) => CATALOG[card]?.type === "Unit"));

function defOf(id: string) {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`no ${id}`);
  return def;
}

/** A card of `wanted` offered `level`: Trigor first, then the earlier rarities. */
function offered(level: string, wanted: (type: string) => boolean): string {
  const cards = (COSMETIC_OFFERS[level] ?? []).filter((id) => wanted(CATALOG[id]?.type ?? ""));
  const rank = (id: string): number => (id === TRIGOR ? 0 : ["Rare", "Common", "Epic"].indexOf(defOf(id).rarity) + 1 || 9);
  const found = [...cards].sort((a, b) => rank(a) - rank(b))[0];
  if (found === undefined) throw new Error(`nothing wears ${level}`);
  return found;
}

type Drawn = { radiant?: boolean; defaultLooks?: boolean; worn?: boolean };

/** `id` as a Unit in play, the viewer's own. */
function minionOf(id: string, { radiant = false, defaultLooks = false, worn = true }: Drawn = {}): HTMLElement {
  const u = unit("p1", { defId: id, radiant });
  const face = faceModel({ defId: id, def: defOf(id), radiant, live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords } });
  const { container } = render(<MinionFace face={face} unit={u} worn={worn} defaultLooks={defaultLooks} />);
  return faceIn(container);
}

/** `id` as a face-up backrow card (`onBoard`), or a picker's tile when not. */
function compactOf(id: string, { radiant = false, defaultLooks = false, worn = true, onBoard = true }: Drawn & { onBoard?: boolean } = {}): HTMLElement {
  const face = faceModel({ defId: id, def: defOf(id), radiant });
  const { container } = render(<CardFace face={face} layout="compact" worn={worn} onBoard={onBoard} defaultLooks={defaultLooks} />);
  return faceIn(container);
}

function faceIn(container: HTMLElement): HTMLElement {
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error("no face");
  return cf;
}

function pictureOf(cf: HTMLElement): string | null {
  return cf.querySelector(".cf-art")?.getAttribute("data-art-picture") ?? null;
}

function expectWears(cf: HTMLElement, id: string, level: string, where: string): void {
  const version = lookOfLevel(level).version ?? "";
  const picture = artPictureOf(version, defOf(id).set);
  expect(cf.getAttribute("data-version"), where).toBe(version);
  expect(pictureOf(cf), where).toBe(picture === "normal" ? null : picture);
  expect(cf.getAttribute("data-set-look"), where).toBe(version === VERSION_SET_SHOWCASE_ID ? showcaseFamilyOf(defOf(id).set) : null);
}

function item(kind: CosmeticKind): CosmeticId {
  const found = cosmeticsOf(kind).find((cosmetic) => !cosmetic.default);
  if (found === undefined) throw new Error(`no ${kind} item`);
  return found.id;
}

beforeEach(() => {
  localStorage.clear();
  resetCosmeticsForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

afterEach(() => {
  cleanup();
  resetCosmeticsForTests();
  localStorage.clear();
  setReducedMotion(false);
  __resetSettingsForTests();
  resetFxSettingsForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

describe("R9235000 a card in play wears its look", () => {
  it("R9235000 a Rare Unit in play draws each offered non-full-art variant's picture and data-version, base and Radiant", () => {
    expect(LEVELS).toContain(VERSION_ALT_ART_ID);
    expect(LEVELS).toContain(VERSION_NEON_ID);
    expect(defOf(TRIGOR).rarity).toBe("Rare");
    expect((COSMETIC_OFFERS[VERSION_NEON_ID] ?? []).includes(TRIGOR)).toBe(true);
    for (const level of LEVELS) {
      const id = offered(level, (type) => type === "Unit");
      writeCardLevel(id, level);
      for (const radiant of [false, true]) {
        const where = `${level} on ${id} ${radiant ? "Radiant" : "base"}`;
        const cf = minionOf(id, { radiant });
        expectWears(cf, id, level, where);
        // The band under the art is a full art's alone.
        expect(cf.getAttribute("data-full-art"), where).toBeNull();
        cleanup();
      }
      writeCardLevel(id, null);
    }
  });

  it("R9235000 a face-up backrow card does too, with no cutout, near layer or pixel name", () => {
    let drawn = 0;
    for (const level of LEVELS) {
      if (!(COSMETIC_OFFERS[level] ?? []).some((card) => CATALOG[card]?.type !== "Unit")) continue;
      const id = offered(level, (type) => type !== "Unit");
      writeCardLevel(id, level);
      for (const radiant of [false, true]) {
        const where = `${level} on ${id} ${radiant ? "Radiant" : "base"}`;
        const cf = compactOf(id, { radiant });
        expectWears(cf, id, level, where);
        expect(cf.querySelector(".cf-art--cutout"), where).toBeNull();
        expect(cf.querySelector(".cf-immersive"), where).toBeNull();
        expect(cf.querySelector("[data-pixel-name]"), where).toBeNull();
        // Its window keeps its shape: Extended art lays no picture across it.
        expect(cf.querySelector(".cf-art")?.classList.contains("cf-art--full"), where).toBe(cf.getAttribute("data-art-first") === "true");
        drawn += 1;
        cleanup();
      }
      writeCardLevel(id, null);
    }
    expect(drawn).toBeGreaterThan(10);
  });

  it("R9235000 a compact face not in play wears no version", () => {
    const id = offered(VERSION_ALT_ART_ID, (type) => type !== "Unit");
    writeCardLevel(id, VERSION_ALT_ART_ID);
    const cf = compactOf(id, { onBoard: false });
    expect(cf.getAttribute("data-version")).toBeNull();
    expect(pictureOf(cf)).toBeNull();
  });

  it("R9235000 a card wearing no look, a default Legendary among them, names no version", () => {
    const legendary = DEFS.find((def) => def.type === "Unit" && def.rarity === "Legendary" && defaultLookOf(def.id) === VERSION_EXTENDED_ART_ID);
    const backrow = DEFS.find((def) => def.type !== "Unit" && def.rarity === "Legendary" && defaultLookOf(def.id) === VERSION_EXTENDED_ART_ID);
    if (legendary === undefined || backrow === undefined) throw new Error("no Legendary with the Extended art default");
    for (const cf of [minionOf(legendary.id), minionOf(TRIGOR), compactOf(backrow.id)]) {
      expect(cf.getAttribute("data-version")).toBeNull();
      expect(cf.getAttribute("data-set-look")).toBeNull();
      expect(pictureOf(cf)).toBeNull();
    }
  });

  it("R9235000 an Infinite Assault Unit in play wears the glitch accent, base and Radiant", () => {
    const assault = DEFS.find((def) => def.type === "Unit" && def.set === "Infinite Assault");
    if (assault === undefined) throw new Error("no Infinite Assault Unit");
    for (const radiant of [false, true]) {
      for (const defaultLooks of [false, true]) {
        // The accent is the set's printing, not a cosmetic, so it stays with Default looks on.
        expect(minionOf(assault.id, { radiant, defaultLooks }).getAttribute("data-set-accent")).toBe("glitch");
        cleanup();
      }
    }
    expect(minionOf(TRIGOR).getAttribute("data-set-accent")).toBeNull();
    // The edges are drawn over a Unit's picture, never a full-art or art-first face's.
    expect(readSheet("src/cards/setmark.css")).toContain(
      '.cf[data-layout="minion"][data-set-accent="glitch"]:not([data-full-art="true"], [data-art-first="true"]) .cf-portrait::before',
    );
  });

  it("R9235000 Default looks draws the default look with no foil, finish or border", () => {
    const bare = (cf: HTMLElement, where: string): void => {
      for (const attribute of ["data-cosmetic-foil", "data-finish", "data-frame"]) expect(cf.getAttribute(attribute), `${where} ${attribute}`).toBeNull();
    };
    const picked = (id: string): void => {
      for (const kind of ["foil", "finish", "border"] as const) writeCardPick(id, kind, item(kind));
    };

    // A Common wearing Alt art.
    const common = (COSMETIC_OFFERS[VERSION_ALT_ART_ID] ?? []).find((id) => CATALOG[id]?.type === "Unit" && CATALOG[id]?.rarity === "Common");
    if (common === undefined) throw new Error("no Common offered Alt art");
    picked(common);
    writeCardLevel(common, VERSION_ALT_ART_ID);
    expect(minionOf(common).getAttribute("data-frame")).not.toBeNull();
    cleanup();
    const plain = minionOf(common, { defaultLooks: true });
    expect(plain.getAttribute("data-version")).toBeNull();
    expect(pictureOf(plain)).toBeNull();
    bare(plain, common);
    cleanup();

    // A Legendary's Default is Extended art, which names no version on the board.
    const legendary = (COSMETIC_OFFERS[VERSION_ALT_ART_ID] ?? []).find((id) => CATALOG[id]?.type === "Unit" && CATALOG[id]?.rarity === "Legendary");
    if (legendary === undefined) throw new Error("no Legendary offered Alt art");
    picked(legendary);
    writeCardLevel(legendary, VERSION_ALT_ART_ID);
    expect(minionOf(legendary).getAttribute("data-version")).toBe(VERSION_ALT_ART_ID);
    cleanup();
    const legendaryPlain = minionOf(legendary, { defaultLooks: true });
    expect(legendaryPlain.getAttribute("data-version")).toBeNull();
    expect(pictureOf(legendaryPlain)).toBeNull();
    bare(legendaryPlain, legendary);
    cleanup();

    // A Mythic's Default is Full art while Full-art cards is on, and the normal face while it is off.
    const mythic = DEFS.find((def) => def.type === "Unit" && def.rarity === "Mythic" && isFullBleed(defaultLookOf(def.id)) && (COSMETIC_OFFERS[VERSION_ALT_ART_ID] ?? []).includes(def.id));
    if (mythic === undefined) throw new Error("no Mythic Unit offered Alt art");
    picked(mythic.id);
    writeCardLevel(mythic.id, VERSION_ALT_ART_ID);
    for (const fullArt of [true, false]) {
      writeCardSettings({ fullArt });
      const cf = minionOf(mythic.id, { defaultLooks: true });
      expect(cf.getAttribute("data-full-art"), String(fullArt)).toBe(fullArt ? "true" : null);
      expect(cf.getAttribute("data-version"), String(fullArt)).toBe(fullArt ? defaultLookOf(mythic.id) : null);
      expect(pictureOf(cf), String(fullArt)).toBeNull();
      bare(cf, mythic.id);
      cleanup();
    }
    writeCardSettings({ fullArt: true });

    // A full-art card below Mythic (R2655001) draws its normal face: that is what Default names.
    writeCardFullArt("core-004", true);
    expect(minionOf("core-004").getAttribute("data-full-art")).toBe("true");
    cleanup();
    expect(minionOf("core-004", { defaultLooks: true }).getAttribute("data-full-art")).toBeNull();
    cleanup();

    // A backrow card too.
    const trap = offered(VERSION_ALT_ART_ID, (type) => type !== "Unit");
    picked(trap);
    writeCardLevel(trap, VERSION_ALT_ART_ID);
    const set = compactOf(trap, { defaultLooks: true });
    expect(set.getAttribute("data-version")).toBeNull();
    expect(pictureOf(set)).toBeNull();
    bare(set, trap);
  });

  it("R9235000 Default looks draws a launched Starship in the standard look", () => {
    const hull = "stinkyscape-t-dormant-starship";
    const ship = unit("p1", { instanceId: "mine", defId: hull, starship: { pieces: [{ defId: "stinkyscape-058" }], name: "Frontier's Promise", launched: 1 } });
    const view = baseView({ you: emptySide("p1", { units: [null, ship, null, null, null] }) });
    writeCosmetics({ starshipHull: "starship-hull-scout" });
    const designOf = (boardDefaultLooks: boolean): string | null => {
      writeCardSettings({ boardDefaultLooks });
      const board = renderBoard(view, { wearCosmetics: true });
      const design = board.querySelector('[data-testid="card-mine"] .cf-art')?.getAttribute("data-art-design") ?? null;
      cleanup();
      return design;
    };
    expect(designOf(false)).toBe("scout");
    const standard = designOf(true);
    expect(standard).not.toBeNull();
    expect(standard).not.toBe("scout");
  });

  it("R9235000 an animated look on the board takes a motion slot and holds still under reduced motion", () => {
    const level = "version-neon-animated";
    writeCardLevel(TRIGOR, level);
    const cf = minionOf(TRIGOR);
    expect(cf.getAttribute("data-version")).toBe(VERSION_NEON_ID);
    expect(cf.getAttribute("data-art-motion")).toBe("animated");
    cleanup();
    for (const still of [() => writeSettings({ reduceMotion: true }), () => setReducedMotion(true)]) {
      still();
      expect(minionOf(TRIGOR).getAttribute("data-art-motion")).toBe("static");
      cleanup();
      __resetSettingsForTests();
      setReducedMotion(false);
    }
    // Default looks on, the card's animated look is not worn at all.
    expect(minionOf(TRIGOR, { defaultLooks: true }).getAttribute("data-art-motion")).toBeNull();
  });

  it("R9235000 a look's name colours never reach a Unit's plate", () => {
    const { rules } = parseSheet(readSheet("src/cards/cards.css"));
    /** The classes, attributes and pseudo-classes a selector names: its specificity's middle figure (`:not` counting what it holds). */
    const weight = (selector: string): number => (selector.replaceAll(":not(", "(").match(/\.[\w-]+|\[[^\][]*\]|:hover|:focus-within/g) ?? []).length;
    /** The rules that ink a board name under a look: its version's or its set look's. */
    const looks = rules.flatMap(({ selectors, decls }) =>
      decls.has("color") || decls.has("text-shadow") ? selectors.filter((s) => /\[data-(version|set-look)=/.test(s) && s.endsWith(".card-name")) : [],
    );
    expect(looks.length).toBeGreaterThan(3);
    const plate = '.cf[data-layout="minion"][data-version] .card-name.card-name-compact-translucent';
    const hover = ".cf[data-layout][data-card-type][data-version] .card-name.card-name-hover";
    for (const override of [plate, hover]) {
      const rule = rules.find((entry) => entry.selectors.includes(override));
      expect(rule?.decls.get("text-shadow"), override).toBe("var(--cf-name-split, var(--cf-outline))");
      for (const look of looks) expect(weight(override), `${override} over ${look}`).toBeGreaterThan(weight(look));
    }
    expect(rules.find((entry) => entry.selectors.includes(plate))?.decls.get("color")).toBe("var(--pal-white)");

    // And they are the rules of the plates a comic Unit and a comic Unit's hover plate draw.
    writeCardLevel(TRIGOR, null);
    const comic = offered(VERSION_COMIC_ID, (type) => type === "Unit");
    writeCardLevel(comic, VERSION_COMIC_ID);
    expect(minionOf(comic).querySelector(".card-name")?.matches(plate)).toBe(true);
    cleanup();
    writeCardSettings({ boardNames: "never" });
    expect(minionOf(comic).querySelector(".card-name")?.matches(hover)).toBe(true);
  });
});
