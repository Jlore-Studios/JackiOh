// The one sweep over every card look (issue #8902): cards/lookSweep1.test.tsx and lookSweep2.test.tsx draw each card
// offered any level, base and Radiant, its normal face and each level it is offered, once between them, and hold on that
// one drawing what #2940's, #2942's, #2943's, #2944's and the full-art tiers' own sweeps each held: what every face
// draws (parts 1 to 5 of the versions; R2940001, R2942001, R2943001, R2944001), Full art's and the Default's levels
// (R2725001, R3015002), every face's markup apart from every other, and which pictures match and which differ. A new
// look joins STILL_VERSIONS or MOVING_LEVELS here rather than sweep the earlier ones again. Part 6's looks have their
// own sweep (cards/versionLooks6.test.tsx).

import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { showcaseFamilyOf, type ShowcaseFamily } from "../cards/art/pictures.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { resetCosmeticsForTests, writeCardLevel } from "../cards/cosmetics.ts";
import { faceModel } from "../cards/model.ts";
import { pixelNameUri } from "../cards/pixelName.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import {
  VERSION_ALT_ART_ID,
  VERSION_ALT_FULL_ART_ID,
  VERSION_ANIMATED_ID,
  VERSION_COMIC_ID,
  VERSION_EXTENDED_ART_ID,
  VERSION_FULL_ART_ANIMATED_ID,
  VERSION_FULL_ART_ID,
  VERSION_FULL_ART_SIGNED_ID,
  VERSION_IMMERSIVE_ID,
  VERSION_OUT_OF_FRAME_ID,
  VERSION_PIXEL_ID,
  VERSION_PRISMATIC_ID,
  VERSION_SET_SHOWCASE_ID,
  VERSION_SKETCH_FULL_ART_ID,
  VERSION_SKETCH_ID,
  artPictureOf,
  defaultLookOf,
  isFullBleed,
  offeredOn,
} from "../cards/versions.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";
import { facePicture } from "./artPicture.ts";
import { setReducedMotion } from "./setup.ts";

/** R2940000: part 2's versions that draw a picture of their own. */
const PART_TWO = [VERSION_ALT_ART_ID, VERSION_SKETCH_ID, VERSION_ALT_FULL_ART_ID] as const;
/** R2942000: part 3's versions. */
const PART_THREE: readonly string[] = [VERSION_EXTENDED_ART_ID, VERSION_PIXEL_ID, VERSION_COMIC_ID];
/** R2943000: part 4's versions. */
const PART_FOUR: readonly string[] = [VERSION_SET_SHOWCASE_ID, VERSION_OUT_OF_FRAME_ID];
/** R2944000: part 5's versions. */
const PART_FIVE: readonly string[] = [VERSION_IMMERSIVE_ID, VERSION_PRISMATIC_ID];
/** Every still level of parts 1 to 5's variants but the normal face (R3015000: the Sketch's full art among them). */
export const STILL_VERSIONS: readonly string[] = [VERSION_FULL_ART_ID, ...PART_TWO, VERSION_SKETCH_FULL_ART_ID, ...PART_THREE, ...PART_FOUR, ...PART_FIVE];
/** R3015000: the Default's animated level and Full art's two levels above its first. */
export const MOVING_LEVELS: readonly string[] = [VERSION_ANIMATED_ID, VERSION_FULL_ART_ANIMATED_ID, VERSION_FULL_ART_SIGNED_ID];
/** Every level the sweep draws where a card is offered it, beside its normal face. */
export const LEVELS: readonly string[] = [...STILL_VERSIONS, ...MOVING_LEVELS];

/** The restyles' filters, by version (art/pictures.ts). */
const FILTER: Readonly<Record<string, string>> = { [VERSION_PIXEL_ID]: "px-pixel", [VERSION_COMIC_ID]: "pop-comic" };
/** Each Set showcase family's filter (art/pictures.ts `showcaseSvg`). */
const SHOWCASE_FILTER: Readonly<Record<ShowcaseFamily, string>> = {
  core: "sc-core",
  classic: "sc-stone",
  meditative: "sc-ink",
  stinkyscape: "sc-space",
  "training-grounds": "sc-wood",
};
/** What no picture may hold. */
const BANNED = ["NaN", "undefined", "<text", "<title", "href"] as const;

/**
 * How many faces one test draws at most, so that no test nears the timeout on a loaded runner. A test's time follows
 * its faces, not its cards: 122 faces in one test took 2 to 4.5 s on `main`'s runners and timed out at 5 s in a merge
 * queue build (run 51205995163).
 */
export const FACES_PER_TEST = 36;
/** How many files the sweep's tests are dealt over, so that no one file is a shard's floor. */
export const SWEEP_FILES = 2;

/** The faces the sweep draws for `id`: its normal face and each level it is offered, base and Radiant. */
export function facesOf(id: string): number {
  return 2 * (1 + LEVELS.filter((level) => offeredOn(level, id)).length);
}

export function facesIn(ids: readonly string[]): number {
  return ids.reduce((sum, id) => sum + facesOf(id), 0);
}

export interface SweepTest {
  readonly set: string;
  readonly ids: readonly string[];
}

/**
 * Every drawing test: each set's cards offered any level, in the catalog's order, a new test whenever the next card
 * would take one past FACES_PER_TEST.
 */
const TESTS: readonly SweepTest[] = (() => {
  const offered = new Set(LEVELS.flatMap((level) => COSMETIC_OFFERS[level] ?? []));
  const bySet = new Map<string, string[]>();
  for (const id of Object.keys(CATALOG)) {
    if (!offered.has(id)) continue;
    const set = CATALOG[id]?.set ?? "";
    bySet.set(set, [...(bySet.get(set) ?? []), id]);
  }
  const tests: SweepTest[] = [];
  for (const [set, ids] of bySet) {
    let some: string[] = [];
    for (const id of ids) {
      if (some.length > 0 && facesIn(some) + facesOf(id) > FACES_PER_TEST) {
        tests.push({ set, ids: some });
        some = [];
      }
      some.push(id);
    }
    tests.push({ set, ids: some });
  }
  return tests;
})();

/** The tests file `file` (from 0) runs: a run of TESTS, each file's an equal share of the faces, to within one test. */
export function testsOfFile(file: number): readonly SweepTest[] {
  const total = TESTS.reduce((sum, test) => sum + facesIn(test.ids), 0);
  let before = 0;
  return TESTS.filter((test) => {
    const mine = Math.floor((before * SWEEP_FILES) / total) === file;
    before += facesIn(test.ids);
    return mine;
  });
}

/** The same storage, settings and cosmetics before and after each drawing test. */
export function registerSweepHooks(): void {
  beforeEach(() => {
    localStorage.clear();
    resetCosmeticsForTests();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });
  afterEach(async () => {
    cleanup();
    resetCosmeticsForTests();
    localStorage.clear();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
    __resetSettingsForTests();
    setReducedMotion(false);
    // jsdom 31 holds every document `facePicture` parses in a WeakRef, whose target V8 keeps until the event loop
    // turns, and synchronous tests never turn it: without this a file's thousands reach the heap limit.
    await new Promise((done) => {
      setTimeout(done, 0);
    });
  });
}

/** What is kept of one drawn face, read while it was mounted. */
interface Face {
  readonly markup: string;
  /** The whole picture, its depth planes' together (R3344000, test/artPicture.ts). */
  readonly picture: string;
  /** The art window's own CSS background, decoded: part 5's read (the backdrop on an Immersive face). */
  readonly window: string;
}

/** A picture's CSS background, decoded. */
function drawnBy(art: HTMLElement | null | undefined): string {
  return decodeURIComponent(art?.style.backgroundImage ?? "");
}

function windowOf(cf: HTMLElement): HTMLElement | null {
  return cf.querySelector<HTMLElement>(".cf-art-frame > .cf-art:not(.cf-art--cutout)");
}

function expectDrawn(drawn: string, at: string): void {
  expect(drawn, at).not.toBe("");
  for (const banned of BANNED) expect(drawn, `${at} ${banned}`).not.toContain(banned);
}

/** Set showcase's and Out of frame's marks are on their own faces alone (R2943001). */
function expectPartFourAlone(cf: HTMLElement, level: string | null, at: string): void {
  if (level !== VERSION_SET_SHOWCASE_ID) expect(cf.getAttribute("data-set-look"), at).toBeNull();
  if (level !== VERSION_OUT_OF_FRAME_ID) expect(cf.querySelector(".cf-art--cutout"), at).toBeNull();
}

/** Immersive's near layer and motion are on its own faces alone (R2944001). */
function expectImmersiveAlone(cf: HTMLElement, level: string | null, at: string): void {
  if (level === VERSION_IMMERSIVE_ID) return;
  expect(cf.querySelector(".cf-immersive"), at).toBeNull();
  expect(cf.getAttribute("data-immersive-motion"), at).toBeNull();
}

function checkNormal(cf: HTMLElement, id: string, at: string): void {
  // R3343001: a Mythic's Default draws its Full art.
  expect(cf.getAttribute("data-full-art"), at).toBe(isFullBleed(defaultLookOf(id)) ? "true" : null);
  expect(cf.querySelector(".cf-signature"), at).toBeNull();
  expect(cf.querySelector(".cf-art")?.getAttribute("data-art-picture"), at).toBeNull();
  expectPartFourAlone(cf, null, at);
  expectImmersiveAlone(cf, null, at);
}

/** What every still version's face holds, and each part's own of its versions. */
function checkStill(cf: HTMLElement, id: string, radiant: boolean, version: string, face: Face, at: string): void {
  const set = CATALOG[id]?.set ?? null;
  const full = isFullBleed(version);
  const variant = radiant ? "radiant" : "base";
  const art = cf.querySelector(".cf-art");
  const own = windowOf(cf);
  expect(cf.getAttribute("data-version"), at).toBe(version);
  expect(cf.getAttribute("data-level"), at).toBe(version);
  expect(cf.getAttribute("data-full-art"), at).toBe(full ? "true" : null);
  // Full bleed has no words; every other version keeps the normal frame's type line and rules box.
  expect(cf.querySelector(".card-type") === null, at).toBe(full);
  expect(art?.getAttribute("data-art-variant"), at).toBe(variant);
  expect(own?.getAttribute("data-art-variant"), at).toBe(variant);
  const picture = artPictureOf(version, set);
  expect(art?.getAttribute("data-art-picture"), at).toBe(picture === "normal" ? null : picture);
  expect(cf.querySelector(".cf-signature"), at).toBeNull();
  expectDrawn(face.picture, at);
  expectDrawn(face.window, `${at} window`);
  expectPartFourAlone(cf, version, at);
  expectImmersiveAlone(cf, version, at);
  if (PART_THREE.includes(version)) checkPartThree(cf, version, face, at);
  if (PART_FOUR.includes(version)) checkPartFour(cf, set, radiant, version, face, at);
  if (PART_FIVE.includes(version)) checkPartFive(cf, radiant, version, face, at);
}

/** R2942001: every part of the normal face is kept; Extended art lays the art across the face, Pixel and Comic restyle it. */
function checkPartThree(cf: HTMLElement, version: string, face: Face, at: string): void {
  for (const part of [".cost-gem", ".card-name", ".card-type", ".card-text"]) expect(cf.querySelector(part), `${at} ${part}`).not.toBeNull();
  // Extended art lays the art across the face; Pixel and Comic keep the window's shape.
  expect(cf.querySelector(".cf-art")?.classList.contains("cf-art--full"), at).toBe(version === VERSION_EXTENDED_ART_ID);
  const filter = FILTER[version];
  if (filter !== undefined) expect(face.picture, at).toContain(`filter="url(#${filter})"`);
  // Pixel sets the name in its pixel face wherever the face has every character of it.
  const name = cf.querySelector<HTMLElement>(".card-name");
  const pixelled = version === VERSION_PIXEL_ID && pixelNameUri(name?.textContent ?? "") !== null;
  expect(name?.getAttribute("data-pixel-name"), at).toBe(pixelled ? "true" : null);
  expect(name?.style.getPropertyValue("--cf-pixel-name") !== "", at).toBe(pixelled);
}

/** R2943001: every part of the normal face is kept; Set showcase wears its set's look, Out of frame cuts its subject out. */
function checkPartFour(cf: HTMLElement, set: string | null, radiant: boolean, version: string, face: Face, at: string): void {
  for (const part of [".cost-gem", ".card-name", ".card-type", ".card-text"]) expect(cf.querySelector(part), `${at} ${part}`).not.toBeNull();
  expect(cf.getAttribute("data-full-art"), at).toBeNull();
  if (version === VERSION_SET_SHOWCASE_ID) {
    // Its set's own look, its picture under its set's filter.
    const family = showcaseFamilyOf(set);
    expect(family, at).not.toBeNull();
    expect(cf.getAttribute("data-set-look"), at).toBe(family);
    expect(face.picture, at).toContain(`filter="url(#${SHOWCASE_FILTER[family ?? "core"]})"`);
    return;
  }
  // Out of frame: the window draws the backdrop, and the subject is cut out over it inside the art frame.
  const cutout = cf.querySelector<HTMLElement>(".cf-art--cutout");
  expect(cutout?.parentElement?.classList.contains("cf-art-frame"), at).toBe(true);
  expect(cutout?.getAttribute("data-art-part"), at).toBe("subject");
  expect(cutout?.getAttribute("data-art-variant"), at).toBe(radiant ? "radiant" : "base");
  expect(cutout?.getAttribute("aria-hidden"), at).toBe("true");
  expect(cf.querySelector(".cf-art")?.getAttribute("data-art-part"), at).toBe("backdrop");
  const subject = drawnBy(cutout);
  expectDrawn(subject, `${at} cutout`);
  expect(subject, at).not.toBe(face.picture);
}

/** R2944001: Immersive keeps every part of the normal face and draws its subject on a near layer; Prismatic is a full art. */
function checkPartFive(cf: HTMLElement, radiant: boolean, version: string, face: Face, at: string): void {
  // Immersive keeps every part of the normal face: the cost gem, the name, the type line and the rules box. R3343001:
  // Prismatic is a full art, keeping the cost gem and the name and leaving the type line and the rules box to the hover
  // preview.
  const full = version === VERSION_PRISMATIC_ID;
  expect(isFullBleed(version), at).toBe(full);
  for (const part of [".cost-gem", ".card-name"]) expect(cf.querySelector(part), `${at} ${part}`).not.toBeNull();
  for (const part of [".card-type", ".card-text"]) {
    if (full) expect(cf.querySelector(part), `${at} ${part}`).toBeNull();
    else expect(cf.querySelector(part), `${at} ${part}`).not.toBeNull();
  }
  expect(cf.getAttribute("data-full-art"), at).toBe(full ? "true" : null);
  const art = windowOf(cf);
  if (version === VERSION_PRISMATIC_ID) {
    expect(art?.getAttribute("data-art-picture"), at).toBe("prismatic");
    expect(art?.getAttribute("data-art-part"), at).toBeNull();
    expect(face.window, at).toContain('filter="url(#pr-chrome)"');
    expect(face.window, at).toContain('fill="url(#pr-sheen)"');
    return;
  }
  // The window draws the backdrop hazed, and the near layer the subject over it, in the window's own shape.
  expect(art?.getAttribute("data-art-picture"), at).toBe("depth");
  expect(art?.getAttribute("data-art-part"), at).toBe("backdrop");
  expect(face.window, at).toContain('filter="url(#dp-haze)"');
  const near = cf.querySelector<HTMLElement>(".cf-art-frame > .cf-immersive > .cf-art--near");
  const layer = near?.parentElement;
  const shape = [...(art?.classList ?? [])].find((name) => name.startsWith("cf-art--"));
  expect(shape, at).toBeDefined();
  expect(layer?.classList.contains(shape ?? ""), at).toBe(true);
  expect(layer?.getAttribute("aria-hidden"), at).toBe("true");
  expect(near?.getAttribute("data-art-part"), at).toBe("subject");
  expect(near?.getAttribute("data-art-picture"), at).toBeNull();
  expect(near?.getAttribute("data-art-variant"), at).toBe(radiant ? "radiant" : "base");
  const subject = drawnBy(near);
  expectDrawn(subject, `${at} near layer`);
  expect(subject, at).not.toBe(face.window);
  expect(cf.getAttribute("data-immersive-motion"), at).toBe("animated");
}

/** R2725001, R3015002: the Default's animated level and Full art's two above its first. */
function checkMoving(cf: HTMLElement, radiant: boolean, level: string, face: Face, at: string): void {
  const art = cf.querySelector(".cf-art");
  expectPartFourAlone(cf, level, at);
  expectImmersiveAlone(cf, level, at);
  // No level draws a picture of its own, and none below Full art's signed one signs.
  expect(art?.getAttribute("data-art-picture"), at).toBeNull();
  if (level !== VERSION_FULL_ART_SIGNED_ID) expect(cf.querySelector(".cf-signature"), at).toBeNull();
  if (level === VERSION_ANIMATED_ID) {
    expect(cf.getAttribute("data-art-motion"), at).toBe("animated");
    expect(face.picture, at).toContain("art-m-");
  }
  if (level === VERSION_FULL_ART_SIGNED_ID) {
    // R3015002 (replacing R2949000's Signature look): the animated full art with the signature.
    expect(cf.getAttribute("data-full-art-tier"), at).toBe("Mythic");
    expect(cf.getAttribute("data-level"), at).toBe(VERSION_FULL_ART_SIGNED_ID);
    expect(cf.querySelector(".cf-signature"), at).not.toBeNull();
    // R2725004: the Radiant marks under it.
    expect(art?.getAttribute("data-art-variant"), at).toBe(radiant ? "radiant" : "base");
    expect(cf.getAttribute("data-radiant-face"), at).toBe(radiant ? "true" : null);
    expect(face.picture, at).toContain("art-m-");
  }
}

/** What holds between the faces of one card's one side: every markup apart, and which pictures match or differ. */
function checkTogether(faces: ReadonlyMap<string, Face>, where: string): void {
  const entries = [...faces];
  const seen = new Map<string, string>();
  for (const [level, face] of entries) {
    expect(seen.get(face.markup), `${where} ${level} draws the markup of another face`).toBeUndefined();
    seen.set(face.markup, level);
  }
  const picture = (key: string): string | undefined => faces.get(key)?.picture;
  const plain = picture("normal");
  const same = (level: string, other: string): void => {
    if (faces.has(level) && faces.has(other)) expect(picture(level), `${where} ${level} beside ${other}`).toBe(picture(other));
  };
  const differs = (level: string, other: string): void => {
    if (faces.has(level) && faces.has(other)) expect(picture(level), `${where} ${level} beside ${other}`).not.toBe(picture(other));
  };
  // R2940001: Full art's picture is the normal one; Alt art's and the Sketch's are their own, and each other's neither.
  same(VERSION_FULL_ART_ID, "normal");
  for (const version of PART_TWO) differs(version, "normal");
  differs(VERSION_SKETCH_ID, VERSION_ALT_ART_ID);
  differs(VERSION_SKETCH_ID, VERSION_ALT_FULL_ART_ID);
  // Alt full art is Alt art's picture across the whole face; R3015002: the Sketch's full art the sketch.
  same(VERSION_ALT_FULL_ART_ID, VERSION_ALT_ART_ID);
  same(VERSION_SKETCH_FULL_ART_ID, VERSION_SKETCH_ID);
  // R2942001: Extended art's picture is the normal one, past its window.
  same(VERSION_EXTENDED_ART_ID, "normal");
  // Pixel's, Comic's (R2942001), Set showcase's and Out of frame's (R2943001) pictures are no other face's.
  for (const version of [VERSION_PIXEL_ID, VERSION_COMIC_ID, ...PART_FOUR]) {
    for (const [other] of entries) if (other !== version) differs(version, other);
  }
  // R2944001: nor is Immersive's or Prismatic's, as its window draws it.
  for (const version of PART_FIVE) {
    const own = faces.get(version)?.window;
    if (own === undefined) continue;
    for (const [other, face] of entries) if (other !== version) expect(own, `${where} ${version} beside ${other}`).not.toBe(face.window);
  }
  if (faces.has(VERSION_ANIMATED_ID)) expect(picture(VERSION_ANIMATED_ID), `${where} ${VERSION_ANIMATED_ID}`).not.toBe(plain);
  // R3015002: the signed level draws the animated full art's picture and motion, which the Default's animated level
  // moves the same way. A Mythic is not offered Full art's first level: its normal face is that look (R3343000).
  if (faces.has(VERSION_FULL_ART_SIGNED_ID)) {
    const signed = picture(VERSION_FULL_ART_SIGNED_ID);
    const at = `${where} ${VERSION_FULL_ART_SIGNED_ID}`;
    expect(signed, `${at} beside ${VERSION_FULL_ART_ANIMATED_ID}`).toBe(picture(VERSION_FULL_ART_ANIMATED_ID));
    expect(signed, `${at} beside ${VERSION_ANIMATED_ID}`).toBe(picture(VERSION_ANIMATED_ID));
    expect(signed, `${at} beside normal`).not.toBe(plain);
    expect(signed, `${at} beside ${VERSION_FULL_ART_ID}`).not.toBe(picture(VERSION_FULL_ART_ID) ?? plain);
  }
}

/** Every face this file has drawn, so that none is drawn twice. */
const DRAWN = new Set<string>();

/** Mounts the one face, reads it, checks it and unmounts it: one at a time, motion slots being limited. */
function drawFace(id: string, radiant: boolean, level: string | null, check: (cf: HTMLElement, face: Face, at: string) => void): Face {
  const at = `${id} ${radiant ? "Radiant" : "base"} ${level ?? "normal"}`;
  if (DRAWN.has(at)) throw new Error(`drawn twice: ${at}`);
  DRAWN.add(at);
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`no ${id}`);
  writeCardLevel(id, level);
  const { container } = render(<CardFace face={faceModel({ defId: id, def, radiant })} layout="full" worn />);
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error(`no face for ${at}`);
  const face: Face = { markup: cf.outerHTML, picture: facePicture(cf), window: drawnBy(windowOf(cf)) };
  check(cf, face, at);
  cleanup();
  return face;
}

/** Draws each of `ids` once, base and Radiant, at its normal face and every level it is offered; how many faces that was. */
export function drawSweep(ids: readonly string[]): number {
  let drawn = 0;
  for (const id of ids) {
    for (const radiant of [false, true]) {
      const faces = new Map<string, Face>();
      faces.set(
        "normal",
        drawFace(id, radiant, null, (cf, _face, at) => {
          checkNormal(cf, id, at);
        }),
      );
      for (const level of LEVELS.filter((each) => offeredOn(each, id))) {
        faces.set(
          level,
          drawFace(id, radiant, level, (cf, face, at) => {
            if (MOVING_LEVELS.includes(level)) checkMoving(cf, radiant, level, face, at);
            else checkStill(cf, id, radiant, level, face, at);
          }),
        );
      }
      checkTogether(faces, `${id} ${radiant ? "Radiant" : "base"}`);
      drawn += faces.size;
    }
  }
  return drawn;
}
