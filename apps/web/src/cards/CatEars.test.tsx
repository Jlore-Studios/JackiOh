// R5264500: the cat ears a granted Felinor tag puts on a card, rendered on their own (CatEars.tsx): the scene
// kit's "cat-ears" part drawn about its own anchor, wholly inside the ears' view box, inked as a scene's ink
// line is, each card's from its own seed. Card.test.tsx holds where they are worn (a granted tag, on the board
// and in a hand) and R5691030 where they stand on the card.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { clearSceneDataForTests, drawKitPart, installSceneData } from "./art/scene.ts";
import { ALT_SCENE_RECIPES, SCENE_KIT, SCENE_RECIPES, drawFigure } from "./art/sceneData.ts";
import { CAT_EARS_TAG, CatEars } from "./CatEars.tsx";

/** The ears' view box: x from -9 across 18, y from -8.4 down 9. */
const VIEW_BOX = { left: -9, top: -8.4, width: 18, height: 9 } as const;

afterEach(() => {
  cleanup();
  // As the test setup installs them (src/test/lazyTables.ts), for a test that emptied the slot.
  installSceneData({ SCENE_KIT, drawFigure, SCENE_RECIPES, ALT_SCENE_RECIPES });
});

/** Every drawn path's `d`, in order. */
function pathsOf(root: ParentNode): string[] {
  return [...root.querySelectorAll("path")].map((path) => path.getAttribute("d") ?? "");
}

/** The points a path's moves, lines and arcs end on (a coordinate that is no number reads as NaN). */
function pointsOf(d: string): [number, number][] {
  return d.split(/(?=[MLAZ])/u).flatMap((command): [number, number][] => {
    const numbers = command.slice(1).trim().split(" ").filter((part) => part !== "").map(Number);
    const [x, y] = numbers.slice(-2);
    return x === undefined || y === undefined ? [] : [[x, y]];
  });
}

describe("R5264500 the cat ears", () => {
  it("R5264500 the ears are the scene kit's cat-ears part, drawn wholly inside their view box", () => {
    const { container } = render(<CatEars seed="i1" />);
    const ears = container.querySelector(".cf-cat-ears");
    expect(ears?.getAttribute("data-granted-tag")).toBe(CAT_EARS_TAG);
    expect(CAT_EARS_TAG).toBe("Felinor");
    expect(container.querySelector("svg")?.getAttribute("viewBox")).toBe(
      `${String(VIEW_BOX.left)} ${String(VIEW_BOX.top)} ${String(VIEW_BOX.width)} ${String(VIEW_BOX.height)}`,
    );
    const paths = pathsOf(container);
    expect(paths.length).toBeGreaterThan(0);
    for (const d of paths) {
      const points = pointsOf(d);
      expect(points.length, d).toBeGreaterThan(0);
      for (const [x, y] of points) {
        expect(x, d).toBeGreaterThanOrEqual(VIEW_BOX.left);
        expect(x, d).toBeLessThanOrEqual(VIEW_BOX.left + VIEW_BOX.width);
        expect(y, d).toBeGreaterThanOrEqual(VIEW_BOX.top);
        expect(y, d).toBeLessThanOrEqual(VIEW_BOX.top + VIEW_BOX.height);
      }
    }
  });

  it("R5264500 the kit's inked shapes take a scene's ink line and the others none", () => {
    const { container } = render(<CatEars seed="i1" />);
    const shapes = drawKitPart("cat-ears", { x: 0, y: 0, s: 1, flip: 1 }, "i1");
    const paths = [...container.querySelectorAll("path")];
    expect(paths.map((path) => path.getAttribute("d"))).toEqual(shapes.map((shape) => shape.d));
    expect(shapes.some((shape) => shape.inked)).toBe(true);
    expect(shapes.some((shape) => !shape.inked)).toBe(true);
    shapes.forEach((shape, i) => {
      const path = paths[i];
      expect(path?.getAttribute("fill")).toBe(shape.fill);
      expect(path?.getAttribute("stroke")).toBe(shape.inked ? "#0b0d12" : null);
      expect(path?.getAttribute("stroke-width")).toBe(shape.inked ? "0.35" : null);
    });
  });

  it("R5264500 a card's ears are drawn from its own seed, again when the card they sit on changes", () => {
    const fresh = (seed: string): string[] => {
      const { container, unmount } = render(<CatEars seed={seed} />);
      const paths = pathsOf(container);
      unmount();
      return paths;
    };
    const [first, second] = [fresh("i1"), fresh("i2")];
    expect(second, "PREMISE: two seeds twitch the ears apart").not.toEqual(first);
    // The same seed draws the same ears on every render.
    expect(fresh("i1")).toEqual(first);
    const { container, rerender } = render(<CatEars seed="i1" />);
    expect(pathsOf(container)).toEqual(first);
    rerender(<CatEars seed="i2" />);
    expect(pathsOf(container)).toEqual(second);
  });

  it("R5264500 before the scene tables load the ears draw nothing, no empty box", () => {
    clearSceneDataForTests();
    const { container } = render(<CatEars seed="i1" />);
    expect(container.innerHTML).toBe("");
  });
});
