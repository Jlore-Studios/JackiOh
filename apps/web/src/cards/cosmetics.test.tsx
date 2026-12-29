// R1295000: the card cosmetics a player's own cards wear, the Collection's account tiles (R1579000)
// and the stylesheet's two promises: no border in the Radiant gold, and every foil still under
// reduced motion. Vitest stubs CSS imports, so the sheets are read as text (foil.test.ts does the
// same for cards.css). R1953001: a face wears its card's own picks or its kinds' defaults.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { FLEET_TRACK_LEVELS, PROFICIENCY_LEVELS } from "@jackioh/server-config";

import AccountCosmeticTiles from "../collection/AccountCosmeticTiles.tsx";
import { CosmeticLook } from "../collection/CosmeticLook.tsx";
import { collectionTestid } from "../collection/collection.ts";
import { hasEntrance } from "../emotes/heroes/index.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { SETTINGS_GROUPS } from "../settings/groups.ts";
import { SETTINGS_SLOTS } from "../settings/slots.ts";
import { MatchCardsContext } from "../game/catalog.ts";
import { resetSettings } from "../settings/store.ts";
import { docked, fusedDef, fusedInto, unit } from "../test/fixtures.ts";
import { CardFace } from "./CardFace.tsx";
import {
  COSMETIC_FOIL_ANIMATED_MAX,
  FULL_ART_FINISH_OPACITY,
  RADIANT_GOLD_HUE_MAX_DEG,
  RADIANT_GOLD_HUE_MIN_DEG,
  RADIANT_GOLD_LIGHTNESS_MAX,
  RADIANT_GOLD_LIGHTNESS_MIN,
  RADIANT_GOLD_SATURATION_MIN,
} from "./constants.ts";
import {
  CARD_PICKS_SETTINGS_KEY,
  CARD_SLOT_KINDS,
  COSMETICS_SETTINGS_KEY,
  DECK_SLOT_KINDS,
  DEFAULT_CARD_COSMETICS,
  MOVING_FINISHES_AND_BORDERS,
  STARSHIP_SLOT_KINDS,
  cosmeticsOf,
  deckCosmeticPatch,
  deckCosmeticsOf,
  earnedOnly,
  isCardPicksUnsaved,
  isChaseCosmetic,
  isCosmeticsUnsaved,
  normalizeCosmetics,
  pickedDeckCosmetics,
  readCardPicks,
  readCosmetics,
  resetCosmeticsForTests,
  resolveCosmetic,
  resolveDeckCosmetic,
  retryCardPicksPersist,
  retryCosmeticsPersist,
  useCosmetics,
  wornCosmetics,
  wornDeckCosmetics,
  writeCardFullArt,
  writeCardPick,
  subscribeCosmetics,
  subscribeCosmeticsUnsaved,
  writeCosmetics,
  type CardSlotKind,
  type CosmeticId,
  type CosmeticKind,
} from "./cosmetics.ts";
import { FullArtOwned, OwnCopy, artMotionOf } from "./fullArt.ts";
import {
  VERSION_ALT_FULL_ART_ID,
  VERSION_ALT_FULL_ART_SIGNED_ID,
  VERSION_ANIMATED_ID,
  VERSION_FULL_ART_ID,
  VERSION_FULL_ART_SIGNED_ID,
  VERSION_IMMERSIVE_ID,
  VERSION_OUT_OF_FRAME_ID,
  VERSION_PRISMATIC_ID,
  VERSION_SET_SHOWCASE_ID,
  VERSION_SKETCH_FULL_ART_SIGNED_ID,
  isFullBleed,
  lookOfLevel,
  offeredOn,
} from "./versions.ts";
import { FULL_ART_MOTION, artMotionFor, particleMarkup } from "./art/motion.ts";
import * as pictures from "./art/pictures.ts";
import { COMIC_DOT_OPACITY, COMIC_INK, COMIC_LEVELS, PIXEL_LEVELS, SKETCH_INK, SKETCH_PAPER, comicSvg, pixelSvg, sketchSvg, type ShowcaseFamily } from "./art/pictures.ts";
import { PIXEL_NAME_INK, PIXEL_NAME_SHADOW } from "./pixelName.ts";
import { CardDetail } from "./inspect/CardDetail.tsx";
import { HoverPreview } from "./inspect/HoverPreview.tsx";
import { InspectSheet } from "./inspect/InspectSheet.tsx";
import { closeInspect } from "./inspect/store.ts";
import { INSPECT_FACE, INSPECT_FACE_BASE, INSPECT_FACE_RADIANT } from "./inspect/testids.ts";
import { MinionFace } from "./MinionFace.tsx";
import { faceModel, type FaceModel } from "./model.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "./settings.ts";
import { faceLoops } from "../profile/FaceArt.tsx";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";
import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";
import { COSMETICS } from "../wire/generated/cosmetics.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

/** A stylesheet as text, comments stripped, so a comment naming a selector proves nothing. */
function sheet(name: string): string {
  return readFileSync(join(HERE, name), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
}

const cosmeticsCss = sheet("cosmetics.css");
const cardsCss = sheet("cards.css");
const setmarkCss = sheet("setmark.css");
const tableCss = readFileSync(join(HERE, "..", "game", "table.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const heroesCss = readFileSync(join(HERE, "..", "emotes", "heroes", "heroes.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const collectedCss = readFileSync(join(HERE, "..", "emotes", "collected.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const collectionCss = readFileSync(join(HERE, "..", "collection", "collection.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The balanced `{ … }` block of `css` opened at `open`, inner text without the braces. */
function blockFrom(css: string, open: number): string {
  let depth = 0;
  for (let i = open; i < css.length; i += 1) {
    if (css[i] === "{") depth += 1;
    else if (css[i] === "}") {
      depth -= 1;
      if (depth === 0) return css.slice(open + 1, i);
    }
  }
  throw new Error("unbalanced braces");
}

/** What wears a table: the duel's board, and Battlegrounds' lanes (R9962002). */
const MAT = ":is(.field, .bg-mat)";

/** The inner text of the first rule of `css` whose selector `pattern` matches. */
function ruleBody(css: string, pattern: RegExp): string {
  const match = pattern.exec(css);
  expect(match, `no rule matches ${String(pattern)}`).not.toBeNull();
  return blockFrom(css, css.indexOf("{", match?.index ?? 0));
}

/** Every rule of `css` (at any depth) as its selector and body, outermost blocks included. */
function rules(css: string): { selector: string; body: string; at: number }[] {
  const out: { selector: string; body: string; at: number }[] = [];
  let start = 0;
  for (let i = 0; i < css.length; i += 1) {
    if (css[i] === "{") {
      out.push({ selector: css.slice(start, i).trim(), body: blockFrom(css, i), at: i });
      start = i + 1;
    } else if (css[i] === "}" || css[i] === ";") start = i + 1;
  }
  return out;
}

/**
 * The property names `body` sets, as `/([a-z-]+)\s*:/g` names them (#4009: the name plus optional
 * whitespace before `:` scans super-linearly on long runs); `extra` holds further name characters
 * (`styles` below reads `[a-z0-9-]` names).
 */
function propertyNames(body: string, extra = ""): (string | undefined)[] {
  const names: (string | undefined)[] = [];
  let at = 0;
  while (at < body.length) {
    const colon = body.indexOf(":", at);
    if (colon === -1) return names;
    let start = colon;
    while (start > 0 && /\s/.test(body.charAt(start - 1))) start--;
    let name = start;
    while (name > 0 && (/[a-z-]/.test(body.charAt(name - 1)) || extra.includes(body.charAt(name - 1)))) name--;
    if (name < start) names.push(body.slice(name, start));
    at = colon + 1;
  }
  return names;
}

/** The rules of `css` inside its motion gates (the Collection's sheet has two). */
function gatedRules(css: string): { selector: string; body: string }[] {
  const gates = [...css.matchAll(/@media \(prefers-reduced-motion: no-preference\)\s*\{/g)];
  expect(gates.length).toBeGreaterThan(0);
  return gates.flatMap((gate) => rules(blockFrom(css, (gate.index ?? 0) + gate[0].length - 1)));
}

/** A hex color's hue in degrees and saturation and lightness from 0 to 1. */
function hsl(hex: string): { h: number; s: number; l: number } {
  const digits = hex.length <= 4 ? [...hex].map((digit) => digit + digit).join("") : hex;
  const [r, g, b] = [0, 2, 4].map((at) => parseInt(digits.slice(at, at + 2), 16) / 255) as [number, number, number];
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return { h: 0, s: 0, l };
  const s = d / (1 - Math.abs(2 * l - 1));
  const sector = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: sector * 60, s, l };
}

function inRadiantGold(hex: string): boolean {
  const { h, s, l } = hsl(hex);
  return (
    h >= RADIANT_GOLD_HUE_MIN_DEG &&
    h <= RADIANT_GOLD_HUE_MAX_DEG &&
    s >= RADIANT_GOLD_SATURATION_MIN &&
    l >= RADIANT_GOLD_LIGHTNESS_MIN &&
    l <= RADIANT_GOLD_LIGHTNESS_MAX
  );
}

/** Every `#…` color in `text`, without its `#`; a length no color has fails the test. */
function hexes(text: string): string[] {
  const found = [...text.matchAll(/#([0-9a-fA-F]+)\b/g)].map((match) => match[1] ?? "");
  for (const hex of found) expect([3, 4, 6, 8], `#${hex}`).toContain(hex.length);
  return found;
}

/** palette.css's `--pal-*` colors by name: what a `var(--pal-…)` in a rule draws. */
const PALETTE = new Map(
  [...readFileSync(join(HERE, "..", "palette.css"), "utf8").matchAll(/(--pal-[a-z0-9-]+):\s*(#[0-9a-fA-F]+)/g)].map((match) => [match[1] ?? "", match[2] ?? ""]),
);

/** Every color `body` draws: its `#…` colors and the palette colors it names, without the `#`. */
function colorsOf(body: string): string[] {
  const named = [...body.matchAll(/var\((--pal-[a-z0-9-]+)\)/g)].map((match) => {
    const hex = PALETTE.get(match[1] ?? "");
    expect(hex, match[1]).toBeDefined();
    return hex ?? "";
  });
  return [...hexes(body), ...hexes(named.join(" "))];
}

function face(defId: string, radiant = false): FaceModel {
  return faceModel({ defId, def: CATALOG[defId], radiant });
}

function firstItem(kind: CosmeticKind): CosmeticId {
  const item = cosmeticsOf(kind).find((cosmetic) => !cosmetic.default);
  if (item === undefined) throw new Error(`no ${kind} item`);
  return item.id;
}

function secondItem(kind: CosmeticKind): CosmeticId {
  const item = cosmeticsOf(kind).filter((cosmetic) => !cosmetic.default)[1];
  if (item === undefined) throw new Error(`no second ${kind} item`);
  return item.id;
}

const PICKS = { foil: firstItem("foil"), finish: firstItem("finish"), border: firstItem("border") } as const;

/** R1953001: `defId`'s own pick of each kind `picks` names, which is how a card wears a foil, finish or border. */
function wearOn(defId: string, picks: Partial<Record<CardSlotKind, CosmeticId>>): void {
  for (const kind of CARD_SLOT_KINDS) {
    const id = picks[kind];
    if (id !== undefined) writeCardPick(defId, kind, id);
  }
}

const ATTRIBUTES = ["data-cosmetic-foil", "data-cosmetic-motion", "data-finish", "data-frame"] as const;

function root(container: HTMLElement): HTMLElement {
  const found = container.querySelector<HTMLElement>(".cf");
  if (found === null) throw new Error("no face");
  return found;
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
});

describe("R1295000 the cosmetics store and how a face wears it", () => {
  it("R1295000 an unknown id resolves to its kind's default, never an error", () => {
    expect(resolveCosmetic("foil", "foil-unknown")).toBe(DEFAULT_CARD_COSMETICS.foil);
    expect(resolveCosmetic("foil", PICKS.border)).toBe(DEFAULT_CARD_COSMETICS.foil);
    expect(resolveCosmetic("border", 7)).toBe(DEFAULT_CARD_COSMETICS.border);
    expect(resolveCosmetic("finish", undefined)).toBe(DEFAULT_CARD_COSMETICS.finish);
    expect(resolveCosmetic("finish", PICKS.finish)).toBe(PICKS.finish);
    for (const kind of ["foil", "finish", "border"] as const) {
      expect(cosmeticsOf(kind)[0]?.id).toBe(DEFAULT_CARD_COSMETICS[kind]);
      expect(cosmeticsOf(kind).filter((cosmetic) => cosmetic.default)).toHaveLength(1);
    }
  });

  it("R1295000 the store keeps an id it does not know and the face draws the default", () => {
    writeCosmetics({ foil: "foil-unknown", border: PICKS.border });
    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, foil: "foil-unknown", border: PICKS.border });
    expect(JSON.parse(localStorage.getItem(COSMETICS_SETTINGS_KEY) ?? "{}")).toMatchObject({ foil: "foil-unknown" });
    resetCosmeticsForTests();
    expect(readCosmetics().foil).toBe("foil-unknown");

    wearOn("core-004", { foil: "foil-unknown" as CosmeticId, border: PICKS.border });
    const { container } = render(<CardFace face={face("core-004")} worn />);
    expect(root(container).getAttribute("data-cosmetic-foil")).toBeNull();
    expect(root(container).getAttribute("data-frame")).toBe(PICKS.border);

    expect(normalizeCosmetics({ foil: "", finish: 3, border: "b".repeat(41) })).toEqual(DEFAULT_CARD_COSMETICS);
    expect(normalizeCosmetics("junk")).toEqual(DEFAULT_CARD_COSMETICS);
  });

  it("R1295000 a face that is not worn renders as before, whatever the picks", () => {
    const before = render(
      <>
        <CardFace face={face("core-004")} />
        <MinionFace face={face("core-004")} unit={unit("p1")} />
      </>,
    ).container.innerHTML;
    cleanup();

    writeCosmetics(PICKS);
    wearOn("core-004", PICKS);
    const { container } = render(
      <>
        <CardFace face={face("core-004")} />
        <MinionFace face={face("core-004")} unit={unit("p1")} />
      </>,
    );
    const faces = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(faces).toHaveLength(2);
    for (const element of faces) {
      for (const attribute of ATTRIBUTES) expect(element.getAttribute(attribute), attribute).toBeNull();
    }
    // Instance ids aside, the markup is the markup it was.
    const strip = (html: string): string => html.replace(/u\d+/g, "u");
    expect(strip(container.innerHTML)).toBe(strip(before));
  });

  it("R1295000 the viewer's own face wears each pick on its own axis, never data-foil", () => {
    wearOn("core-004", PICKS);
    const { container } = render(
      <>
        <CardFace face={face("core-004")} worn />
        <MinionFace face={face("core-004")} unit={unit("p1")} worn />
      </>,
    );
    const faces = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(faces).toHaveLength(2);
    for (const element of faces) {
      expect(element.getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
      expect(element.getAttribute("data-cosmetic-motion")).toBe("animated");
      expect(element.getAttribute("data-finish")).toBe(PICKS.finish);
      expect(element.getAttribute("data-frame")).toBe(PICKS.border);
      // The rarity foil is untouched: a Common card has none.
      expect(element.getAttribute("data-foil")).toBe("none");
    }
  });

  it("R1295000 a Mythic face wearing its rarity foil wears no cosmetic foil; a Radiant face no foil, finish or border", () => {
    writeCardSettings({ rarityFoil: true });
    wearOn("core-096", PICKS);
    wearOn("core-004", PICKS);
    const { container } = render(
      <>
        <CardFace face={face("core-096")} worn />
        <CardFace face={face("core-004", true)} worn />
        <MinionFace face={face("core-004", true)} unit={unit("p1", { radiant: true })} worn />
      </>,
    );
    const [mythic, radiant, radiantMinion] = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(mythic?.getAttribute("data-foil")).toBe("animated");
    expect(mythic?.getAttribute("data-cosmetic-foil")).toBeNull();
    expect(mythic?.getAttribute("data-finish")).toBe(PICKS.finish);
    expect(mythic?.getAttribute("data-frame")).toBe(PICKS.border);
    for (const element of [radiant, radiantMinion]) {
      expect(element?.getAttribute("data-radiant-face")).toBe("true");
      for (const attribute of ATTRIBUTES) expect(element?.getAttribute(attribute), attribute).toBeNull();
    }
  });

  it("R2721000 a cosmetic foil shows on a Legendary and on a Mythic that wears no rarity foil", () => {
    wearOn("core-052", PICKS);
    wearOn("core-096", PICKS);
    const worn = () => {
      const { container } = render(
        <>
          <CardFace face={face("core-052")} worn />
          <CardFace face={face("core-096")} worn />
        </>,
      );
      return [...container.querySelectorAll<HTMLElement>(".cf")];
    };
    const [legendary, mythic] = worn();
    for (const element of [legendary, mythic]) {
      expect(element?.getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
      expect(element?.getAttribute("data-foil")).toBe("none");
    }
    cleanup();
    writeCardSettings({ rarityFoil: true });
    const [legendaryOn, mythicOn] = worn();
    expect(legendaryOn?.getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
    expect(legendaryOn?.getAttribute("data-foil")).toBe("none");
    expect(mythicOn?.getAttribute("data-foil")).toBe("animated");
    expect(mythicOn?.getAttribute("data-cosmetic-foil")).toBeNull();
  });

  it("R1295000 R3340000 at most COSMETIC_FOIL_ANIMATED_MAX faces move their foil, the newest first, and a freed slot passes on", () => {
    wearOn("core-004", { foil: PICKS.foil });
    const count = COSMETIC_FOIL_ANIMATED_MAX + 2;
    const hand = (to: number) => (
      <>
        {Array.from({ length: to }, (_unused, index) => (
          <span key={index} data-n={index}>
            <CardFace face={face("core-004")} worn />
          </span>
        ))}
      </>
    );
    const motions = (container: HTMLElement): string[] =>
      [...container.querySelectorAll<HTMLElement>("[data-n] > .cf")].map((element) => element.getAttribute("data-cosmetic-motion") ?? "");

    const { container, rerender } = render(hand(count));
    // R3340000: the slots go to the newest faces of a rank, so the oldest two hold still.
    expect(motions(container)).toEqual([
      "static",
      "static",
      ...Array<string>(COSMETIC_FOIL_ANIMATED_MAX).fill("animated"),
    ]);
    expect(container.querySelectorAll(`[data-cosmetic-foil="${PICKS.foil}"]`)).toHaveLength(count);

    // The newest leaves: its slot passes on at once, to the newest face without one.
    rerender(hand(count - 1));
    expect(motions(container)).toEqual(["static", ...Array<string>(COSMETIC_FOIL_ANIMATED_MAX).fill("animated")]);
  });

  it("R1295000 with Animated foil off a worn foil holds still", () => {
    wearOn("core-004", { foil: PICKS.foil });
    writeCardSettings({ animatedFoil: false });
    const { container } = render(<CardFace face={face("core-004")} worn />);
    expect(root(container).getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
    expect(root(container).getAttribute("data-cosmetic-motion")).toBe("static");
  });
});

describe("R10040000 the favorite hero in the store", () => {
  it("R10040000 a device that picked no favorite sends none", () => {
    expect(readCosmetics()).not.toHaveProperty("portrait");
    expect(writeCosmetics({ foil: "foil-none" })).not.toHaveProperty("portrait");
    expect(normalizeCosmetics({ portrait: "" })).not.toHaveProperty("portrait");
  });

  it("R10040000 the favorite is kept beside the other picks, Mr. Vanilla among them, and null clears it", () => {
    expect(writeCosmetics({ portrait: "portrait-vanilla" }).portrait).toBe("portrait-vanilla");
    expect(writeCosmetics({ foil: "foil-none" }).portrait).toBe("portrait-vanilla");
    // An id of a newer client's is kept.
    expect(writeCosmetics({ portrait: "portrait-someday" }).portrait).toBe("portrait-someday");
    expect(writeCosmetics({ portrait: null })).not.toHaveProperty("portrait");
  });

  it("R10040000 a group from the account with no favorite clears this device's", () => {
    const group = SETTINGS_GROUPS.find(({ id }) => id === "cosmetics");
    if (group === undefined) throw new Error("no cosmetics group");
    writeCosmetics({ portrait: "portrait-ky" });
    expect(group.read()).toMatchObject({ portrait: "portrait-ky" });
    group.apply({ portrait: "portrait-yile" });
    expect(readCosmetics().portrait).toBe("portrait-yile");
    group.apply({});
    expect(readCosmetics()).not.toHaveProperty("portrait");
  });
});

describe("R1295000 the cosmetics stylesheet", () => {
  it("R1295000 no border's declared colors fall in the Radiant gold range", () => {
    // The control: the window holds every color the Radiant face declares.
    const radiant = hexes(ruleBody(cardsCss, /\.cf\[data-radiant-face="true"\]\s*\{/));
    expect(radiant.length).toBeGreaterThan(0);
    for (const hex of radiant) expect(inRadiantGold(hex), `Radiant's #${hex}`).toBe(true);

    for (const border of cosmeticsOf("border").filter((cosmetic) => !cosmetic.default)) {
      expect(cosmeticsCss, border.id).toContain(`.cf[data-frame="${border.id}"]`);
    }
    const framed = rules(cosmeticsCss).filter((rule) => rule.selector.includes("[data-frame"));
    expect(framed.length).toBeGreaterThan(0);
    for (const rule of framed) {
      // R5012000: a palette name in a frame rule is read as the color palette.css gives it.
      for (const hex of colorsOf(rule.body)) expect(inRadiantGold(hex), `${rule.selector}'s #${hex}`).toBe(false);
      // Every color a border declares is a hex or a palette name this test can read.
      for (const way of ["rgb(", "hsl(", "color-mix(", "gold"]) expect(rule.body, rule.selector).not.toContain(way);
    }
  });

  it("R1295000 every animated foil has a still version and moves only inside the motion gate", () => {
    const gate = cosmeticsCss.indexOf("@media (prefers-reduced-motion: no-preference)");
    expect(gate).toBeGreaterThan(0);
    const gated = blockFrom(cosmeticsCss, cosmeticsCss.indexOf("{", gate));
    const gateEnd = cosmeticsCss.indexOf(gated) + gated.length;

    for (const foil of cosmeticsOf("foil").filter((cosmetic) => !cosmetic.default)) {
      const still = cosmeticsCss.indexOf(`.cf[data-cosmetic-foil="${foil.id}"] .cf-art::after {`);
      expect(still, `${foil.id}'s still rule`).toBeGreaterThanOrEqual(0);
      expect(still, `${foil.id}'s still rule comes before the gate`).toBeLessThan(gate);
      const body = blockFrom(cosmeticsCss, cosmeticsCss.indexOf("{", still));
      expect(body).toMatch(/background\s*:/);
      expect(body).not.toMatch(/animation/);

      const moving = rules(gated).find((rule) =>
        rule.selector.includes(`:root:not([data-reduce-motion="true"]) .cf[data-cosmetic-foil="${foil.id}"][data-cosmetic-motion="animated"]`),
      );
      expect(moving, `${foil.id}'s moving rule`).toBeDefined();
      expect(moving?.body).toMatch(/animation\s*:\s*cosmetic-foil-/);
    }

    for (const match of cosmeticsCss.matchAll(/animation\s*:/g)) {
      expect(match.index).toBeGreaterThan(gate);
      expect(match.index).toBeLessThan(gateEnd);
    }
    // Each loop moves by transform or opacity alone, which the compositor runs on its own.
    const frames = [...cosmeticsCss.matchAll(/@keyframes\s+(cosmetic-foil-[a-z-]+)\s*\{/g)];
    expect(frames.length).toBeGreaterThan(0);
    for (const frame of frames) {
      const body = blockFrom(cosmeticsCss, (frame.index ?? 0) + frame[0].length - 1);
      const properties = propertyNames(body);
      expect(properties.length, frame[1]).toBeGreaterThan(0);
      for (const property of properties) expect(["transform", "opacity"], `${frame[1] ?? ""}: ${property ?? ""}`).toContain(property);
    }
    // Reduced motion is the absence of the gate, never a rule of its own to keep in step.
    expect(cosmeticsCss).not.toContain("prefers-reduced-motion: reduce");
  });
});

describe("R1297000 the deck slots", () => {
  const TABLE = firstItem("table");
  const FIELD = firstItem("field");
  const BACK = firstItem("cardBack");
  const DECK_PICKS = deckCosmeticsOf({ tableCosmetic: TABLE, fieldCosmetic: FIELD, cardBackCosmetic: BACK });

  it("R1297000 the deck's choice beats the account's, which beats the default", () => {
    expect(DECK_PICKS).toEqual({ table: TABLE, field: FIELD, cardBack: BACK });
    const otherTable = cosmeticsOf("table").filter((cosmetic) => !cosmetic.default)[1]?.id ?? "";
    expect(otherTable).not.toBe(TABLE);
    const account = { ...DEFAULT_CARD_COSMETICS, table: otherTable, cardBack: otherTable };

    expect(resolveDeckCosmetic("table", DECK_PICKS, account)).toBe(TABLE);
    const partial = deckCosmeticsOf({ tableCosmetic: TABLE });
    expect(partial).toEqual({ table: TABLE, field: null, cardBack: null });
    expect(resolveDeckCosmetic("field", partial, { ...account, field: FIELD })).toBe(FIELD);
    expect(resolveDeckCosmetic("table", partial, account)).toBe(TABLE);
    expect(resolveDeckCosmetic("field", null, DEFAULT_CARD_COSMETICS)).toBe(DEFAULT_CARD_COSMETICS.field);
    expect(resolveDeckCosmetic("cardBack", partial, DEFAULT_CARD_COSMETICS)).toBe(DEFAULT_CARD_COSMETICS.cardBack);
    expect(deckCosmeticsOf({})).toBeNull();
    expect(deckCosmeticsOf({ tableCosmetic: null, fieldCosmetic: null })).toBeNull();

    // A side that is not the viewer's.
    expect(wornDeckCosmetics(false, DECK_PICKS, account)).toEqual({
      table: DEFAULT_CARD_COSMETICS.table,
      field: DEFAULT_CARD_COSMETICS.field,
      cardBack: DEFAULT_CARD_COSMETICS.cardBack,
    });
    expect(wornDeckCosmetics(true, DECK_PICKS, account)).toEqual({ table: TABLE, field: FIELD, cardBack: BACK });
  });

  it("R1297000 an unknown id falls back to its kind's default, from the deck or the account", () => {
    const unknown = deckCosmeticsOf({ tableCosmetic: "table-unknown", cardBackCosmetic: "card-back-gold" });
    // The deck's word is final: the account's does not step in.
    const account = { ...DEFAULT_CARD_COSMETICS, table: TABLE, cardBack: BACK };
    expect(resolveDeckCosmetic("table", unknown, account)).toBe(DEFAULT_CARD_COSMETICS.table);
    expect(resolveDeckCosmetic("cardBack", unknown, account)).toBe(DEFAULT_CARD_COSMETICS.cardBack);
    expect(resolveDeckCosmetic("field", null, { ...DEFAULT_CARD_COSMETICS, field: "field-unknown" })).toBe(DEFAULT_CARD_COSMETICS.field);
    expect(resolveCosmetic("table", FIELD)).toBe(DEFAULT_CARD_COSMETICS.table);
    expect(resolveCosmetic("cardBack", TABLE)).toBe(DEFAULT_CARD_COSMETICS.cardBack);
  });

  it("R1297000 the store keeps the deck slots beside the card slots", () => {
    expect([...CARD_SLOT_KINDS, ...DECK_SLOT_KINDS]).toEqual(["foil", "finish", "border", "table", "field", "cardBack"]);
    // R3335000: and the four Starship slots after them.
    expect(STARSHIP_SLOT_KINDS).toEqual(["starshipHull", "starshipLivery", "starshipTrail", "starshipPieceSkin"]);
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);
    expect(Object.keys(DEFAULT_CARD_COSMETICS)).toEqual([...CARD_SLOT_KINDS, ...DECK_SLOT_KINDS, ...STARSHIP_SLOT_KINDS]);

    writeCosmetics({ table: TABLE, cardBack: BACK, border: PICKS.border });
    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, table: TABLE, cardBack: BACK, border: PICKS.border });
    writeCosmetics({ field: "field-unknown" });
    expect(readCosmetics().field).toBe("field-unknown");
    resetCosmeticsForTests();
    expect(readCosmetics().field).toBe("field-unknown");
    expect(normalizeCosmetics({ table: "", cardBack: 3, field: "f".repeat(41) })).toEqual(DEFAULT_CARD_COSMETICS);

    expect(pickedDeckCosmetics({ tableCosmetic: TABLE, fieldCosmetic: null, cardBackCosmetic: "", extra: 1 })).toEqual({ tableCosmetic: TABLE });
    expect(pickedDeckCosmetics({ fieldCosmetic: "f".repeat(41) })).toEqual({});
    expect(pickedDeckCosmetics("junk")).toEqual({});
    expect(deckCosmeticPatch("table", TABLE)).toEqual({ tableCosmetic: TABLE });
    expect(deckCosmeticPatch("field", null)).toEqual({ fieldCosmetic: null });
    expect(deckCosmeticPatch("cardBack", BACK)).toEqual({ cardBackCosmetic: BACK });
  });

  it("R1297000 the collection's tiles write the account's playmat, backdrop and card back", () => {
    render(<AccountCosmeticTiles />);
    const tile = (id: string): HTMLElement => screen.getByTestId(collectionTestid.tile(id));
    for (const kind of DECK_SLOT_KINDS) {
      const row = within(screen.getByTestId(collectionTestid.tiles(kind)));
      expect(row.getAllByRole("button").map((button) => button.getAttribute("aria-label"))).toEqual(
        cosmeticsOf(kind).map((cosmetic) => COSMETIC_NAMES[cosmetic.id]),
      );
      expect(tile(DEFAULT_CARD_COSMETICS[kind])).toHaveAttribute("data-equipped", "true");
    }
    for (const id of [TABLE, FIELD, BACK]) fireEvent.click(within(tile(id)).getByRole("button"));
    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, table: TABLE, field: FIELD, cardBack: BACK });
    expect(tile(BACK)).toHaveAttribute("data-equipped", "true");

    // An id this client does not know shows as the default, which is what the board draws.
    act(() => {
      writeCosmetics({ table: "table-unknown" });
    });
    expect(tile(DEFAULT_CARD_COSMETICS.table)).toHaveAttribute("data-equipped", "true");
  });

  it("R1579000 no settings reset touches the equipped cosmetics", () => {
    writeCosmetics({ foil: PICKS.foil, finish: PICKS.finish, border: PICKS.border, table: TABLE, field: FIELD, cardBack: BACK });
    const equipped = { ...readCosmetics() };
    for (const slot of SETTINGS_SLOTS) slot.reset?.();
    resetSettings();
    expect(readCosmetics()).toEqual(equipped);
  });

  it("R1297000 every backdrop has a still version and moves only inside the motion gate", () => {
    const gate = tableCss.indexOf("@media (prefers-reduced-motion: no-preference)");
    expect(gate).toBeGreaterThan(0);
    const gated = blockFrom(tableCss, tableCss.indexOf("{", gate));
    const gateEnd = tableCss.indexOf(gated) + gated.length;

    for (const field of cosmeticsOf("field").filter((cosmetic) => !cosmetic.default)) {
      const tint = tableCss.indexOf(`.board-backdrop[data-backdrop="${field.id}"] {`);
      expect(tint, `${field.id}'s tint`).toBeGreaterThanOrEqual(0);
      expect(tint).toBeLessThan(gate);
      expect(blockFrom(tableCss, tableCss.indexOf("{", tint))).toMatch(/background\s*:/);
      const particle = tableCss.indexOf(`.board-backdrop[data-backdrop="${field.id}"] .board-backdrop-particle {`);
      expect(particle, `${field.id}'s particles`).toBeGreaterThanOrEqual(0);
      expect(particle).toBeLessThan(gate);
      const still = blockFrom(tableCss, tableCss.indexOf("{", particle));
      expect(still).toMatch(/background\s*:/);
      expect(still).not.toMatch(/animation/);

      const moving = rules(gated).find((rule) =>
        rule.selector.includes(`:root:not([data-reduce-motion="true"]) .board-backdrop[data-backdrop="${field.id}"] .board-backdrop-particle`),
      );
      expect(moving, `${field.id}'s moving rule`).toBeDefined();
      expect(moving?.body).toMatch(/animation\s*:\s*backdrop-/);
    }
    // The base particle sits at its own place, so the still field shows them where they would be.
    expect(ruleBody(tableCss, /\.board-backdrop-particle\s*\{/)).toMatch(/left:\s*var\(--x\)/);

    for (const match of tableCss.matchAll(/animation\s*:/g)) {
      expect(match.index).toBeGreaterThan(gate);
      expect(match.index).toBeLessThan(gateEnd);
    }
    const frames = [...tableCss.matchAll(/@keyframes\s+(backdrop-[a-z-]+)\s*\{/g)];
    expect(frames.length).toBe(cosmeticsOf("field").filter((cosmetic) => !cosmetic.default).length);
    for (const frame of frames) {
      const body = blockFrom(tableCss, (frame.index ?? 0) + frame[0].length - 1);
      const properties = propertyNames(body);
      expect(properties.length, frame[1]).toBeGreaterThan(0);
      for (const property of properties) expect(["transform", "opacity"], `${frame[1] ?? ""}: ${property ?? ""}`).toContain(property);
    }
    expect(tableCss).not.toContain("prefers-reduced-motion: reduce");
  });

  it("R8601000 the shed pause outweighs every gated backdrop animation rule", () => {
    /** The (id, class, element) specificity of one selector: ids, then classes, attributes and pseudo-classes, then elements. */
    const specificity = (selector: string): [number, number, number] => {
      const code = selector.replace(/"[^"]*"|'[^']*'/g, '""');
      const ids = (code.match(/#[\w-]+/g) ?? []).length;
      const classes =
        (code.match(/\.[\w-]+/g) ?? []).length +
        // Quoted strings are blanked above and these selectors nest no brackets, so each `[` opens one attribute selector.
        (code.split("[").length - 1) +
        (code.match(/:(?!:)[\w-]+/g) ?? []).length;
      const elements = (code.match(/(^|[\s>+~])[a-zA-Z][\w-]*/g) ?? []).length + (code.match(/::[\w-]+/g) ?? []).length;
      return [ids, classes, elements];
    };
    /** Whether `a` outweighs `b`, kind by kind in order. */
    const above = (a: [number, number, number], b: [number, number, number]): boolean => {
      if (a[0] !== b[0]) return a[0] > b[0];
      if (a[1] !== b[1]) return a[1] > b[1];
      return a[2] > b[2];
    };
    const gate = tableCss.indexOf("@media (prefers-reduced-motion: no-preference)");
    expect(gate).toBeGreaterThan(0);
    const gated = blockFrom(tableCss, tableCss.indexOf("{", gate));
    // Inside the gate by construction: the search covers the gate's block alone.
    const pause = rules(gated).find((rule) => rule.selector.includes(".board-backdrop[data-shed]"));
    expect(pause, "the shed pause rule").toBeDefined();
    expect(pause?.body).toMatch(/animation-play-state:\s*paused/);
    expect(pause?.body).not.toMatch(/animation-name/);
    const paused = (pause?.selector.split(",") ?? []).map(specificity);
    expect(paused.length).toBeGreaterThan(0);
    const moving = rules(gated).filter(
      (rule) => rule.selector.includes(".board-backdrop-particle") && /animation\s*:/.test(rule.body),
    );
    expect(moving.length).toBeGreaterThan(0);
    for (const rule of moving) {
      for (const selector of rule.selector.split(",")) {
        const other = specificity(selector);
        expect(
          paused.some((own) => above(own, other)),
          `${pause?.selector} over ${selector}`,
        ).toBe(true);
      }
    }
  });

  it("R1297000 the backdrop never takes input", () => {
    const layer = ruleBody(tableCss, /\.board-backdrop\s*\{/);
    expect(layer).toMatch(/pointer-events:\s*none/);
    expect(layer).toMatch(/z-index:\s*-1\b/);
    // The board makes no stacking context for it: that would put the cards mid-animation (z-index
    // 40 to 50) under the effects layer (38), which fx/fx.css documents above them (R200).
    expect(ruleBody(tableCss, /\.board\[data-backdrop\]\s*\{/)).not.toMatch(/isolation|z-index/);
    // So the board's opaque surface would paint over a negative layer: the board hands it to its own
    // `::before`, ahead of the backdrop in tree order (pixels: e2e/cypress/component/deck-cosmetics.cy.tsx).
    expect(ruleBody(tableCss, /\.board\[data-backdrop\]\s*\{/)).toMatch(/background:\s*none/);
    const surface = ruleBody(tableCss, /\.board\[data-backdrop\]::before\s*\{/);
    expect(surface).toMatch(/z-index:\s*-1\b/);
    expect(surface).toMatch(/background:\s*var\(--board-surface\)/);
    expect(surface).toMatch(/pointer-events:\s*none/);
    expect(ruleBody(tableCss, /:is\(\.field, \.bg-mat\)\[data-table\]::before\s*\{/)).toMatch(/pointer-events:\s*none/);
    for (const table of cosmeticsOf("table").filter((cosmetic) => !cosmetic.default)) {
      expect(tableCss, table.id).toContain(`${MAT}[data-table="${table.id}"]::before`);
    }
    // A card back is a look, never text.
    for (const back of cosmeticsOf("cardBack").filter((cosmetic) => !cosmetic.default)) {
      expect(cosmeticsCss, back.id).toContain(`[data-card-back="${back.id}"]`);
    }
    const backs = cosmeticsCss.indexOf('.cf-back[data-card-back="');
    expect(backs).toBeGreaterThan(0);
    expect(cosmeticsCss.slice(backs)).not.toMatch(/content\s*:/);
  });
});

describe("#8252 the account's picks read through the shared storage reader", () => {
  it("#8252 the account picks read as the defaults from blocked, malformed or non-object storage", () => {
    writeCosmetics(PICKS);
    resetCosmeticsForTests();
    expect(readCosmetics()).toMatchObject(PICKS);

    for (const raw of ["{not json", "5", '"x"', "true", "null", "[]"]) {
      localStorage.setItem(COSMETICS_SETTINGS_KEY, raw);
      resetCosmeticsForTests();
      expect(readCosmetics(), raw).toEqual(DEFAULT_CARD_COSMETICS);
    }

    localStorage.setItem(COSMETICS_SETTINGS_KEY, JSON.stringify({ foil: PICKS.foil }));
    const blocked = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    resetCosmeticsForTests();
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);
    blocked.mockRestore();
  });
});

describe("R1655000 the picks of each card", () => {
  const ANCHOR = { left: 600, top: 200, width: 100, height: 140 };
  /** Two cards, the one with picks of its own and the one without. */
  const OWN = "core-004";
  const OTHER = "core-005";
  /** A second border, apart from the account's `PICKS.border`. */
  const CARD_BORDER = secondItem("border");

  afterEach(() => {
    closeInspect();
  });

  it("R1655000 the picks are stored per card on the device, in a store of their own", () => {
    expect(CARD_BORDER).not.toBe(PICKS.border);
    expect(readCardPicks(OWN)).toEqual({});
    writeCardPick(OWN, "foil", PICKS.foil);
    writeCardPick(OWN, "border", CARD_BORDER);
    writeCardFullArt(OWN, true);
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil, border: CARD_BORDER, fullArt: true });
    expect(readCardPicks(OTHER)).toEqual({});
    expect(JSON.parse(localStorage.getItem(CARD_PICKS_SETTINGS_KEY) ?? "null")).toEqual({
      [OWN]: { foil: PICKS.foil, border: CARD_BORDER, fullArt: true },
    });
    // The account's store, which syncs as the `cosmetics` group, is not touched.
    expect(localStorage.getItem(COSMETICS_SETTINGS_KEY)).toBeNull();
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);

    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil, border: CARD_BORDER, fullArt: true });
    writeCardPick(OWN, "foil", null);
    writeCardPick(OWN, "border", null);
    expect(readCardPicks(OWN)).toEqual({ fullArt: true });
    writeCardFullArt(OWN, null);
    expect(readCardPicks(OWN)).toEqual({});
    expect(localStorage.getItem(CARD_PICKS_SETTINGS_KEY)).toBe("{}");
    // Off is a pick of its own, which beats a Full-art cards setting that is on.
    writeCardFullArt(OWN, false);
    expect(readCardPicks(OWN)).toEqual({ fullArt: false });
  });

  it("R1655000 the store keeps an id it does not know, which reads as its kind's default, and drops what is no pick", () => {
    localStorage.setItem(
      CARD_PICKS_SETTINGS_KEY,
      `{"${OWN}":{"foil":"foil-unknown","finish":7,"border":"${"b".repeat(41)}","fullArt":"yes"},"${OTHER}":"junk","__proto__":{"foil":"${PICKS.foil}"}}`,
    );
    expect(readCardPicks(OWN)).toEqual({ foil: DEFAULT_CARD_COSMETICS.foil });
    expect(readCardPicks(OTHER)).toEqual({});
    expect(({} as Record<string, unknown>)["foil"]).toBeUndefined();

    // A write of another kind never overwrites the id a newer client wrote.
    writeCardPick(OWN, "border", CARD_BORDER);
    expect(JSON.parse(localStorage.getItem(CARD_PICKS_SETTINGS_KEY) ?? "{}")[OWN]).toEqual({ foil: "foil-unknown", border: CARD_BORDER });
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({ foil: DEFAULT_CARD_COSMETICS.foil, border: CARD_BORDER });

    localStorage.setItem(CARD_PICKS_SETTINGS_KEY, "{not json");
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({});
  });

  it("#8252 the card picks read as none from blocked, malformed, array or primitive storage", () => {
    writeCardPick(OWN, "foil", PICKS.foil);
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });

    for (const raw of ["{not json", "5", '"x"', "true", "null", "[]", JSON.stringify([{ [OWN]: { foil: PICKS.foil } }])]) {
      localStorage.setItem(CARD_PICKS_SETTINGS_KEY, raw);
      resetCosmeticsForTests();
      expect(readCardPicks(OWN), raw).toEqual({});
    }

    localStorage.setItem(CARD_PICKS_SETTINGS_KEY, JSON.stringify({ [OWN]: { foil: PICKS.foil } }));
    const blocked = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({});
    blocked.mockRestore();
  });

  it("stored card picks ignore proto ids (#4015)", () => {
    localStorage.setItem(
      CARD_PICKS_SETTINGS_KEY,
      `{"__proto__":{"foil":"${PICKS.foil}"},"constructor":{"foil":"${PICKS.foil}"},"${OWN}":{"foil":"${PICKS.foil}"}}`,
    );
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
    expect(({} as Record<string, unknown>)["foil"]).toBeUndefined();
  });

  it("R1655000 a write starts from what storage holds now: another tab's picks and a newer client's kinds stand", () => {
    expect(readCardPicks(OWN)).toEqual({});
    // Another tab, maybe a newer client's, wrote after this page read.
    localStorage.setItem(CARD_PICKS_SETTINGS_KEY, JSON.stringify({ [OTHER]: { border: CARD_BORDER }, [OWN]: { sleeve: "sleeve-x" } }));

    writeCardPick(OWN, "foil", PICKS.foil);

    expect(JSON.parse(localStorage.getItem(CARD_PICKS_SETTINGS_KEY) ?? "{}")).toEqual({
      [OTHER]: { border: CARD_BORDER },
      [OWN]: { sleeve: "sleeve-x", foil: PICKS.foil },
    });
    expect(readCardPicks(OTHER)).toEqual({ border: CARD_BORDER });
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });
  });

  it("R1655000 a pick storage cannot keep holds in memory for the page, past the next write", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    writeCardPick(OWN, "foil", PICKS.foil);
    writeCardPick(OTHER, "border", CARD_BORDER);
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });
    expect(readCardPicks(OTHER)).toEqual({ border: CARD_BORDER });
    setItem.mockRestore();

    writeCardFullArt(OWN, true);
    expect(JSON.parse(localStorage.getItem(CARD_PICKS_SETTINGS_KEY) ?? "{}")).toEqual({
      [OWN]: { foil: PICKS.foil, fullArt: true },
      [OTHER]: { border: CARD_BORDER },
    });
  });

  it("R1655000 a card wears its own picks on the board's faces while another card draws the defaults", () => {
    writeCosmetics({ border: PICKS.border });
    writeCardPick(OWN, "foil", PICKS.foil);
    writeCardPick(OWN, "border", CARD_BORDER);
    const { container } = render(
      <>
        <CardFace face={face(OWN)} worn />
        <MinionFace face={face(OWN)} unit={unit("p1")} worn />
        <CardFace face={face(OTHER)} worn />
        <MinionFace face={face(OTHER)} unit={unit("p1", { defId: OTHER })} worn />
      </>,
    );
    const [own, ownMinion, other, otherMinion] = [...container.querySelectorAll<HTMLElement>(".cf")];
    for (const element of [own, ownMinion]) {
      expect(element?.getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
      expect(element?.getAttribute("data-frame")).toBe(CARD_BORDER);
      expect(element?.getAttribute("data-finish")).toBeNull();
    }
    // R1953001: the account's border is not worn; the card with no pick of its own draws the default.
    for (const element of [other, otherMinion]) {
      expect(element?.getAttribute("data-cosmetic-foil")).toBeNull();
      expect(element?.getAttribute("data-frame")).toBeNull();
    }
  });

  it("R1655000 a pick of a kind's default is a pick, and clearing it leaves the kind to its default, live", () => {
    writeCosmetics({ border: PICKS.border });
    writeCardPick(OWN, "border", DEFAULT_CARD_COSMETICS.border);
    const { container } = render(
      <>
        <CardFace face={face(OWN)} worn />
        <CardFace face={face(OTHER)} worn />
      </>,
    );
    const [own, other] = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(readCardPicks(OWN)).toEqual({ border: DEFAULT_CARD_COSMETICS.border });
    expect(own?.getAttribute("data-frame")).toBeNull();
    expect(other?.getAttribute("data-frame")).toBeNull();
    act(() => {
      writeCardPick(OWN, "border", CARD_BORDER);
    });
    expect(own?.getAttribute("data-frame")).toBe(CARD_BORDER);
    act(() => {
      writeCardPick(OWN, "border", null);
    });
    expect(readCardPicks(OWN)).toEqual({});
    expect(own?.getAttribute("data-frame")).toBeNull();
    expect(other?.getAttribute("data-frame")).toBeNull();
  });

  it("R1655000 a face that is not the viewer's own draws the defaults, whatever its card's picks", () => {
    writeCosmetics(PICKS);
    writeCardPick(OWN, "foil", PICKS.foil);
    writeCardPick(OWN, "border", CARD_BORDER);
    const { container } = render(
      <>
        <CardFace face={face(OWN)} />
        <MinionFace face={face(OWN)} unit={unit("p2")} />
      </>,
    );
    const faces = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(faces).toHaveLength(2);
    for (const element of faces) {
      for (const attribute of ATTRIBUTES) expect(element.getAttribute(attribute), attribute).toBeNull();
    }
  });

  it("R1655000 a Mythic face wears no cosmetic foil and a Radiant face nothing, whatever its card's picks", () => {
    writeCardSettings({ rarityFoil: true });
    for (const defId of ["core-096", OWN]) {
      writeCardPick(defId, "foil", PICKS.foil);
      writeCardPick(defId, "finish", PICKS.finish);
      writeCardPick(defId, "border", CARD_BORDER);
    }
    const { container } = render(
      <>
        <CardFace face={face("core-096")} worn />
        <CardFace face={face(OWN, true)} worn />
      </>,
    );
    const [mythic, radiant] = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(mythic?.getAttribute("data-cosmetic-foil")).toBeNull();
    expect(mythic?.getAttribute("data-finish")).toBe(PICKS.finish);
    expect(mythic?.getAttribute("data-frame")).toBe(CARD_BORDER);
    for (const attribute of ATTRIBUTES) expect(radiant?.getAttribute(attribute), attribute).toBeNull();
  });

  it("R1655000 a pick the viewer does not own on its card is not worn: the kind's default shows", () => {
    // A face passes the kind defaults under the card's picks (R1953001).
    const card = { border: CARD_BORDER };
    expect(wornCosmetics(face(OWN), DEFAULT_CARD_COSMETICS, card).border).toBe(CARD_BORDER);
    expect(wornCosmetics(face(OWN), DEFAULT_CARD_COSMETICS, card, (id) => id === CARD_BORDER).border).toBe(CARD_BORDER);
    expect(wornCosmetics(face(OWN), DEFAULT_CARD_COSMETICS, card, (id) => id !== CARD_BORDER).border).toBe(DEFAULT_CARD_COSMETICS.border);
    // Not the viewer's own: the defaults, picks owned or not.
    expect(wornCosmetics(face(OWN), null, card).border).toBe(DEFAULT_CARD_COSMETICS.border);
  });

  it("R1655000 the viewer's own card's hover preview, touch sheet and detail view wear its picks; another's draws the defaults", () => {
    writeCosmetics({ finish: PICKS.finish });
    writeCardPick(OWN, "border", CARD_BORDER);
    const def = CATALOG[OWN];
    if (def === undefined) throw new Error("no card");
    const frames = (own: boolean): (string | null)[] => {
      const found: (string | null)[] = [];
      const wrap = (child: ReactElement) => <OwnCopy own={own}>{child}</OwnCopy>;
      render(wrap(<HoverPreview face={face(OWN)} anchor={ANCHOR} />));
      found.push(screen.getByTestId(INSPECT_FACE).querySelector(".cf")?.getAttribute("data-frame") ?? null);
      cleanup();
      render(wrap(<InspectSheet face={face(OWN)} onClose={() => {}} />));
      found.push(screen.getByTestId(INSPECT_FACE).querySelector(".cf")?.getAttribute("data-frame") ?? null);
      cleanup();
      closeInspect();
      render(wrap(<CardDetail def={def} onClose={() => {}} />));
      found.push(screen.getByTestId(INSPECT_FACE_BASE).querySelector(".cf")?.getAttribute("data-frame") ?? null);
      // The Radiant face's gold is its own.
      found.push(screen.getByTestId(INSPECT_FACE_RADIANT).querySelector(".cf")?.getAttribute("data-frame") ?? null);
      cleanup();
      closeInspect();
      return found;
    };
    expect(frames(true)).toEqual([CARD_BORDER, CARD_BORDER, CARD_BORDER, null]);
    expect(frames(false)).toEqual([null, null, null, null]);

    // Another card in the same preview wears none of the first card's picks, nor the account's (R1953001).
    render(
      <OwnCopy own>
        <HoverPreview face={face(OTHER)} anchor={ANCHOR} />
      </OwnCopy>,
    );
    const preview = screen.getByTestId(INSPECT_FACE).querySelector(".cf");
    expect(preview?.getAttribute("data-frame")).toBeNull();
    expect(preview?.getAttribute("data-finish")).toBeNull();
  });
});

describe("R6984000 a preference the device refused to keep", () => {
  const OWN = "core-004";

  function breakWrites(): { restore: () => void } {
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    return {
      restore: () => {
        spy.mockRestore();
      },
    };
  }

  it("R6984000 a refused card pick holds in memory and says so, and Try again keeps it across reload", () => {
    const storage = breakWrites();
    try {
      writeCardPick(OWN, "foil", PICKS.foil);
      expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });
      expect(isCardPicksUnsaved()).toBe(true);
      expect(window.localStorage.getItem(CARD_PICKS_SETTINGS_KEY)).toBeNull();
    } finally {
      storage.restore();
    }
    expect(retryCardPicksPersist()).toBe(true);
    expect(isCardPicksUnsaved()).toBe(false);
    expect(JSON.parse(window.localStorage.getItem(CARD_PICKS_SETTINGS_KEY) ?? "null")).toEqual({
      [OWN]: { foil: PICKS.foil },
    });
    resetCosmeticsForTests();
    expect(readCardPicks(OWN)).toEqual({ foil: PICKS.foil });
  });

  it("R6984000 Try again with storage still refusing keeps the refusal", () => {
    const storage = breakWrites();
    try {
      writeCardPick(OWN, "border", PICKS.border);
      expect(retryCardPicksPersist()).toBe(false);
      expect(isCardPicksUnsaved()).toBe(true);
      expect(readCardPicks(OWN)).toEqual({ border: PICKS.border });
    } finally {
      storage.restore();
    }
  });

  it("R6984000 a refused account pick holds in memory and says so, and Try again keeps it", () => {
    const storage = breakWrites();
    try {
      writeCosmetics({ table: "table-unknown" });
      expect(isCosmeticsUnsaved()).toBe(true);
      expect(window.localStorage.getItem(COSMETICS_SETTINGS_KEY)).toBeNull();
    } finally {
      storage.restore();
    }
    expect(retryCosmeticsPersist()).toBe(true);
    expect(isCosmeticsUnsaved()).toBe(false);
    expect(JSON.parse(window.localStorage.getItem(COSMETICS_SETTINGS_KEY) ?? "null")).toMatchObject({ table: "table-unknown" });
  });

  it("R6984000 a kept Try again wakes the notice's listeners and never the sync's subscription", () => {
    const sync = vi.fn();
    const notice = vi.fn();
    const stopSync = subscribeCosmetics(sync);
    const stopNotice = subscribeCosmeticsUnsaved(notice);
    try {
      const storage = breakWrites();
      try {
        writeCosmetics({ table: "table-unknown" });
      } finally {
        storage.restore();
      }
      sync.mockClear();
      notice.mockClear();
      expect(retryCosmeticsPersist()).toBe(true);
      expect(notice).toHaveBeenCalledTimes(1);
      expect(sync).not.toHaveBeenCalled();
    } finally {
      stopSync();
      stopNotice();
    }
  });

  it("R6984000 with storage working no pick ever says it was refused", () => {
    writeCardPick(OWN, "foil", PICKS.foil);
    expect(isCardPicksUnsaved()).toBe(false);
    writeCosmetics({ table: DEFAULT_CARD_COSMETICS.table });
    expect(isCosmeticsUnsaved()).toBe(false);
  });
});

describe("R1956000 R1956001 picks across tabs, and a Created card's generator", () => {
  const OWN = "core-004";
  const CARD_BORDER = secondItem("border");
  const TABLE = firstItem("table");

  /** Another tab's write: storage changes there, and this window hears of it. */
  function anotherTabWrites(key: string | null, value?: unknown): void {
    if (key !== null && value !== undefined) localStorage.setItem(key, JSON.stringify(value));
    window.dispatchEvent(new StorageEvent("storage", { key }));
  }

  /** The account store's playmat as a board reads it (R1297000), mounted beside a face. */
  function AccountTable(): ReactElement {
    return <span data-testid="account-table">{useCosmetics().table}</span>;
  }

  it("R1956000 a pick another tab stores reaches what this tab draws at once, the card's and the account's", () => {
    const { container } = render(
      <>
        <CardFace face={face(OWN)} worn />
        <AccountTable />
      </>,
    );
    const shown = root(container);
    const table = screen.getByTestId("account-table");
    expect(shown.getAttribute("data-frame")).toBeNull();

    act(() => {
      anotherTabWrites(CARD_PICKS_SETTINGS_KEY, { [OWN]: { border: CARD_BORDER } });
    });
    // The same face, re-rendered with no remount.
    expect(root(container)).toBe(shown);
    expect(shown.getAttribute("data-frame")).toBe(CARD_BORDER);
    expect(readCardPicks(OWN)).toEqual({ border: CARD_BORDER });

    act(() => {
      anotherTabWrites(COSMETICS_SETTINGS_KEY, { table: TABLE, border: PICKS.border });
    });
    expect(table.textContent).toBe(TABLE);
    expect(readCosmetics().border).toBe(PICKS.border);
    // R1953001: the account's border dresses no card, so the face keeps its own.
    expect(shown.getAttribute("data-frame")).toBe(CARD_BORDER);

    // Another key is none of these stores'; a cleared storage (a null key) is both.
    act(() => {
      localStorage.clear();
      anotherTabWrites("jackioh.something-else", 1);
    });
    expect(shown.getAttribute("data-frame")).toBe(CARD_BORDER);
    expect(table.textContent).toBe(TABLE);
    act(() => {
      localStorage.clear();
      anotherTabWrites(null);
    });
    expect(shown.getAttribute("data-frame")).toBeNull();
    expect(table.textContent).toBe(DEFAULT_CARD_COSMETICS.table);
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);
    expect(readCardPicks(OWN)).toEqual({});
  });

  it("R1956000 a face mounted after another tab's pick draws it, though none was mounted to hear it", () => {
    render(
      <>
        <CardFace face={face(OWN)} worn />
        <AccountTable />
      </>,
    );
    cleanup();
    anotherTabWrites(CARD_PICKS_SETTINGS_KEY, { [OWN]: { border: CARD_BORDER, finish: PICKS.finish } });
    anotherTabWrites(COSMETICS_SETTINGS_KEY, { table: TABLE });
    const { container } = render(
      <>
        <CardFace face={face(OWN)} worn />
        <AccountTable />
      </>,
    );
    expect(root(container).getAttribute("data-frame")).toBe(CARD_BORDER);
    expect(root(container).getAttribute("data-finish")).toBe(PICKS.finish);
    expect(screen.getByTestId("account-table").textContent).toBe(TABLE);
  });

  it("R1956001 a Created card wears its generator's foil, finish and border, owned on the generator, never its full art", () => {
    const GENERATOR = OWN;
    // Big D-fender, a hero portrait's card, which prints full art.
    const CREATED = "core-001";
    const created = (defId: string = CREATED, radiant = false): FaceModel =>
      faceModel({ defId, def: CATALOG[defId], radiant, inPlay: { created: true, createdBy: GENERATOR } });
    writeCardPick(GENERATOR, "foil", PICKS.foil);
    writeCardPick(GENERATOR, "border", "border-stone");
    writeCardPick(GENERATOR, "finish", "finish-parchment");
    // The generator's own full art is off; the Created card's is its own card's, the setting's.
    writeCardFullArt(GENERATOR, false);
    // The Created card's own picks are not what it wears.
    writeCardPick(CREATED, "border", CARD_BORDER);

    let { container } = render(<CardFace face={created()} worn />);
    let shown = root(container);
    expect(shown.getAttribute("data-frame")).toBe("border-stone");
    expect(shown.getAttribute("data-finish")).toBe("finish-parchment");
    expect(shown.getAttribute("data-cosmetic-foil")).toBe(PICKS.foil);
    expect(shown.getAttribute("data-full-art")).toBe("true");
    cleanup();

    // Ownership is the generator's: what the ledger lists on it is worn, what it does not is not.
    ({ container } = render(
      <FullArtOwned owned={new Map([[GENERATOR, new Set(["border-stone"])]])}>
        <CardFace face={created()} worn />
      </FullArtOwned>,
    ));
    shown = root(container);
    expect(shown.getAttribute("data-frame")).toBe("border-stone");
    expect(shown.getAttribute("data-finish")).toBeNull();
    cleanup();
    // A ledger listing them on the Created card's own definition owns nothing on the generator.
    ({ container } = render(
      <FullArtOwned owned={new Map([[CREATED, new Set(["border-stone", "finish-parchment"])]])}>
        <CardFace face={created()} worn />
      </FullArtOwned>,
    ));
    shown = root(container);
    expect(shown.getAttribute("data-frame")).toBeNull();
    expect(shown.getAttribute("data-finish")).toBeNull();
    cleanup();

    // The Created card's own rarity holds: a Mythic face wearing its rarity foil wears no cosmetic foil, a Radiant face nothing.
    writeCardSettings({ rarityFoil: true });
    ({ container } = render(
      <>
        <CardFace face={created("core-096")} worn />
        <CardFace face={created(CREATED, true)} worn />
        <CardFace face={created()} />
      </>,
    ));
    const [mythic, radiant, unworn] = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(mythic?.getAttribute("data-cosmetic-foil")).toBeNull();
    expect(mythic?.getAttribute("data-frame")).toBe("border-stone");
    for (const attribute of ATTRIBUTES) {
      expect(radiant?.getAttribute(attribute), attribute).toBeNull();
      // Not the viewer's own: the defaults, whatever its generator wears.
      expect(unworn?.getAttribute(attribute), attribute).toBeNull();
    }
  });
});

describe("R8880000 the viewer's own Starship and the Dormant Starship's picks", () => {
  const HULL = "stinkyscape-t-dormant-starship";
  const PIECE = "stinkyscape-140";
  const FOIL = "foil-sunburst" as CosmeticId;

  function catalogDef(id: string): CardDef {
    const found = CATALOG[id];
    if (found === undefined) throw new Error(`no card ${id}`);
    return found;
  }

  /** `def` as a face in play: a Starship when `ship` is given (R1852005). */
  function faceOfDef(def: CardDef, ship?: { pieces: number; name?: string }): FaceModel {
    const inPlay = ship === undefined ? {} : { starship: { pieces: ship.pieces, name: ship.name ?? null, list: [] } };
    return faceModel({ defId: def.id, def, radiant: false, inPlay });
  }

  it("R8880000 the viewer's own Dormant Starship in play wears its picks, whatever is fused into it", () => {
    writeCardPick(HULL, "foil", FOIL);
    const hull = catalogDef(HULL);
    const one = docked([hull, catalogDef(PIECE)]);
    // R468: past the cap an id spells a digest, which still names the hull (R9157000).
    const digest: CardDef = { ...one, id: `t-3:#fedcba9876543210!${HULL}` };
    const ships = [faceOfDef(hull, { pieces: 0 }), faceOfDef(one, { pieces: 1 }), faceOfDef(digest, { pieces: 9 }), faceOfDef(one, { pieces: 1, name: "Nebula" })];
    // R243: a match-made definition comes with the view.
    const match = { defs: { [digest.id]: digest }, powers: new Map() };
    for (const ship of ships) {
      const { container } = render(
        <MatchCardsContext.Provider value={match}>
          <CardFace face={ship} worn />
        </MatchCardsContext.Provider>,
      );
      expect(root(container).getAttribute("data-cosmetic-foil"), ship.defId).toBe(FOIL);
      cleanup();
    }

    // Ownership is the hull's: a look listed on the fused definition owns nothing.
    const wornWith = (owned: ReadonlyMap<string, ReadonlySet<string>>): string | null => {
      const { container } = render(
        <FullArtOwned owned={owned}>
          <CardFace face={faceOfDef(one, { pieces: 1 })} worn />
        </FullArtOwned>,
      );
      const worn = root(container).getAttribute("data-cosmetic-foil");
      cleanup();
      return worn;
    };
    expect(wornWith(new Map([[HULL, new Set([FOIL])]]))).toBe(FOIL);
    expect(wornWith(new Map([[one.id, new Set([FOIL])]]))).toBeNull();

    // Not the viewer's own: the defaults.
    let { container } = render(<CardFace face={faceOfDef(one, { pieces: 1 })} />);
    expect(root(container).getAttribute("data-cosmetic-foil")).toBeNull();
    cleanup();
    // A fusion that is no Starship takes nothing from the hull's pick.
    ({ container } = render(<CardFace face={faceOfDef(fusedDef([catalogDef("core-004"), catalogDef("core-002")]))} worn />));
    expect(root(container).getAttribute("data-cosmetic-foil")).toBeNull();
  });

  it("R8880000 another hull's Starship keeps its own picks, not the Dormant Starship's", () => {
    // Phantom Shipyard: a hull a deck holds, so it has picks of its own.
    const yard = catalogDef("stinkyscapeplus-157");
    writeCardPick(HULL, "foil", FOIL);
    writeCardPick(yard.id, "foil", "foil-rainbow");

    let { container } = render(<CardFace face={faceOfDef(yard, { pieces: 0 })} worn />);
    expect(root(container).getAttribute("data-cosmetic-foil")).toBe("foil-rainbow");
    cleanup();
    // R9157000: with a piece in it, it is a Phantom Shipyard still.
    ({ container } = render(<CardFace face={faceOfDef(docked([yard, catalogDef(PIECE)]), { pieces: 1 })} worn />));
    expect(root(container).getAttribute("data-cosmetic-foil")).toBe("foil-rainbow");
  });

  it("R9157000 a card something is fused into wears its own picks; R9157001 a Fused token wears none", () => {
    const pointmaster = catalogDef("core-020");
    writeCardPick(pointmaster.id, "foil", FOIL);
    const foilOf = (def: CardDef): string | null => {
      const { container } = render(<CardFace face={faceOfDef(def)} worn />);
      const worn = root(container).getAttribute("data-cosmetic-foil");
      cleanup();
      return worn;
    };
    expect(foilOf(fusedInto([catalogDef("core-011"), pointmaster]))).toBe(FOIL);
    expect(foilOf(fusedDef([catalogDef("core-011"), pointmaster]))).toBeNull();
  });
});

describe("R1833000 the 36 earned cosmetics' looks", () => {
  /** Whether some rule of `css` whose selector holds `needle` declares something. */
  function styles(css: string, needle: string): boolean {
    return rules(css).some((rule) => rule.selector.includes(needle) && propertyNames(rule.body, "0123456789").length > 0);
  }

  /** A selector list's selectors: split at its commas, those inside `:not(…)` and `:is(…)` kept. */
  function selectorsOf(list: string): string[] {
    const out: string[] = [];
    let depth = 0;
    let start = 0;
    for (let i = 0; i < list.length; i += 1) {
      if (list[i] === "(") depth += 1;
      else if (list[i] === ")") depth -= 1;
      else if (list[i] === "," && depth === 0) {
        out.push(list.slice(start, i).trim());
        start = i + 1;
      }
    }
    out.push(list.slice(start).trim());
    return out;
  }

  /**
   * The non-default entries of the kinds a player picks, as `[id, kind]`; a card's own version and augments (R2725000)
   * are none, nor a Starship's (R3335000), which the painter draws (cards/starship.test.tsx), nor an emote (R10041002),
   * which `emotes/collectedArt.test.tsx` holds.
   */
  const PICKED = COSMETICS.filter(
    (cosmetic) =>
      !cosmetic.default &&
      !(["fullArt", "portrait", "version", "augment", "profilePicture", "profileFrame", "emote", ...STARSHIP_SLOT_KINDS] as readonly string[]).includes(cosmetic.kind),
  );

  it("R1833000 R2755000 every non-default foil, finish, border, table, field and card back has a rule that styles it", () => {
    // Nine of each kind; and earned only, the Jlorious card back (R2755000), R3335002's three Fleet track rewards and
    // the Puzzle Hall of Fame's two card backs (R8366003).
    expect(PICKED.filter((cosmetic) => !earnedOnly(cosmetic)).length).toBe(6 * 9);
    expect(PICKED.filter((cosmetic) => earnedOnly(cosmetic)).map((cosmetic) => cosmetic.id)).toEqual([
      "card-back-jlorious",
      "card-back-stinkyscape",
      "table-stinkyscape",
      "field-stinkyscape",
      "card-back-proof-by-construction",
      "card-back-qed",
    ]);
    for (const { id, kind } of PICKED) {
      switch (kind) {
        case "foil":
          expect(styles(cosmeticsCss, `[data-cosmetic-foil="${id}"]`), id).toBe(true);
          break;
        case "finish":
          expect(styles(cosmeticsCss, `.cf[data-finish="${id}"]`), id).toBe(true);
          break;
        case "border":
          expect(styles(cosmeticsCss, `.cf[data-frame="${id}"]`), id).toBe(true);
          break;
        case "cardBack":
          // A back draws on the viewer's face-down cards and on their deck pile alike.
          expect(styles(cosmeticsCss, `.cf-back[data-card-back="${id}"]`), id).toBe(true);
          expect(styles(cosmeticsCss, `.pile[data-card-back="${id}"]`), id).toBe(true);
          break;
        case "table":
          expect(styles(tableCss, `${MAT}[data-table="${id}"]`), id).toBe(true);
          // And the Collection's tile draws it at tile size.
          expect(styles(collectionCss, `.collection-miniboard[data-table="${id}"]`), id).toBe(true);
          break;
        case "field":
          expect(styles(tableCss, `.board-backdrop[data-backdrop="${id}"]`), id).toBe(true);
          break;
      }
    }
  });

  it("R1833000 every new chase moves only inside its sheet's gate by transform or opacity, and MOVING_FINISHES_AND_BORDERS names the ones that move", () => {
    const gated = [...gatedRules(cosmeticsCss), ...gatedRules(tableCss), ...gatedRules(collectionCss)];
    // Every moving rule waits on the settings' Reduce motion, and a card's on its motion slot.
    for (const rule of gated) {
      for (const part of selectorsOf(rule.selector)) {
        expect(part, rule.selector).toMatch(/^:root:not\(\[data-reduce-motion="true"\]\) /);
        if (/\[data-(finish|frame|cosmetic-foil)=/.test(part)) expect(part, rule.selector).toContain('[data-cosmetic-motion="animated"]');
      }
    }
    const moves = (needle: string): boolean => gated.some((rule) => rule.selector.includes(needle) && /animation\s*:/.test(rule.body));
    const needleOf = (id: string, kind: string): string => {
      switch (kind) {
        case "foil":
          return `[data-cosmetic-foil="${id}"]`;
        case "finish":
          return `[data-finish="${id}"]`;
        case "border":
          return `[data-frame="${id}"]`;
        case "cardBack":
          return `[data-card-back="${id}"]`;
        case "table":
          return `[data-table="${id}"]`;
        default:
          return `[data-backdrop="${id}"]`;
      }
    };
    const chases = PICKED.filter((cosmetic) => cosmetic.chase && !cosmetic.starter);
    expect(chases.length).toBe(15);
    for (const { id, kind } of chases) expect(moves(needleOf(id, kind)), `${id} moves`).toBe(true);
    // The finishes and borders that move are exactly the set a face's motion slot counts.
    const moving = PICKED.filter((cosmetic) => (cosmetic.kind === "finish" || cosmetic.kind === "border") && moves(needleOf(cosmetic.id, cosmetic.kind)));
    expect(new Set(moving.map((cosmetic) => cosmetic.id))).toEqual(MOVING_FINISHES_AND_BORDERS);
    for (const css of [cosmeticsCss, tableCss, collectionCss]) {
      const frames = [...css.matchAll(/@keyframes\s+([a-z-]+)\s*\{/g)];
      expect(frames.length).toBeGreaterThan(0);
      for (const frame of frames) {
        const body = blockFrom(css, (frame.index ?? 0) + frame[0].length - 1);
        for (const property of propertyNames(body)) {
          expect(["transform", "opacity"], `${frame[1] ?? ""}: ${property ?? ""}`).toContain(property);
        }
      }
    }
    // R1953001: the Collection's sheet moves a chase playmat's pads on its mini board, inside its gate alone.
    const movesMini = (rule: { selector: string; body: string }): boolean => rule.selector.includes(".collection-miniboard") && /animation\s*:/.test(rule.body);
    const miniGated = gatedRules(collectionCss).filter(movesMini);
    expect(rules(collectionCss).filter(movesMini).map((rule) => rule.selector)).toEqual(miniGated.map((rule) => rule.selector));
    expect(miniGated.map((rule) => /\[data-table="([a-z-]+)"\]/.exec(rule.selector)?.[1])).toEqual(
      PICKED.filter((cosmetic) => cosmetic.kind === "table" && cosmetic.chase).map((cosmetic) => cosmetic.id),
    );
  });

  it("R1833000 R3340000 a face wearing a moving finish or border claims a motion slot, and a still one claims none", () => {
    wearOn("core-004", { finish: "finish-starlit" });
    const once = (): HTMLElement => root(render(<CardFace face={face("core-004")} worn />).container);
    let cf = once();
    expect(cf.getAttribute("data-finish")).toBe("finish-starlit");
    expect(cf.getAttribute("data-cosmetic-foil")).toBeNull();
    expect(cf.getAttribute("data-cosmetic-motion")).toBe("animated");
    cleanup();

    wearOn("core-004", { finish: "finish-velvet", border: "border-celestial" });
    expect(once().getAttribute("data-cosmetic-motion")).toBe("animated");
    cleanup();
    wearOn("core-004", { border: "border-runes" });
    cf = once();
    expect(cf.getAttribute("data-frame")).toBe("border-runes");
    expect(cf.getAttribute("data-cosmetic-motion")).toBeNull();
    cleanup();

    // The cap is the foils': past COSMETIC_FOIL_ANIMATED_MAX faces a moving border holds still, R3340000: the oldest one's.
    wearOn("core-004", { border: "border-filigree" });
    const { container } = render(
      <>
        {Array.from({ length: COSMETIC_FOIL_ANIMATED_MAX + 1 }, (_unused, index) => (
          <CardFace key={index} face={face("core-004")} worn />
        ))}
      </>,
    );
    const motions = [...container.querySelectorAll<HTMLElement>(".cf")].map((element) => element.getAttribute("data-cosmetic-motion"));
    expect(motions).toEqual(["static", ...Array<string>(COSMETIC_FOIL_ANIMATED_MAX).fill("animated")]);
    cleanup();

    writeCardSettings({ animatedFoil: false });
    wearOn("core-004", { finish: "finish-obsidian", border: DEFAULT_CARD_COSMETICS.border });
    expect(once().getAttribute("data-cosmetic-motion")).toBe("static");
  });
});

describe("R2655003 the full-art tiers' motion", () => {
  const GATE = ':root:not([data-reduce-motion="true"]) ';

  it("R2655003 the full-art tiers move only inside the motion gate by transform or opacity, and stand still outside it", () => {
    const gated = gatedRules(cosmeticsCss);
    const moving = gated.filter((rule) => rule.selector.includes("cf-full-art--") && /animation\s*:/.test(rule.body));
    // The art's drift and the band's sweep on both moving tiers; on the Mythic, R2715002's signing: the
    // wipe, the pen, the landing's burst and flourish, and the shine.
    expect(moving.map((rule) => rule.selector)).toEqual([
      `${GATE}.cf.cf-full-art--animated[data-full-art-motion="animated"] .cf-art-frame > .cf-art`,
      `${GATE}.cf.cf-full-art--animated[data-full-art-motion="animated"] .cf-full-art-sweep`,
      `${GATE}.cf.cf-full-art--signed[data-full-art-motion="animated"] .cf-signature-wipe`,
      `${GATE}.cf.cf-full-art--signed[data-full-art-motion="animated"] .cf-signature-pen`,
      `${GATE}.cf.cf-full-art--signed[data-full-art-motion="animated"] .cf-signature-burst`,
      `${GATE}.cf.cf-full-art--signed[data-full-art-motion="animated"] .cf-signature-flourish`,
      `${GATE}.cf.cf-full-art--signed[data-full-art-motion="animated"] .cf-signature-shine`,
    ]);
    // Outside the gate nothing of a full art's tier animates: the still frame and the whole name.
    const all = rules(cosmeticsCss);
    const ungated = all.filter(
      (rule) => /cf-full-art|cf-signature/.test(rule.selector) && !gated.some((inner) => inner.selector === rule.selector && inner.body === rule.body),
    );
    expect(ungated.length).toBeGreaterThan(0);
    for (const rule of ungated) expect(rule.body, rule.selector).not.toMatch(/animation|transition|transform\s*:/);
    // Each loop moves by transform or opacity alone, and the name signs once and holds, but its shine.
    for (const name of [
      "full-art-drift",
      "full-art-sweep",
      "full-art-sign-wipe",
      "full-art-sign-pen",
      "full-art-sign-burst",
      "full-art-sign-flourish",
      "full-art-sign-shine",
    ]) {
      const at = cosmeticsCss.indexOf(`@keyframes ${name} {`);
      expect(at, name).toBeGreaterThanOrEqual(0);
      const body = blockFrom(cosmeticsCss, cosmeticsCss.indexOf("{", at));
      const properties = propertyNames(body);
      expect(properties.length, name).toBeGreaterThan(0);
      for (const property of properties) expect(["transform", "opacity"], `${name}: ${property ?? ""}`).toContain(property);
    }
    const signing = moving.filter((rule) => rule.selector.includes("cf-signature") && !rule.selector.endsWith(".cf-signature-shine"));
    for (const rule of signing) expect(rule.body, rule.selector).toMatch(/\bboth\b/);
    for (const rule of signing) expect(rule.body, rule.selector).not.toMatch(/\binfinite\b/);
    for (const rule of moving.filter((rule) => !signing.includes(rule))) expect(rule.body, rule.selector).toMatch(/\binfinite\b/);
    // The signature is set in the self-hosted script face, in the palette's colors.
    const text = ruleBody(cosmeticsCss, /\.cf-signature-text\s*\{/);
    expect(text).toMatch(/font-family:\s*var\(--font-signature\)/);
    for (const rule of all.filter((rule) => /cf-full-art|cf-signature/.test(rule.selector))) expect(hexes(rule.body), rule.selector).toEqual([]);
  });
});

describe("R2720000 every finish on a full-art face", () => {
  /** Every non-default finish: each paints a band of itself round a full-art face's art. */
  const FINISHES = cosmeticsOf("finish")
    .filter((cosmetic) => !cosmetic.default)
    .map((cosmetic) => cosmetic.id);
  const ANIMATED = ["finish-gilded-edge", "finish-obsidian", "finish-starlit"];
  const GATE = ':root:not([data-reduce-motion="true"]) ';

  /** The rules painting the band: those whose selector reaches the panel's ::before for a finish. */
  function bandRules(): { selector: string; body: string; at: number }[] {
    return rules(cosmeticsCss).filter((rule) => rule.selector.includes(".cf-scale::before") && rule.selector.includes("[data-finish"));
  }

  /** The number after `z-index:` in the first rule of `css` whose selector `pattern` matches. */
  function zIndexOf(css: string, pattern: RegExp): number {
    const zIndex = /z-index:\s*(-?\d+)/.exec(ruleBody(css, pattern))?.[1];
    if (zIndex === undefined) throw new Error(`no z-index in ${String(pattern)}`);
    return Number(zIndex);
  }

  it("R2720000 every finish paints a band round a full-art face's art at FULL_ART_FINISH_OPACITY, under its gems, banner, stats and signature", () => {
    expect(FINISHES).toHaveLength(9);
    const base = ruleBody(cosmeticsCss, /\.cf\[data-full-art="true"\]\[data-finish\] \.cf-scale::before\s*\{/);
    expect(base).toMatch(/content:\s*""/);
    expect(base).toMatch(/position:\s*absolute/);
    expect(base).toMatch(/pointer-events:\s*none/);
    expect(base).toContain(`opacity: ${FULL_ART_FINISH_OPACITY};`);
    expect(base).toMatch(/z-index:\s*1\b/);
    // No `\s*` before the capture (#4009): it trades characters with `[^;]+` super-linearly.
    const mask = (/mask-image:([^;]+);/.exec(base)?.[1] ?? "").trimStart();
    expect(mask).toContain("transparent 14%, transparent 86%");
    expect(mask).toContain("transparent 10%, transparent 90%");
    // The band lies over the art and its scrim, and under everything the face prints.
    expect(zIndexOf(cardsCss, /\.cf\[data-full-art="true"\] \.cf-art-frame,/)).toBeLessThan(1);
    expect(zIndexOf(cardsCss, /^\.cf \.cost-gem\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(cardsCss, /^\.cf \.cf-gem\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(cardsCss, /^\.cf \.card-name\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(cardsCss, /^\.cf \.cf-crest\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(cardsCss, /^\.cf \.cf-stats\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(setmarkCss, /^\.cf \.cf-set\s*\{/m)).toBeGreaterThan(1);
    expect(zIndexOf(cosmeticsCss, /^\.cf \.cf-signature\s*\{/m)).toBeGreaterThan(1);
    // Each finish paints the band, and nothing else about it: the base rule holds the layer.
    for (const finish of FINISHES) {
      const painting = bandRules().filter((rule) => rule.selector.includes(`[data-finish="${finish}"]`));
      expect(painting.length, `${finish} paints the band`).toBeGreaterThan(0);
      expect(painting.some((rule) => /background\s*:/.test(rule.body)), `${finish}'s background`).toBe(true);
      for (const rule of painting) expect(rule.body, rule.selector).not.toMatch(/opacity|z-index|mask|inset|position/);
    }
  });

  it("R2720000 a face that is not full art draws no band", () => {
    const bands = bandRules();
    expect(bands).toHaveLength(5);
    for (const rule of bands) {
      for (const selector of rule.selector.split(",")) {
        expect(selector.trim().startsWith('.cf[data-full-art="true"][data-finish'), rule.selector).toBe(true);
      }
    }
    writeCardSettings({ fullArt: false });
    for (const finish of FINISHES) {
      wearOn("core-004", { finish });
      const { container } = render(<CardFace face={face("core-004")} worn />);
      expect(root(container).getAttribute("data-finish")).toBe(finish);
      expect(root(container).getAttribute("data-full-art")).toBeNull();
      cleanup();
    }
  });

  it("R2720000 R3340000 a full-art face wearing Gilded edge, Obsidian or Starlit moves it in a motion slot, and holds it still past the cap and with Animated foil off", () => {
    for (const id of ANIMATED) {
      expect(MOVING_FINISHES_AND_BORDERS.has(id), `${id} takes a motion slot`).toBe(true);
      const moving = gatedRules(cosmeticsCss).find(
        (rule) => rule.selector === `${GATE}.cf[data-finish="${id}"][data-cosmetic-motion="animated"]::before`,
      );
      expect(moving, `${id}'s moving rule`).toBeDefined();
      expect(moving?.body).toMatch(/animation\s*:/);
    }
    // The band never moves: no gated finish rule reaches a full-art face, and no band rule animates.
    for (const rule of gatedRules(cosmeticsCss)) {
      if (rule.selector.includes("[data-finish")) expect(rule.selector, "no gated finish rule is full art's").not.toContain("data-full-art");
    }
    for (const rule of bandRules()) expect(rule.body, rule.selector).not.toMatch(/animation|transition|transform\s*:/);
    // Past the cap a moving finish holds still, on a full-art face as on any face.
    wearOn("core-004", { finish: "finish-starlit" });
    const { container } = render(
      <>
        {Array.from({ length: COSMETIC_FOIL_ANIMATED_MAX + 1 }, (_unused, index) => (
          <CardFace key={index} face={face("core-004")} worn />
        ))}
      </>,
    );
    const faces = [...container.querySelectorAll<HTMLElement>(".cf")];
    expect(faces).toHaveLength(COSMETIC_FOIL_ANIMATED_MAX + 1);
    for (const element of faces) expect(element.getAttribute("data-full-art"), "a full face is full art").toBe("true");
    expect(faces.map((element) => element.getAttribute("data-cosmetic-motion"))).toEqual([
      "static",
      ...Array<string>(COSMETIC_FOIL_ANIMATED_MAX).fill("animated"),
    ]);
    cleanup();

    // With Animated foil off it holds still too.
    writeCardSettings({ animatedFoil: false });
    for (const id of ANIMATED) {
      wearOn("core-004", { finish: id as CosmeticId });
      const { container: single } = render(<CardFace face={face("core-004")} worn />);
      expect(root(single).getAttribute("data-full-art")).toBe("true");
      expect(root(single).getAttribute("data-finish")).toBe(id);
      expect(root(single).getAttribute("data-cosmetic-motion")).toBe("static");
      cleanup();
    }
  });
});

describe("R1953001 the chases move everywhere, and a card wears its own picks or the defaults", () => {
  /** Every Legendary and Mythic entry of the registry, the starters among them, so a new one is walked too. */
  /** Legendary and Mythic, but the Jlorious ones (R2755000) and the Fleet track's (R3335002), which nothing drops. */
  const CHASES = COSMETICS.filter(
    (cosmetic) => (cosmetic.rarity === "Legendary" || cosmetic.rarity === "Mythic") && !("jlorious" in cosmetic) && !("track" in cosmetic),
  );
  /** A Common card the catalog has, which wears every cosmetic foil (no rarity foil of its own). */
  const CARD = "core-004";
  const GATE = ':root:not([data-reduce-motion="true"]) ';

  /** Whether a rule in one of `css`'s motion gates, its selector opening with `selector`, animates. */
  function animates(css: string, selector: string): boolean {
    return gatedRules(css).some((rule) => rule.selector.startsWith(`${GATE}${selector}`) && /animation\s*:/.test(rule.body));
  }

  function motion(element: ReactElement): string | null {
    const found = render(element).container.querySelector(".cf")?.getAttribute("data-cosmetic-motion") ?? null;
    cleanup();
    return found;
  }

  it("R1953001 every Legendary and Mythic foil, finish, border, table, card back and field moves in a game, in the Collection's samples and on its mini boards", () => {
    // The chase mark is exactly Legendary and Mythic (R1333000), and every kind a player equips has
    // some, a card's full art among them since #2655 (R2655000), its version and augments since #2725 (R2725000), and the
    // emotes since #10041 (R10041002).
    expect(CHASES.map((cosmetic) => cosmetic.id)).toEqual(COSMETICS.filter((cosmetic) => cosmetic.chase).map((cosmetic) => cosmetic.id));
    expect(new Set(CHASES.map((cosmetic) => cosmetic.kind))).toEqual(new Set([...CARD_SLOT_KINDS, ...DECK_SLOT_KINDS, "fullArt", "version", "augment", "profilePicture", "profileFrame", "portrait", "emote"]));
    for (const { id } of COSMETICS) expect(isChaseCosmetic(id), id).toBe(CHASES.some((chase) => chase.id === id));
    expect(isChaseCosmetic("no-such-cosmetic")).toBe(false);

    for (const { id, kind, rarity } of CHASES) {
      switch (kind) {
        case "foil":
          expect(animates(cosmeticsCss, `.cf[data-cosmetic-foil="${id}"][data-cosmetic-motion="animated"]`), id).toBe(true);
          break;
        case "finish":
          expect(animates(cosmeticsCss, `.cf[data-finish="${id}"][data-cosmetic-motion="animated"]`), id).toBe(true);
          expect(MOVING_FINISHES_AND_BORDERS.has(id), `${id} takes a motion slot`).toBe(true);
          break;
        case "border":
          expect(animates(cosmeticsCss, `.cf[data-frame="${id}"][data-cosmetic-motion="animated"]`), id).toBe(true);
          expect(MOVING_FINISHES_AND_BORDERS.has(id), `${id} takes a motion slot`).toBe(true);
          break;
        case "cardBack":
          // Scoped to no screen, so the back moves in a game, on a tile and in a reveal alike.
          expect(animates(cosmeticsCss, `.cf-back[data-card-back="${id}"] `), id).toBe(true);
          break;
        case "table":
          expect(animates(tableCss, `${MAT}[data-table="${id}"] `), `${id} in a game`).toBe(true);
          expect(animates(collectionCss, `:is(.tavern.app-shell, .cosmetic-look) .collection-miniboard[data-table="${id}"] `), `${id}'s mini board`).toBe(true);
          break;
        case "field":
          // Scoped to no board, so the mini board's backdrop (game/Backdrop.tsx) moves as the game's does.
          expect(animates(tableCss, `.board-backdrop[data-backdrop="${id}"] `), id).toBe(true);
          break;
        case "fullArt":
          // R2655000: every Legendary and Mythic full art moves its art wherever its card prints it, by
          // its tier's class, which CardFace sets on every full face of that tier (fullArtTiers.test.tsx).
          expect(animates(cosmeticsCss, '.cf.cf-full-art--animated[data-full-art-motion="animated"] '), id).toBe(true);
          break;
        case "version": {
          // R2725000: the Full art version is still, as the Epic full art was; Animated moves it (R2725003). R2940002:
          // so is Alt full art, which Animated moves as it does Full art; R2943002: and Set showcase and Out of frame;
          // R2944002: and Prismatic. Immersive's depth moves by itself, by its attribute, which CardFace sets on every
          // full face wearing it (versionLooks5.test.tsx). R3015000: every animated level moves its picture's own
          // layers by its card's motion, drawn inside the picture (art/motion.ts, motion.test.ts), and a full-art one
          // its band too; a signed level signs itself by its class on the face.
          const look = lookOfLevel(id);
          const card = COSMETIC_OFFERS[id]?.[0] ?? "";
          if (id === VERSION_IMMERSIVE_ID) expect(animates(cardsCss, '.cf[data-immersive-motion="animated"] '), id).toBe(true);
          else if (look.signed) expect(animates(cosmeticsCss, '.cf.cf-full-art--signed[data-full-art-motion="animated"] '), id).toBe(true);
          else if (look.animated && isFullBleed(id)) expect(animates(cosmeticsCss, '.cf.cf-full-art--animated[data-full-art-motion="animated"] '), id).toBe(true);
          else if (look.animated) expect(artMotionOf(card), `${id} on ${card}`).not.toBeNull();
          else expect([VERSION_FULL_ART_ID, VERSION_ALT_FULL_ART_ID, VERSION_SET_SHOWCASE_ID, VERSION_OUT_OF_FRAME_ID, VERSION_PRISMATIC_ID]).toContain(id);
          break;
        }
        case "augment":
          // R2725000: the Signature signs itself wherever it is worn, by its class on the face. R3015000: retired, kept
          // with its owners; a signed level signs by the same class.
          expect(animates(cosmeticsCss, '.cf.cf-full-art--signed[data-full-art-motion="animated"] '), id).toBe(true);
          break;
        case "portrait":
          // R10040002: a chase hero's bust moves wherever its portrait is drawn (emotes/PortraitArt.tsx).
          expect(heroesCss, id).toMatch(/\.hero-bust\[data-move\]\s*\{[^}]*animation:[^;]*infinite/);
          expect(hasEntrance(portraitOfCosmetic(id) ?? "vanilla"), id).toBe(true);
          break;
        case "emote":
          // R10041003: a chase sticker bursts in by its rarity, over the portrait and in the Collection's preview alike.
          expect(animates(collectedCss, `.emote-sticker[data-rarity="${rarity}"]`), id).toBe(true);
          break;
        case "profilePicture":
          // R10039000: a profile face moves its drawn parts, counted as they are drawn (profile/profileFace.test.tsx).
          expect(faceLoops(id, "frame-plain"), id).toBeGreaterThan(0);
          break;
        case "profileFrame":
          expect(faceLoops("picture-lotus", id), id).toBeGreaterThan(0);
          break;
        default:
          throw new Error(`${id} is a chase of a kind no player equips`);
      }
    }

    // A tile that is not the equipped one, hovered or focused holds its pads still, as it does its
    // particles: its rule weighs what the pads' motion rules do, so it comes after them.
    const all = rules(collectionCss);
    const pause = all.find((rule) => rule.selector.includes(".collection-tile:not") && rule.selector.endsWith(".collection-miniboard__pads > span"));
    expect(pause?.body).toMatch(/animation-play-state:\s*paused/);
    const padMotions = all.filter((rule) => rule.selector.includes(".collection-miniboard[data-table=") && /animation\s*:/.test(rule.body));
    expect(padMotions.length).toBeGreaterThan(0);
    for (const rule of padMotions) expect(rule.at).toBeLessThan(pause?.at ?? 0);

    // On a face in a game and on a sample (a reveal's, the Collection's) alike.
    for (const animatedFoil of [true, false]) {
      writeCardSettings({ animatedFoil });
      const expected = animatedFoil ? "animated" : "static";
      for (const { id, kind } of CHASES) {
        if (kind !== "foil" && kind !== "finish" && kind !== "border") continue;
        writeCardPick(CARD, kind, id);
        expect(motion(<CardFace face={face(CARD)} worn />), `${id} in a game`).toBe(expected);
        writeCardPick(CARD, kind, null);
        expect(motion(<CosmeticLook id={id} cardId={CARD} />), `${id}'s sample`).toBe(expected);
      }
    }
    // A sample of what is no chase holds still.
    writeCardSettings({ animatedFoil: true });
    expect(motion(<CosmeticLook id="foil-holo-sweep" cardId={CARD} />)).toBe("static");
  });

  it("R2755000 the Jlorious card back, Mythic and no chase, draws the J★ card and moves as a chase back does", () => {
    const back = COSMETICS.find((cosmetic) => cosmetic.id === "card-back-jlorious");
    expect(back).toMatchObject({ kind: "cardBack", rarity: "Mythic", chase: false, jlorious: true });
    expect(isChaseCosmetic("card-back-jlorious")).toBe(false);
    expect(animates(cosmeticsCss, '.cf-back[data-card-back="card-back-jlorious"] ')).toBe(true);
    // The emblem draws the art on the card, and the pile, which has no emblem, takes it in its look.
    const flat = cosmeticsCss.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\s+/g, " ");
    expect(flat).toContain('.cf-back[data-card-back="card-back-jlorious"] .cf-back-emblem { height: 86%; aspect-ratio: 82 / 112; opacity: 1; background: url("/brand/jackioh-card-back.svg")');
    expect(flat).toContain('.pile[data-card-back="card-back-jlorious"] { --card-back-look: url("/brand/jackioh-card-back.svg")');
  });

  it("R8366003 the Puzzle Hall of Fame's two card backs are earned only, no chase, and drawn in CSS alone", () => {
    for (const [id, name, rarity, trackLevel] of [
      ["card-back-proof-by-construction", "Proof by Construction", "Legendary", 10],
      ["card-back-qed", "Q.E.D.", "Mythic", 20],
    ] as const) {
      const back = COSMETICS.find((cosmetic) => cosmetic.id === id);
      expect(back).toMatchObject({ kind: "cardBack", rarity, chase: false, starter: false, track: "hallOfFame", trackLevel });
      expect(COSMETIC_NAMES[id]).toBe(name);
      expect(isChaseCosmetic(id)).toBe(false);
      const look = new RegExp(`\\.pile\\[data-card-back="${id}"\\] \\{([^}]*)\\}`, "u").exec(cosmeticsCss)?.[1];
      expect(look, id).toContain("--card-back-look");
      expect(look, id).not.toContain("url(");
    }
  });

  it("R3335002 thirty Fleet rewards, earned only, no chase", () => {
    const levelOf = (cosmetic: { readonly id: string; readonly trackLevel?: number | null }): number | null => cosmetic.trackLevel ?? null;
    const fleet = COSMETICS.filter((cosmetic) => "track" in cosmetic && cosmetic.track === "fleet");
    expect(fleet).toHaveLength(FLEET_TRACK_LEVELS);
    // One a level, from the first to the last, each on the Fleet track alone.
    expect(fleet.map(levelOf)).toEqual(Array.from({ length: FLEET_TRACK_LEVELS }, (_, at) => at + 1));
    for (const cosmetic of fleet) {
      expect(cosmetic, cosmetic.id).toMatchObject({ track: "fleet", default: false, starter: false, chase: false });
      expect("card" in cosmetic, cosmetic.id).toBe(false);
      expect(earnedOnly(cosmetic), cosmetic.id).toBe(true);
      expect(isChaseCosmetic(cosmetic.id), cosmetic.id).toBe(false);
    }
    // Starship looks but for a card back, a playmat and a backdrop; the last level's the Stinkyscape hull.
    const starship: readonly string[] = STARSHIP_SLOT_KINDS;
    expect(fleet.filter((cosmetic) => !starship.includes(cosmetic.kind)).map((cosmetic) => cosmetic.id)).toEqual([
      "card-back-stinkyscape",
      "table-stinkyscape",
      "field-stinkyscape",
    ]);
    expect(fleet.at(-1)).toMatchObject({ id: "starship-hull-stinkyscape", kind: "starshipHull" });
    // The Jlorious Starship (R3335003) is earned only as the Jlorious card back is, and no chase.
    const jlorious = COSMETICS.find((cosmetic) => cosmetic.id === "starship-hull-jlorious");
    expect(jlorious).toMatchObject({ kind: "starshipHull", rarity: "Mythic", default: false, starter: false, chase: false, jlorious: true });
    expect(jlorious === undefined ? false : earnedOnly(jlorious)).toBe(true);
    expect(COSMETICS.filter((cosmetic) => earnedOnly(cosmetic)).map((cosmetic) => cosmetic.id)).toEqual([
      "card-back-jlorious",
      "starship-hull-jlorious",
      ...fleet.map((cosmetic) => cosmetic.id),
      "card-back-proof-by-construction",
      "card-back-qed",
    ]);
    // Every Starship kind's default is the standard every account owns, and nothing else of those kinds is bought.
    for (const kind of STARSHIP_SLOT_KINDS) {
      const [standard, ...rest] = cosmeticsOf(kind);
      expect(standard, kind).toMatchObject({ id: DEFAULT_CARD_COSMETICS[kind], default: true, starter: true });
      for (const cosmetic of rest) expect(earnedOnly(cosmetic), cosmetic.id).toBe(true);
    }
  });

  it("R1953001 a card with no pick of its own draws its kind's default though the synced settings hold another foil, finish and border", () => {
    const synced = { foil: "foil-void-shimmer", finish: "finish-starlit", border: "border-celestial" } as const;
    writeCosmetics(synced);
    // The synced group keeps them, as R1655000 froze its shape.
    expect(readCosmetics()).toMatchObject(synced);

    const { container } = render(
      <>
        <CardFace face={face(CARD)} worn />
        <MinionFace face={face(CARD)} unit={unit("p1", { defId: CARD })} worn />
        <OwnCopy own>
          <HoverPreview face={face(CARD)} anchor={{ left: 600, top: 200, width: 100, height: 140 }} />
        </OwnCopy>
      </>,
    );
    const faces = [...container.querySelectorAll<HTMLElement>(".cf"), ...screen.getByTestId(INSPECT_FACE).querySelectorAll<HTMLElement>(".cf")];
    expect(faces.length).toBeGreaterThanOrEqual(3);
    for (const element of faces) {
      for (const attribute of ATTRIBUTES) expect(element.getAttribute(attribute), attribute).toBeNull();
    }
    cleanup();
    closeInspect();

    writeCardPick(CARD, "border", PICKS.border);
    const cf = root(render(<CardFace face={face(CARD)} worn />).container);
    expect(cf.getAttribute("data-frame")).toBe(PICKS.border);
    expect(cf.getAttribute("data-cosmetic-foil")).toBeNull();
    expect(cf.getAttribute("data-finish")).toBeNull();
  });
});

describe("R2725004 no version or augment wears Radiant's gold", () => {
  it("R2725004 no version or augment colour is within the Radiant gold window", () => {
    // The rules that draw the Full art version's band and the augments: the signature, its ink, pen and burst.
    // R2940001: and the Sketch version's pencilled frame.
    const drawn = rules(cosmeticsCss).filter((rule) =>
      /\.cf-signature|\.cf-full-art-sweep|\.cf-full-art--animated|\.cf-full-art--signed|\[data-version="version-sketch"\]/.test(rule.selector),
    );
    expect(drawn.length).toBeGreaterThan(5);
    const colors = drawn.flatMap((rule) => colorsOf(rule.body).map((hex) => [rule.selector, hex] as const));
    expect(colors.length).toBeGreaterThan(0);
    for (const [selector, hex] of colors) expect(inRadiantGold(hex), `${selector}: #${hex}`).toBe(false);
    // The window does hold the Radiant face's own golds, so the test can fail.
    expect(inRadiantGold("ffd24a") && inRadiantGold("f6d77a")).toBe(true);

    // R2725000: a card offered Animated (R3015000: an animated level) with no motion of its own borrows one that draws no
    // gold particle.
    const borrowers = ["core-022", "core-083", "classic-044", "stinkyscape-001"].filter((id) => offeredOn(VERSION_ANIMATED_ID, id) && FULL_ART_MOTION[id] === undefined);
    expect(borrowers.length).toBeGreaterThan(1);
    for (const id of borrowers) {
      const markup = particleMarkup(artMotionFor(id), id);
      expect(markup, id).not.toBe("");
      for (const hex of hexes(markup)) expect(inRadiantGold(hex), `${id}'s particles: #${hex}`).toBe(false);
    }
  });

  it("R3013002 no stamp colour falls in Radiant's gold window", () => {
    // A proficiency stamp's fill, ink and accent at every level (stamps.css), and every other colour it draws.
    const stampsCss = sheet("stamps.css");
    const colors = rules(stampsCss).flatMap((rule) => colorsOf(rule.body).map((hex) => [rule.selector, hex] as const));
    expect(colors.length).toBeGreaterThan(0);
    for (const [selector, hex] of colors) expect(inRadiantGold(hex), `${selector}: #${hex}`).toBe(false);
    // Each level's pair is its own.
    const levels = rules(stampsCss).filter((rule) => /\[data-stamp="\d"\]$/.test(rule.selector));
    expect(levels.length).toBe(PROFICIENCY_LEVELS - 1);
  });

  it("R2725004 R3015002 a signed level's motion draws no gold on any card but a full-art card, whose own motion it keeps", () => {
    // R3015002 replaces R2949000's Signature look, its ink motion included: a signed level moves by its card's one motion,
    // so on every card it is offered on but the 21, whose own motions they kept (R2715001), it borrows one with no gold
    // particle, placed by the card's own id.
    const signed = [VERSION_FULL_ART_SIGNED_ID, VERSION_ALT_FULL_ART_SIGNED_ID, VERSION_SKETCH_FULL_ART_SIGNED_ID];
    const cards = Object.keys(CATALOG).filter((id) => signed.some((level) => offeredOn(level, id)) && FULL_ART_MOTION[id] === undefined);
    expect(cards.length).toBeGreaterThan(0);
    for (const id of cards) {
      const motion = artMotionOf(id);
      expect(motion, id).not.toBeNull();
      if (motion === null) continue;
      const colors = hexes(particleMarkup(motion, id));
      expect(colors.length, id).toBeGreaterThan(0);
      for (const hex of colors) expect(inRadiantGold(hex), `${id}'s signed level's particles: #${hex}`).toBe(false);
    }
  });

  it("R2940001 the sketch's paper and ink keep out of the Radiant gold window", () => {
    // The colours the Sketch's picture is drawn in, base and Radiant, and its frame's: the window's ring here, the
    // edge and bezel in cards.css.
    const sketchRules = [...rules(cosmeticsCss), ...rules(cardsCss)].filter((rule) => rule.selector.includes('[data-version="version-sketch"]'));
    expect(sketchRules.length).toBeGreaterThan(1);
    for (const radiant of [false, true]) {
      const colors = hexes(sketchSvg("<svg></svg>", radiant, "core-008"));
      expect(colors.length).toBeGreaterThan(0);
      for (const hex of [...colors, SKETCH_PAPER.slice(1), SKETCH_INK.slice(1)]) expect(inRadiantGold(hex), `#${hex}`).toBe(false);
    }
    // Its frame's colours are the palette's slates.
    for (const rule of sketchRules) for (const hex of colorsOf(rule.body)) expect(inRadiantGold(hex), `${rule.selector}: #${hex}`).toBe(false);
  });

  it("R2942001 Pixel's and Comic's colours keep out of the Radiant gold window", () => {
    const hex = (level: number): string => Math.round(level * 255).toString(16).padStart(2, "0");
    /** Every colour channels cut to `levels` make: 27 for three levels. */
    const cut = (levels: readonly number[]): string[] => levels.flatMap((r) => levels.flatMap((g) => levels.map((b) => `${hex(r)}${hex(g)}${hex(b)}`)));
    const mix = (top: string, under: string, alpha: number): string =>
      [0, 2, 4].map((at) => hex((alpha * parseInt(top.slice(at, at + 2), 16) + (1 - alpha) * parseInt(under.slice(at, at + 2), 16)) / 255)).join("");
    // A base face's Pixel picture is its palette's 27 colours; Comic's flat colour is its own 27, under its ink at any
    // opacity up to a dot's and to an outline's whole.
    const pixel = cut(PIXEL_LEVELS);
    const comic = cut(COMIC_LEVELS);
    expect([pixel.length, comic.length]).toEqual([27, 27]);
    const ink = COMIC_INK.slice(1);
    const inked = comic.flatMap((flat) => [0.1, 0.2, 0.3, COMIC_DOT_OPACITY, 0.6, 0.8, 1].map((alpha) => mix(ink, flat, alpha)));
    for (const color of [...pixel, ...comic, ...inked]) expect(inRadiantGold(color), `#${color}`).toBe(false);
    // The filters' own colours, base and Radiant, and the pixel name face's.
    for (const radiant of [false, true]) {
      const colors = [...hexes(pixelSvg("<svg></svg>", radiant)), ...hexes(comicSvg("<svg></svg>", radiant))];
      expect(colors.length).toBeGreaterThan(0);
      for (const color of colors) expect(inRadiantGold(color), `#${color}`).toBe(false);
    }
    for (const color of [COMIC_INK, PIXEL_NAME_INK, PIXEL_NAME_SHADOW]) expect(inRadiantGold(color.slice(1)), color).toBe(false);
    // Their frames' and banners' colours in cards.css, and Extended art's frame: the palette's, no gold.
    const partThree = rules(cardsCss).filter((rule) => /\[data-version="version-(extended-art|pixel|comic)"\]/.test(rule.selector));
    const box = partThree.filter((rule) => rule.selector.endsWith(".card-text"));
    const drawn = partThree.filter((rule) => !rule.selector.endsWith(".card-text"));
    expect(drawn.length).toBeGreaterThan(8);
    for (const rule of drawn) for (const color of colorsOf(rule.body)) expect(inRadiantGold(color), `${rule.selector}: #${color}`).toBe(false);
    // Extended art's rules box is the parchment every face's box is made of, no colour of its own.
    expect(box).toHaveLength(1);
    expect(colorsOf(box[0]?.body ?? "")).toEqual([PALETTE.get("--pal-parchment")?.slice(1)]);
  });

  it("R2943001 Set showcase's and Out of frame's colours keep out of the Radiant gold window", () => {
    const hex = (level: number): string => Math.round(level * 255).toString(16).padStart(2, "0");
    /** The colour `level` of the way from `dark` to `light`, as a tone map draws it. */
    const along = (dark: string, light: string, level: number): string =>
      [1, 3, 5].map((at) => hex(((1 - level) * parseInt(dark.slice(at, at + 2), 16) + level * parseInt(light.slice(at, at + 2), 16)) / 255)).join("");
    // Their frames, rings and banners in cards.css: the palette's, no gold.
    const partFour = rules(cardsCss).filter((rule) => /\[data-set-look=|\[data-version="version-out-of-frame"\]/.test(rule.selector));
    expect(partFour.length).toBeGreaterThan(15);
    for (const rule of partFour) for (const color of colorsOf(rule.body)) expect(inRadiantGold(color), `${rule.selector}: #${color}`).toBe(false);
    // The filters' own colours, every family on both faces (Stinkyscape's and Training Grounds' tone maps name none
    // as a `#…`: their numbers are those of the colours checked below).
    const families: ShowcaseFamily[] = ["core", "classic", "meditative", "stinkyscape", "training-grounds"];
    let named = 0;
    for (const family of families) {
      for (const radiant of [false, true]) {
        const colors = hexes(pictures.showcaseSvg("<svg></svg>", family, radiant));
        named += colors.length;
        for (const color of colors) expect(inRadiantGold(color), `${family}: #${color}`).toBe(false);
      }
    }
    expect(named).toBeGreaterThan(families.length);
    // Every SHOWCASE_* colour, and every colour the tone maps draw a base face's picture in: Meditative's ink wash and
    // Training Grounds' wood at each of their tones, and Stinkyscape's deep space all along it.
    const constants = Object.entries(pictures).filter(([name, value]) => name.startsWith("SHOWCASE_") && typeof value === "string" && value.startsWith("#"));
    expect(constants.length).toBeGreaterThan(8);
    for (const [name, value] of constants) expect(inRadiantGold(String(value).slice(1)), name).toBe(false);
    const toned = [
      ...pictures.SHOWCASE_INK_LEVELS.map((level) => along(pictures.SHOWCASE_INK, pictures.SHOWCASE_INK_PAPER, level)),
      ...pictures.SHOWCASE_WOOD_LEVELS.map((level) => along(pictures.SHOWCASE_WOOD, pictures.SHOWCASE_WOOD_LIGHT, level)),
      ...Array.from({ length: 11 }, (_, at) => along(pictures.SHOWCASE_SPACE, pictures.SHOWCASE_SPACE_LIGHT, at / 10)),
    ];
    for (const color of toned) expect(inRadiantGold(color), `#${color}`).toBe(false);
  });

  it("R2944001 Immersive's and Prismatic's colours keep out of the Radiant gold window", () => {
    const hex = (level: number): string => Math.round(Math.min(1, Math.max(0, level)) * 255).toString(16).padStart(2, "0");
    /** The colour `level` of the way from `from` to `to`, as a tone map or a gradient draws it. */
    const along = (from: string, to: string, level: number): string =>
      `#${[1, 3, 5].map((at) => hex(((1 - level) * parseInt(from.slice(at, at + 2), 16) + level * parseInt(to.slice(at, at + 2), 16)) / 255)).join("")}`;
    const steps = Array.from({ length: 11 }, (_, at) => at / 10);
    // Their rules in cards.css: Immersive's layer and Prismatic's edge, bezel and banner, the palette's, no gold.
    const partFive = rules(cardsCss).filter((rule) => /\[data-version="version-(immersive|prismatic)"\]|\[data-immersive-motion=/.test(rule.selector));
    expect(partFive.length).toBeGreaterThan(5);
    let drawn = 0;
    for (const rule of partFive) {
      const colors = colorsOf(rule.body);
      drawn += colors.length;
      for (const color of colors) expect(inRadiantGold(color), `${rule.selector}: #${color}`).toBe(false);
    }
    expect(drawn).toBeGreaterThan(10);
    // The filters' and the sheen's own colours, on both faces.
    for (const radiant of [false, true]) {
      const colors = [...hexes(pictures.depthSvg("<svg></svg>", radiant)), ...hexes(pictures.prismaticSvg("<svg></svg>", radiant))];
      expect(colors.length).toBeGreaterThan(pictures.PRISMATIC_SHEEN.length);
      for (const color of colors) expect(inRadiantGold(color), `#${color}`).toBe(false);
    }
    // Every DEPTH_* and PRISMATIC_* colour, its lists' among them.
    const constants = Object.entries(pictures)
      .filter(([name]) => name.startsWith("DEPTH_") || name.startsWith("PRISMATIC_"))
      .flatMap(([name, value]) => (Array.isArray(value) ? value : [value]).filter((each): each is string => typeof each === "string").map((each) => [name, each] as const));
    expect(constants.length).toBeGreaterThan(pictures.PRISMATIC_SPECTRUM.length + pictures.PRISMATIC_SHEEN.length);
    for (const [name, value] of constants) expect(inRadiantGold(value.slice(1)), `${name}: ${value}`).toBe(false);
    // Every colour a base face's chrome draws: the chrome all along it, each sheen's colour and all the way between its
    // neighbours, and the sheen laid over the chrome at its opacity.
    const chrome = steps.map((level) => along(pictures.PRISMATIC_CHROME_DARK, pictures.PRISMATIC_CHROME_LIGHT, level));
    const sheen = pictures.PRISMATIC_SHEEN.slice(1).flatMap((color, at) => steps.map((level) => along(pictures.PRISMATIC_SHEEN[at] ?? color, color, level)));
    const lit = chrome.flatMap((tone) => sheen.map((color) => along(tone, color, pictures.PRISMATIC_SHEEN_OPACITY)));
    for (const color of [...chrome, ...sheen, ...lit]) expect(inRadiantGold(color.slice(1)), color).toBe(false);
    // The sheen there and back: a palindrome of the spectrum.
    expect([...pictures.PRISMATIC_SHEEN].reverse()).toEqual([...pictures.PRISMATIC_SHEEN]);
    expect(pictures.PRISMATIC_SHEEN.slice(0, pictures.PRISMATIC_SPECTRUM.length)).toEqual([...pictures.PRISMATIC_SPECTRUM]);
  });

  it("R3344000 depth's colours keep out of the Radiant gold window", () => {
    // depth.css, comments stripped: the planes' ground, the glare's two gradients and the frame-break draw no colour but white.
    const depthCss = sheet("depth.css");
    const drawn = rules(depthCss).filter((rule) => /cf-glare|cf-plane|cf-planes|data-depth|data-frame-break/.test(rule.selector));
    expect(drawn.length).toBeGreaterThan(8);
    expect(/#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/.test(depthCss), "a raw colour").toBe(false);
    let named = 0;
    for (const rule of drawn) {
      const colors = colorsOf(rule.body);
      named += colors.length;
      for (const color of colors) expect(inRadiantGold(color), `${rule.selector}: #${color}`).toBe(false);
    }
    // The glare's two gradients, each of white alone, mixed with clear, which takes no hue.
    expect(named).toBe(2);
    for (const selector of [".cf-glare--art", ".cf-glare--frame"]) {
      const body = ruleBody(depthCss, new RegExp(`^${selector.replace(".", "\\.")}\\s*\\{`, "m"));
      expect(body, selector).toMatch(/color-mix\(in srgb, var\(--pal-white\) calc\(var\(--cf-glare-(art|frame), 0\) \* 100%\), transparent\)/);
    }
    // It opens no rule on a foil, a Radiant face's shimmer or the foil's pseudo-elements: those are cards.css's and cosmetics.css's.
    for (const rule of rules(depthCss)) {
      expect(rule.selector, "a foil's rule").not.toMatch(/data-foil|data-cosmetic-foil|data-radiant-face/);
      if (/::after|::before/.test(rule.selector)) expect(rule.body.trim(), `${rule.selector} only turns the planes' own off`).toBe("content: none;");
    }
  });

  it("R3017002 part 6's colours keep out of the Radiant gold window", () => {
    const hex = (level: number): string => Math.round(Math.min(1, Math.max(0, level)) * 255).toString(16).padStart(2, "0");
    const rgb = (color: string): [number, number, number] => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16) / 255) as [number, number, number];
    const of = (channels: readonly number[]): string => `#${channels.map(hex).join("")}`;
    /** The colour `level` of the way from `from` to `to`, as a tone map, a gradient or a layer at that opacity draws it. */
    const along = (from: string, to: string, level: number): string => {
      const [a, b] = [rgb(from), rgb(to)];
      return of(a.map((channel, at) => (1 - level) * channel + level * (b[at] ?? 0)));
    };
    const steps = Array.from({ length: 11 }, (_, at) => at / 10);
    const greys = steps.map((level) => of([level, level, level]));
    const prefixes = ["NIGHT_", "WATERCOLOR_", "STAINED_GLASS_", "TAROT_", "WOODCUT_", "NEON_"];
    // Every part 6 colour constant, its lists' among them.
    const constants = Object.entries(pictures)
      .filter(([name]) => prefixes.some((prefix) => name.startsWith(prefix)))
      .flatMap(([name, value]) => (Array.isArray(value) ? value : [value]).filter((each): each is string => typeof each === "string" && each.startsWith("#")).map((each) => [name, each] as const));
    expect(constants.length).toBeGreaterThanOrEqual(15);
    for (const [name, value] of constants) expect(inRadiantGold(value.slice(1)), `${name}: ${value}`).toBe(false);
    // The filters' and their markup's own colours, on both faces (Woodcut's tone map names none as a `#…`: its numbers
    // are those of the colours checked below).
    const draws = [pictures.nightSvg, pictures.watercolorSvg, pictures.stainedGlassSvg, pictures.tarotSvg, pictures.woodcutSvg, pictures.neonSvg];
    let named = 0;
    for (const radiant of [false, true]) {
      for (const draw of draws) {
        const colors = hexes(draw("<svg></svg>", radiant));
        named += colors.length;
        for (const color of colors) expect(inRadiantGold(color), `${draw.name}: #${color}`).toBe(false);
      }
    }
    expect(named).toBeGreaterThan(draws.length);
    // Night: a grey picture dimmed and mixed toward the sky, and the moon's glow over that at any strength.
    const night = greys.map((grey) => along(along("#000000", grey, pictures.NIGHT_DIM), pictures.NIGHT_SKY, pictures.NIGHT_SKY_MIX));
    const glowing = night.flatMap((tone) => steps.map((level) => along(tone, pictures.NIGHT_MOON, level * pictures.NIGHT_GLOW_OPACITY)));
    // Tarot card: its duotone all along it; Woodcut: its print at each tone, the gouges' ink over its middle one.
    const duotone = steps.map((level) => along(pictures.TAROT_DARK, pictures.TAROT_LIGHT, level));
    const printed = pictures.WOODCUT_LEVELS.map((level) => along(pictures.WOODCUT_INK, pictures.WOODCUT_PAPER, level));
    const middle = along(pictures.WOODCUT_INK, pictures.WOODCUT_PAPER, pictures.WOODCUT_LEVELS[1] ?? 0);
    const gouged = steps.map((level) => along(middle, pictures.WOODCUT_INK, level));
    // Stained-glass window: its 27 colours, lit by the light behind them (a screen of it at its opacity) and under the
    // lead at any opacity, as a blurred came's edge lies.
    const levels = pictures.STAINED_GLASS_LEVELS;
    const panes = levels.flatMap((r) => levels.flatMap((g) => levels.map((b) => [r, g, b] as const)));
    expect(panes).toHaveLength(27);
    const light = rgb(pictures.STAINED_GLASS_LIGHT).map((channel) => channel * pictures.STAINED_GLASS_GLOW_OPACITY);
    const lit = panes.map((pane) => of(pane.map((channel, at) => channel + (light[at] ?? 0) * (1 - channel))));
    const leaded = lit.flatMap((pane) => steps.map((level) => along(pane, pictures.STAINED_GLASS_LEAD, level)));
    // Neon sign: its tubes all along their range, and their glow over the wall at any strength.
    const tubes = steps.map((level) => along(pictures.NEON_TUBE_DARK, pictures.NEON_TUBE_LIGHT, level));
    const glow = tubes.flatMap((tube) => steps.map((level) => along(pictures.NEON_WALL, tube, level)));
    // The wall showing a picture at its share: never lighter than the window's floor, whatever the picture.
    const wall = [...greys, ...panes.map((pane) => of(pane))].map((color) => along(pictures.NEON_WALL, color, pictures.NEON_PICTURE_SHOW));
    for (const color of [...night, ...glowing, ...duotone, ...printed, ...gouged, ...lit, ...leaded, ...tubes, ...glow, ...wall]) {
      expect(inRadiantGold(color.slice(1)), color).toBe(false);
    }
    // The window does hold the Radiant face's own golds, so the test can fail.
    expect(inRadiantGold("ffd24a")).toBe(true);
  });
});
