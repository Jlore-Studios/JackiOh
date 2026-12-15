// #7458: in-play faces load their delivered art with the board (`loading="eager"`), while grids,
// dialogs, previews, sheets and the log keep today's `loading="lazy"`. The manifest mock lists every
// catalog card as having real art, so every face below draws the real branch (CardArt's injected
// `manifest` prop covers the single-face cases in CardArt.test.tsx; faces take no manifest prop).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import Prompt from "../game/Prompt.tsx";
import { renderBoard, withCatalog } from "../test/board.tsx";
import { def } from "../test/catalog.ts";
import { baseView, card, emptySide, fullBoardView, pendingFor, unit, waitingPending } from "../test/fixtures.ts";
import { CardFace } from "./CardFace.tsx";
import { MinionFace } from "./MinionFace.tsx";
import { ART_MANIFEST, artUrl } from "./art/manifest.ts";
import { faceModel } from "./model.ts";

vi.mock("./art/manifest.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("./art/manifest.ts")>();
  const cards = await import("@jackioh/cards");
  return {
    ...real,
    ART_MANIFEST: Object.fromEntries(Object.keys(cards.CATALOG).map((id) => [id, { base: true }])),
  };
});

afterEach(cleanup);

const lookup = lookupFromDefs(CATALOG);

function artOf(root: Element): HTMLImageElement {
  const img = root.querySelector<HTMLImageElement>("img.cf-art-img");
  if (img === null) throw new Error("face rendered no delivered art img");
  return img;
}

describe("#7458 in-play art loads eagerly", () => {
  it("a grid face still renders delivered art lazy", () => {
    const { container } = render(<CardFace face={faceModel({ defId: "core-002", def: def("core-002"), radiant: false })} layout="full" lazyArt />);
    const img = artOf(container);
    expect(img.getAttribute("loading")).toBe("lazy");
    expect(img.getAttribute("fetchpriority")).toBeNull();
  });

  it("an in-play face renders delivered art eager with the same src as the grid face", () => {
    const face = faceModel({ defId: "core-002", def: def("core-002"), radiant: false });
    const { container } = render(<CardFace face={face} layout="full" eagerArt />);
    const img = artOf(container);
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
    expect(img.getAttribute("decoding")).toBe("async");
    expect(img.getAttribute("alt")).toBe("");
    expect(img.getAttribute("fetchpriority")).toBeNull();
    cleanup();
    const gridSrc = artOf(render(<CardFace face={face} layout="full" lazyArt />).container).getAttribute("src");
    expect(img.getAttribute("src")).toBe(gridSrc);
  });

  it("fetchPriority high rides only on the marked hand face", () => {
    const face = faceModel({ defId: "core-002", def: def("core-002"), radiant: false });
    const { container } = render(<CardFace face={face} layout="full" eagerArt fetchPriority="high" />);
    expect(artOf(container).getAttribute("fetchpriority")).toBe("high");
  });

  it("a minion face in play renders eager, and lazy by default", () => {
    const face = faceModel({ defId: "core-004", def: def("core-004"), radiant: false });
    const lazy = render(<MinionFace face={face} unit={unit("p1", { defId: "core-004" })} />);
    expect(artOf(lazy.container).getAttribute("loading")).toBe("lazy");
    cleanup();
    const eager = render(<MinionFace face={face} unit={unit("p1", { defId: "core-004" })} eagerArt />);
    const img = artOf(eager.container);
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("src")).toBe(artUrl("core-004", false, ART_MANIFEST)?.src);
  });

  it("a card without delivered art draws exactly as before, eager mark or not", () => {
    const { container } = render(<CardFace face={faceModel({ defId: "core-999", name: "Nobody", type: "Spell", radiant: false })} eagerArt fetchPriority="high" />);
    const art = container.querySelector(".cf-art");
    expect(art?.getAttribute("data-art")).toBe("procedural");
    expect(container.querySelector("img.cf-art-img")).toBeNull();
  });

  it("a mounted board loads every in-play face eagerly, high priority only in the own hand", () => {
    const container = renderBoard(fullBoardView());
    const roots = [...container.querySelectorAll('[data-testid^="card-"], [data-testid^="hand-card-"]')];
    const imgs = roots.flatMap((root) => [...root.querySelectorAll<HTMLImageElement>("img.cf-art-img")]);
    expect(imgs.length).toBeGreaterThan(0);
    let hand = 0;
    let field = 0;
    for (const img of imgs) {
      expect(img.getAttribute("loading")).toBe("eager");
      if (img.closest('[data-testid^="hand-card-"]') !== null) {
        hand += 1;
        expect(img.getAttribute("fetchpriority")).toBe("high");
      } else {
        field += 1;
        expect(img.getAttribute("fetchpriority")).toBeNull();
      }
    }
    expect(hand).toBeGreaterThan(0);
    expect(field).toBeGreaterThan(0);
  });

  it("a Discover prompt's options load eagerly without a priority boost", () => {
    const offered = ["core-043", "core-055", "core-066"];
    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "discover",
        offered.map((defId) => ({ key: `mode:${defId}`, label: defId, defId })),
      ),
    });
    render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
    for (const defId of offered) {
      const option = screen.getByTestId(`prompt-option-mode:${defId}`);
      const img = artOf(option);
      expect(img.getAttribute("loading"), defId).toBe("eager");
      expect(img.getAttribute("fetchpriority"), defId).toBeNull();
    }
  });

  it("the mulligan waiting hand loads eagerly without a priority boost", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      }),
      opponent: emptySide("p2", { hand: { count: 2 } }),
      pending: waitingPending,
      mulligan: { youReady: true, opponentReady: false, kept: ["h1"] },
    });
    render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
    for (const instanceId of ["h1", "h2"]) {
      const waiting = screen.getByTestId(`${testid.mulliganWaiting}-card-${instanceId}`);
      const img = artOf(waiting);
      expect(img.getAttribute("loading"), instanceId).toBe("eager");
      expect(img.getAttribute("fetchpriority"), instanceId).toBeNull();
    }
  });
});
