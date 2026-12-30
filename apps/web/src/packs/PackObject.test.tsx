// The pack object (#1663). The two stylesheets it and the scene draw from animate only transform and
// opacity; they are read as text, as `fx/css.test.ts` reads its own, because Vitest stubs CSS imports.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { GLOBAL_PACK_NAME } from "@jackioh/server-config";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { setMarkOf } from "../cards/setMark.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { shopPacks } from "../shop/shop.ts";
import {
  COSMETIC_PACK,
  PACK_TEAR_MS,
  PACK_TEAR_SHIVER_MS,
  PACK_TEAR_SHIVER_PX,
  PACK_TEAR_SPRING_MS,
  PACK_TEARGLOW_SWEEP_MS,
  PACK_TILT_DEG,
} from "./packs.ts";
import PackObject, { type PackObjectState } from "./PackObject.tsx";

const ID = "object";

beforeEach(() => {
  __resetSettingsForTests();
  resetFxSettingsForTests();
});

afterEach(() => {
  cleanup();
  __resetSettingsForTests();
  resetFxSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

const object = (): HTMLElement => screen.getByTestId(ID);

describe("#1663 the pack object", () => {
  it("shows its pack's name and emblem", () => {
    const { rerender } = render(<PackObject pack="Core" size="shelf" testid={ID} />);
    expect(screen.getByTestId(`${ID}-name`)).toHaveTextContent("Core pack");
    expect(screen.getByTestId(`${ID}-emblem`)).toHaveAttribute("src", setMarkOf("Core").src);
    expect(screen.getByTestId(`${ID}-emblem`), "the emblem starts no native drag").toHaveAttribute("draggable", "false");
    expect(screen.getByTestId(`${ID}-emblem`), "the emblem decodes off the critical path").toHaveAttribute("decoding", "async");
    expect(object()).toHaveAttribute("data-pack", "Core");
    expect(object()).toHaveAttribute("data-size", "shelf");

    const emblems = new Set<string>();
    for (const [pack, name] of [
      ["Classic", "Classic pack"],
      ["Classic+", "Classic+ pack"],
      ["Meditative", "Meditative pack"],
      [GLOBAL_PACK_NAME, "Global pack"],
      [COSMETIC_PACK, "Cosmetic pack"],
    ] as const) {
      rerender(<PackObject pack={pack} size="scene" testid={ID} />);
      expect(screen.getByTestId(`${ID}-name`), pack).toHaveTextContent(name);
      expect(object(), pack).toHaveAttribute("data-pack", pack);
      expect(object(), pack).toHaveAttribute("data-size", "scene");
      const src = screen.getByTestId(`${ID}-emblem`).getAttribute("src") ?? "";
      expect(src, `${pack}'s emblem`).toMatch(/^data:image\/svg\+xml,/);
      expect(screen.getByTestId(`${ID}-emblem`), `${pack} starts no native drag`).toHaveAttribute("draggable", "false");
      expect(screen.getByTestId(`${ID}-emblem`), `${pack} decodes off the critical path`).toHaveAttribute("decoding", "async");
      emblems.add(src);
    }
    expect(emblems.size, "each pack wears its own emblem").toBe(5);
    expect(emblems.has(setMarkOf("Core").src)).toBe(false);
  });

  it("draws what it is given on its face, and nothing is named without a testid", () => {
    const { container } = render(
      <PackObject pack="Core" size="scene">
        <span>Swipe or tap to open</span>
      </PackObject>,
    );
    expect(container.querySelector(".pack-object")).toHaveTextContent("Swipe or tap to open");
    expect(container.querySelector("[data-testid]")).toBeNull();
  });

  it("moves idle, then tearing, then open on a tear, and presses on the way", () => {
    const { rerender } = render(<PackObject pack="Core" size="scene" testid={ID} />);
    expect(object(), "idle by default").toHaveAttribute("data-state", "idle");

    const states: PackObjectState[] = ["pressed", "tracking", "tearing", "waiting", "open"];
    for (const state of states) {
      rerender(<PackObject pack="Core" size="scene" state={state} testid={ID} />);
      expect(object()).toHaveAttribute("data-state", state);
    }
    expect(object().querySelectorAll(".pack-object__seal"), "a crimped seal at each end").toHaveLength(2);
    expect(object().style.getPropertyValue("--pack-tear-ms")).toBe(`${String(PACK_TEAR_MS)}ms`);
    expect(object().style.getPropertyValue("--pack-tear-spring-ms")).toBe(`${String(PACK_TEAR_SPRING_MS)}ms`);
    expect(object().style.getPropertyValue("--pack-shiver-ms")).toBe(`${String(PACK_TEAR_SHIVER_MS)}ms`);
    expect(object().style.getPropertyValue("--pack-shiver-px")).toBe(String(PACK_TEAR_SHIVER_PX));
    expect(object().style.getPropertyValue("--pack-tilt-deg")).toBe(String(PACK_TILT_DEG));
  });

  it("tracked progress is exposed on the top tear strip and waiting shivers", () => {
    const { rerender } = render(<PackObject pack="Core" size="scene" state="tracking" tearProgress={0.35} testid={ID} />);
    expect(screen.getByTestId(`${ID}-tear`)).toHaveClass("pack-object__seal--top");
    expect(object().style.getPropertyValue("--tear-progress")).toBe("0.35");

    rerender(<PackObject pack="Core" size="scene" state="waiting" tearProgress={4} tearDurationMs={270} testid={ID} />);
    expect(object()).toHaveAttribute("data-state", "waiting");
    expect(object().style.getPropertyValue("--tear-progress"), "progress is normalized").toBe("1");
    expect(object().style.getPropertyValue("--pack-tear-ms")).toBe("270ms");
    expect(readSheet("pack-object.css")).toContain('.pack-object[data-state="waiting"] .pack-object__wrap');
  });

  it("the pointer moves the sheen and the tilt through two custom properties, and lets go on leaving", () => {
    render(<PackObject pack="Core" size="scene" testid={ID} />);
    expect(object()).toHaveAttribute("data-motion", "full");
    object().getBoundingClientRect = () => ({ left: 100, top: 200, width: 200, height: 280 }) as DOMRect;

    fireEvent.pointerMove(object(), { clientX: 250, clientY: 270 });
    expect(object().style.getPropertyValue("--pack-px")).toBe("0.75");
    expect(object().style.getPropertyValue("--pack-py")).toBe("0.25");

    fireEvent.pointerMove(object(), { clientX: 900, clientY: -50 });
    expect(object().style.getPropertyValue("--pack-px"), "held within the face").toBe("1");
    expect(object().style.getPropertyValue("--pack-py")).toBe("0");

    fireEvent.pointerLeave(object());
    expect(object().style.getPropertyValue("--pack-px")).toBe("");
    expect(object().style.getPropertyValue("--pack-py")).toBe("");
  });

  it("under the panel's reduced motion it carries data-motion=reduce and the pointer moves nothing", () => {
    writeSettings({ reduceMotion: true });
    render(<PackObject pack="Core" size="scene" state="tearing" testid={ID} />);
    expect(object()).toHaveAttribute("data-motion", "reduce");
    object().getBoundingClientRect = () => ({ left: 0, top: 0, width: 100, height: 100 }) as DOMRect;
    fireEvent.pointerMove(object(), { clientX: 80, clientY: 80 });
    expect(object().style.getPropertyValue("--pack-px")).toBe("");
    expect(object().style.getPropertyValue("--pack-py")).toBe("");
    expect(object(), "it still says what state it is in").toHaveAttribute("data-state", "tearing");
  });

  it("under the effects setting's reduced motion it carries data-motion=reduce too", () => {
    setFxSettings({ motion: "reduce" });
    render(<PackObject pack="Core" size="shelf" testid={ID} />);
    expect(object()).toHaveAttribute("data-motion", "reduce");
  });

  it("R10190000 the tear wears a set-colored ring that swells past the pack", () => {
    const { rerender } = render(<PackObject pack="Stinkyscape" size="scene" state="tearing" testid={ID} />);
    expect(object().querySelector(".pack-object__ring"), "the shock ring").not.toBeNull();
    const sheet = readSheet("pack-object.css");
    expect(sheet, "the ring wears the pack's accent").toMatch(/\.pack-object__ring\s*\{[^}]*var\(--pack-accent\)/);
    expect(sheet, "the ring swells while tearing").toContain('.pack-object[data-state="tearing"] .pack-object__ring');
    expect(sheet, "the ring swells past the pack").toContain("pack-object-ring");
    expect(Number(/--pack-swell-full:\s*([\d.]+)/.exec(sheet)?.[1]), "the swell reads bigger, past twice").toBeGreaterThan(2);
    expect(sheet, "reduced motion holds the tracked strain still").toContain(
      '.pack-object[data-motion="reduce"] .pack-object__wrap',
    );

    rerender(<PackObject pack="Stinkyscape" size="scene" state="tracking" tearProgress={0.5} testid={ID} />);
    expect(object().querySelector(".pack-object__ring"), "the ring rides along before the commit").not.toBeNull();
    expect(readSheet("pack-object.css")).toContain('.pack-object[data-state="tracking"] .pack-object__wrap');
  });

  it("R10190000 the swell starts from the finger's strain and a late answer finds it still swollen", () => {
    render(<PackObject pack="Core" size="scene" state="tearing" tearFrom={0.6} testid={ID} />);
    expect(object().style.getPropertyValue("--tear-from")).toBe("0.6");
    const sheet = readSheet("pack-object.css");
    const frames = (name: string): string => {
      const open = sheet.indexOf("{", sheet.indexOf(`@keyframes ${name}`));
      return sheet.slice(open, closingBrace(sheet, open));
    };
    // The strain a finger reaches and the one the swell starts at are one formula over one pair of numbers.
    expect(sheet).toContain("scale(calc(1 + var(--tear-progress, 0) * var(--pack-strain)))");
    expect(sheet).toContain("--pack-swell-from: calc(1 + var(--tear-from, 0) * var(--pack-strain))");
    expect(frames("pack-object-swell")).toMatch(
      /from\s*\{\s*transform: scale\(var\(--pack-swell-from\)\) rotate\(calc\(var\(--tear-from, 0\) \* var\(--pack-strain-turn\)\)\)/,
    );
    expect(frames("pack-object-swell")).toMatch(/to\s*\{\s*transform: scale\(var\(--pack-swell-full\)\) rotate\(0deg\)/);
    expect(frames("pack-object-shiver").match(/scale\(var\(--pack-swell-full\)\)/g), "both ends of the shiver").toHaveLength(2);
  });

  it("R5572000 the seam glows only when a best rarity is given", () => {
    const { rerender } = render(<PackObject pack="Core" size="scene" testid={ID} />);
    expect(object(), "dark before the answer").not.toHaveAttribute("data-best");
    expect(object().style.getPropertyValue("--tear-glow")).toBe("");
    expect(object().querySelector(".pack-object__tearlight")).not.toBeNull();

    for (const [glow, token] of [
      ["Common", "--rarity-common"],
      ["Rare", "--rarity-rare"],
      ["Epic", "--rarity-epic"],
      ["Legendary", "--rarity-legendary"],
    ] as const) {
      rerender(<PackObject pack="Core" size="scene" testid={ID} glow={glow} />);
      expect(object(), glow).toHaveAttribute("data-best", glow);
      expect(object().style.getPropertyValue("--tear-glow"), glow).toBe(`var(${token})`);
    }

    rerender(<PackObject pack="Core" size="scene" testid={ID} glow="Mythic" />);
    expect(object()).toHaveAttribute("data-best", "Mythic");
    expect(object().style.getPropertyValue("--tear-glow")).toContain("linear-gradient");
    expect(object().style.getPropertyValue("--tear-glow")).toContain("var(--rarity-mythic)");
    expect(object().style.getPropertyValue("--pack-tearglow-ms")).toBe(`${String(PACK_TEARGLOW_SWEEP_MS)}ms`);
  });
});

/* the stylesheets */

function readSheet(name: string): string {
  for (const candidate of [`src/packs/${name}`, `apps/web/src/packs/${name}`]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  }
  throw new Error(`${name} not found from ${process.cwd()}`);
}

function closingBrace(src: string, open: number): number {
  let depth = 0;
  for (let i = open; i < src.length; i += 1) {
    if (src[i] === "{") depth += 1;
    else if (src[i] === "}") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return src.length;
}

describe("#1663 every pack's colors", () => {
  it("each pack the store shelves, and the cosmetic pack, has a color block of its own in pack-object.css", () => {
    const sheet = readSheet("pack-object.css");
    for (const pack of [...shopPacks(), COSMETIC_PACK]) {
      const at = sheet.indexOf(`\n[data-pack="${pack}"] {`);
      expect(at, `${pack} has its colors`).toBeGreaterThanOrEqual(0);
      expect(sheet.slice(at, closingBrace(sheet, sheet.indexOf("{", at))), pack).toContain("--pack-foil-a:");
    }
  });
});

/** Every `@keyframes name { … }` of a comment-free sheet and the properties its stops set. */
function keyframeProperties(sheet: string): Map<string, string[]> {
  const out = new Map<string, string[]>();
  const head = /@(?:-webkit-)?keyframes\s+([\w-]+)\s*\{/g;
  for (let match = head.exec(sheet); match !== null; match = head.exec(sheet)) {
    const open = match.index + match[0].length - 1;
    const body = sheet.slice(open + 1, closingBrace(sheet, open));
    const names: string[] = [];
    for (const stop of body.matchAll(/\{([^{}]*)\}/g)) {
      for (const decl of stop[1]!.split(";")) {
        const colon = decl.indexOf(":");
        if (colon > 0) names.push(decl.slice(0, colon).trim().toLowerCase());
      }
    }
    out.set(match[1]!, names);
  }
  return out;
}

/** `animation-timing-function` is a stop's easing, not a property it animates. */
const ANIMATED = new Set(["transform", "opacity", "animation-timing-function"]);

describe("#1663 the pack's stylesheets", () => {
  for (const name of ["pack-object.css", "packs.css", "altar.css"]) {
    it(`${name}: every @keyframes animates only transform and opacity`, () => {
      const keyframes = keyframeProperties(readSheet(name));
      expect(keyframes.size, `${name} has keyframes`).toBeGreaterThan(0);
      const offenders: string[] = [];
      for (const [keyframe, names] of keyframes) {
        for (const property of names) if (!ANIMATED.has(property)) offenders.push(`${keyframe}: ${property}`);
      }
      expect(offenders).toEqual([]);
    });
  }

  it("packs.css: the charge shake oscillates with alternate on a short period", () => {
    expect(readSheet("packs.css")).toContain(
      "animation: pack-charge var(--motion-fast) var(--ease-in-out) infinite alternate;",
    );
  });

  it("the pack object's shiver, swell, flash, R10190000 ring and R5572000 tearlight breathe are among them, and the check would catch a shadow", () => {
    expect([...keyframeProperties(readSheet("pack-object.css")).keys()].sort()).toEqual([
      "pack-object-flash",
      "pack-object-ring",
      "pack-object-shiver",
      "pack-object-swell",
      "pack-tearglow-breathe",
    ]);
    const bad = keyframeProperties("@keyframes x { from { transform: none; box-shadow: none } to { opacity: 0 } }");
    expect(bad.get("x")).toEqual(["transform", "box-shadow", "opacity"]);
  });
});
