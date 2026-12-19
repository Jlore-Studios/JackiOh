// #7458: in-play faces load their delivered art with the board (`loading="eager"`), while grids,
// dialogs, previews, sheets and the log keep today's `loading="lazy"`. The manifest mock lists every
// catalog card as having real art, so every face below draws the real branch (CardArt's injected
// `manifest` prop covers the single-face cases in CardArt.test.tsx; faces take no manifest prop).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import type { MarketplaceView } from "@jackioh/shared";

import type { Interaction } from "../game/actions.ts";
import { lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import Marketplace from "../game/Marketplace.tsx";
import { BurnNotice, PileNotice } from "../game/OverflowNotices.tsx";
import Prompt from "../game/Prompt.tsx";
import TakeoverStill from "../game/TakeoverStill.tsx";
import { TheirHand, theirHandEntries } from "../game/TheirHand.tsx";
import { renderBoard, withCatalog } from "../test/board.tsx";
import { def } from "../test/catalog.ts";
import { baseView, card, emptySide, faceUpBackrow, fullBoardView, pendingFor, unit, waitingPending } from "../test/fixtures.ts";
import { CardFace } from "./CardFace.tsx";
import { MinionFace } from "./MinionFace.tsx";
import { ART_MANIFEST, artUrl } from "./art/manifest.ts";
import { CardListSheet } from "./inspect/CardList.tsx";
import { HoverPreview } from "./inspect/HoverPreview.tsx";
import { InspectSheet } from "./inspect/InspectSheet.tsx";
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

  it("a mulligan prompt's options load eagerly at high priority, as the hand's do", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 0, max: 2, prompt: "Keep which cards?" },
      ),
    });
    render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
    for (const key of ["h1", "h2"]) {
      const img = artOf(screen.getByTestId(`prompt-option-${key}`));
      expect(img.getAttribute("loading"), key).toBe("eager");
      expect(img.getAttribute("fetchpriority"), key).toBe("high");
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

describe("#7678 in-match faces load eagerly", () => {
  it("market lot renders delivered art eager at high priority", () => {
    const view = baseView({
      pending: pendingFor(
        "market",
        [
          { key: "mode:core-002", label: "Lot", defId: "core-002", cost: 30 },
          { key: "none", label: "Leave" },
        ],
        { budget: 50 },
      ),
    });
    render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
    const img = artOf(screen.getByTestId("prompt-option-mode:core-002"));
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("fetchpriority")).toBe("high");
    expect(img.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
  });

  it("marketplace offer renders delivered art eager at high priority", () => {
    const market: MarketplaceView = { offers: [{ offer: 0, defId: "core-002", price: 40, left: 2 }], sales: [] };
    const view = baseView({ you: emptySide("p1", { marketCredits: 45 }), marketplace: market });
    const { container } = render(withCatalog(<Marketplace view={view} legal={[]} onAction={vi.fn()} open onOpenChange={vi.fn()} />, lookup));
    const face = container.querySelector(".marketplace-face");
    if (face === null) throw new Error("the open shop drew no offer face");
    const img = artOf(face);
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("fetchpriority")).toBe("high");
    expect(img.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
  });

  // #8258: high priority marks exactly the decision-blocking eager faces. The mulligan picker,
  // the market lot, the Marketplace offer and the own hand are the choice the player is reading,
  // so their art paints first; every other eager site stays unboosted, each for its own reason,
  // so a new eager screen cannot gain priority without updating this pin.
  it("every decision-blocking eager face is high priority, every other eager site is not", () => {
    const sites: Array<{ name: string; priority: "high" | null; render: () => HTMLImageElement }> = [
      {
        // The opening keep/redraw choice paints first, as the hand's faces do (#8170).
        name: "mulligan picker",
        priority: "high",
        render: () => {
          const view = baseView({
            you: emptySide("p1", {
              hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
            }),
            opponent: emptySide("p2", { hand: { count: 3 } }),
            pending: pendingFor(
              "mulligan",
              [
                { key: "h1", label: "One", instanceId: "h1" },
                { key: "h2", label: "Two", instanceId: "h2" },
              ],
              { min: 0, max: 2, prompt: "Keep which cards?" },
            ),
          });
          render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
          return artOf(screen.getByTestId("prompt-option-h1"));
        },
      },
      {
        // The lots on the stall are the decision in front of the player.
        name: "market lot",
        priority: "high",
        render: () => {
          const view = baseView({
            pending: pendingFor(
              "market",
              [
                { key: "mode:core-002", label: "Lot", defId: "core-002", cost: 30 },
                { key: "none", label: "Leave" },
              ],
              { budget: 50 },
            ),
          });
          render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
          return artOf(screen.getByTestId("prompt-option-mode:core-002"));
        },
      },
      {
        // The offers in the open shop are the decision in front of the player.
        name: "marketplace offer",
        priority: "high",
        render: () => {
          const market: MarketplaceView = { offers: [{ offer: 0, defId: "core-002", price: 40, left: 2 }], sales: [] };
          const view = baseView({ you: emptySide("p1", { marketCredits: 45 }), marketplace: market });
          const { container } = render(
            withCatalog(<Marketplace view={view} legal={[]} onAction={vi.fn()} open onOpenChange={vi.fn()} />, lookup),
          );
          const face = container.querySelector(".marketplace-face");
          if (face === null) throw new Error("the open shop drew no offer face");
          return artOf(face);
        },
      },
      {
        // The viewer's own hand on a board keeps the priority #8170 gave it.
        name: "own hand on a board",
        priority: "high",
        render: () => {
          const container = renderBoard(fullBoardView());
          const img = container
            .querySelector('[data-testid^="hand-card-"]')
            ?.querySelector<HTMLImageElement>("img.cf-art-img");
          if (img === null || img === undefined) throw new Error("the board drew no hand face");
          return img;
        },
      },
      {
        // Discover options paint after the first paint, so they take no boost (Prompt firstPaint).
        name: "discover option",
        priority: null,
        render: () => {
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
          return artOf(screen.getByTestId("prompt-option-mode:core-043"));
        },
      },
      {
        // Mulligan-waiting cards repeat picker faces the browser just fetched.
        name: "mulligan-waiting card",
        priority: null,
        render: () => {
          const view = baseView({
            you: emptySide("p1", {
              hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
            }),
            opponent: emptySide("p2", { hand: { count: 2 } }),
            pending: waitingPending,
            mulligan: { youReady: true, opponentReady: false, kept: ["h1"] },
          });
          render(withCatalog(<Prompt view={view} onAction={vi.fn()} />, lookup));
          return artOf(screen.getByTestId(`${testid.mulliganWaiting}-card-h1`));
        },
      },
      {
        // Game-over Their-hand faces decide nothing.
        name: "their hand",
        priority: null,
        render: () => {
          render(withCatalog(<TheirHand view={baseView()} cards={[card({ instanceId: "t0", defId: "core-002" })]} />, lookup));
          const section = screen.getByTestId("result-their-hand");
          const img = section.querySelector<HTMLImageElement>("img.cf-art-img");
          if (img === null) throw new Error("the revealed hand drew no delivered art img");
          return img;
        },
      },
      {
        // The takeover still decides nothing.
        name: "takeover still",
        priority: null,
        render: () => {
          render(withCatalog(<TakeoverStill defId="core-002" instanceId="i-core-002" view={baseView()} onDone={vi.fn()} />, lookup));
          return artOf(screen.getByTestId("takeover-still"));
        },
      },
      {
        // Burn and library notices are transient overlays.
        name: "pile notice",
        priority: null,
        render: () => {
          const pile = render(
            withCatalog(
              <PileNotice
                notice={{ kind: "libraryFull", card: { instanceId: "c1", defId: "core-002" }, outcome: "notCreated", playing: false, entry: 0 }}
                side="you"
                view={baseView()}
              />,
              lookup,
            ),
          );
          return artOf(pile.container);
        },
      },
      {
        // Burn and library notices are transient overlays.
        name: "burn notice",
        priority: null,
        render: () => {
          const burn = render(
            withCatalog(<BurnNotice notice={{ card: { instanceId: "c2", defId: "core-019" }, playing: false, entry: 0 }} side="you" view={baseView()} />, lookup),
          );
          return artOf(burn.container);
        },
      },
      {
        // Choice cards paint seeded art locally where fetch priority does not apply; the one
        // option that wears a card picture stays eager without a boost.
        name: "choice card wearing a card picture",
        priority: null,
        render: () => {
          const activations = [
            { ability: "beam", label: "Beam", usesLeft: 1, usable: true, printedOn: { defId: "core-002" } },
            { ability: "plain", label: "Plain", usesLeft: 1, usable: true },
          ];
          const view = baseView({
            you: emptySide("p1", {
              backrow: [faceUpBackrow("p1", { instanceId: "h1", defId: "classic-020", activations }), null, null, null, null],
            }),
            opponent: emptySide("p2", { hand: { count: 3 } }),
          });
          const interaction: Interaction = {
            stage: "activating",
            instanceId: "h1",
            candidates: activations.map((a) => ({ type: "activate", instanceId: "h1", ability: a.ability })),
            picked: {},
            cardAbilities: activations.map((a) => a.ability),
          };
          render(withCatalog(<Prompt view={view} interaction={interaction} legal={interaction.candidates} onAction={vi.fn()} />, lookup));
          return artOf(screen.getByTestId("prompt-option-beam"));
        },
      },
      {
        // In-play Minion faces load with the board, as #7458 intends.
        name: "in-play minion",
        priority: null,
        render: () => {
          const face = faceModel({ defId: "core-004", def: def("core-004"), radiant: false });
          const eager = render(<MinionFace face={face} unit={unit("p1", { defId: "core-004" })} eagerArt />);
          return artOf(eager.container);
        },
      },
    ];
    for (const site of sites) {
      const img = site.render();
      expect(img.getAttribute("loading"), site.name).toBe("eager");
      if (site.priority === null) expect(img.getAttribute("fetchpriority"), site.name).toBeNull();
      else expect(img.getAttribute("fetchpriority"), site.name).toBe(site.priority);
      cleanup();
    }
  });

  it("overflow notice cards render delivered art eager, and the sheet they open stays lazy", () => {
    const view = baseView();
    const pile = render(
      withCatalog(
        <PileNotice
          notice={{ kind: "libraryFull", card: { instanceId: "c1", defId: "core-002" }, outcome: "notCreated", playing: false, entry: 0 }}
          side="you"
          view={view}
        />,
        lookup,
      ),
    );
    const pileImg = artOf(pile.container);
    expect(pileImg.getAttribute("loading")).toBe("eager");
    expect(pileImg.getAttribute("fetchpriority")).toBeNull();
    expect(pileImg.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
    cleanup();
    const burn = render(
      withCatalog(<BurnNotice notice={{ card: { instanceId: "c2", defId: "core-019" }, playing: false, entry: 0 }} side="you" view={view} />, lookup),
    );
    const burnImg = artOf(burn.container);
    expect(burnImg.getAttribute("loading")).toBe("eager");
    expect(burnImg.getAttribute("fetchpriority")).toBeNull();
    expect(burnImg.getAttribute("src")).toBe(artUrl("core-019", false, ART_MANIFEST)?.src);
    cleanup();
    // The sheet a notice opens carries the definition's face, which keeps loading lazily.
    render(<InspectSheet face={faceModel({ defId: "core-002", def: def("core-002"), radiant: false })} onClose={vi.fn()} />);
    expect(artOf(screen.getByTestId("inspect-sheet")).getAttribute("loading")).toBe("lazy");
  });

  it("takeover still renders delivered art eager", () => {
    render(withCatalog(<TakeoverStill defId="core-002" instanceId="i-core-002" view={baseView()} onDone={vi.fn()} />, lookup));
    const img = artOf(screen.getByTestId("takeover-still"));
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("fetchpriority")).toBeNull();
    expect(img.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
  });

  it("result revealed hand renders delivered art eager, and its dialog entries stay lazy", () => {
    const cards = [card({ instanceId: "t0", defId: "core-002" }), card({ instanceId: "t1", defId: "core-019", radiant: true })];
    const view = baseView();
    render(withCatalog(<TheirHand view={view} cards={cards} />, lookup));
    const section = screen.getByTestId("result-their-hand");
    const imgs = [...section.querySelectorAll<HTMLImageElement>("img.cf-art-img")];
    expect(imgs).toHaveLength(2);
    expect(imgs[0]?.getAttribute("loading")).toBe("eager");
    expect(imgs[0]?.getAttribute("fetchpriority")).toBeNull();
    expect(imgs[0]?.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
    expect(imgs[1]?.getAttribute("loading")).toBe("eager");
    expect(imgs[1]?.getAttribute("fetchpriority")).toBeNull();
    expect(imgs[1]?.getAttribute("src")).toBe(artUrl("core-019", true, ART_MANIFEST)?.src);
    cleanup();
    // The list dialog the result chip opens draws the same entries lazily.
    render(<CardListSheet title="Their hand" entries={theirHandEntries(lookup, view, cards)} onClose={vi.fn()} />);
    const lazy = [...screen.getByTestId("inspect-list-sheet").querySelectorAll<HTMLImageElement>("img.cf-art-img")];
    expect(lazy.length).toBeGreaterThan(0);
    for (const img of lazy) expect(img.getAttribute("loading")).toBe("lazy");
  });

  it("choice card wearing a card picture renders delivered art eager, and a seeded one draws no delivered file", () => {
    const activations = [
      { ability: "beam", label: "Beam", usesLeft: 1, usable: true, printedOn: { defId: "core-002" } },
      { ability: "plain", label: "Plain", usesLeft: 1, usable: true },
    ];
    const view = baseView({
      you: emptySide("p1", {
        backrow: [faceUpBackrow("p1", { instanceId: "h1", defId: "classic-020", activations }), null, null, null, null],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    const interaction: Interaction = {
      stage: "activating",
      instanceId: "h1",
      candidates: activations.map((a) => ({ type: "activate", instanceId: "h1", ability: a.ability })),
      picked: {},
      cardAbilities: activations.map((a) => a.ability),
    };
    render(withCatalog(<Prompt view={view} interaction={interaction} legal={interaction.candidates} onAction={vi.fn()} />, lookup));
    const img = artOf(screen.getByTestId("prompt-option-beam"));
    expect(img.getAttribute("loading")).toBe("eager");
    expect(img.getAttribute("fetchpriority")).toBeNull();
    expect(img.getAttribute("src")).toBe(artUrl("core-002", false, ART_MANIFEST)?.src);
    cleanup();
    // No card picture to wear: the seeded choice card still draws procedurally, with no delivered img.
    const pending = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h0", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor("mode", [
        { key: "mode:discard", label: "Discard 1" },
        { key: "mode:exile", label: "Exile 1" },
      ]),
    });
    render(withCatalog(<Prompt view={pending} onAction={vi.fn()} />, lookup));
    expect(screen.getByTestId("prompt-option-mode:discard").querySelector("img.cf-art-img")).toBeNull();
  });

  it("browsing faces still render delivered art lazy", () => {
    const face = faceModel({ defId: "core-002", def: def("core-002"), radiant: false });
    // A default face, as the collection pool grid's lazy faces draw without the eager mark.
    const plain = render(<CardFace face={face} layout="full" />);
    expect(artOf(plain.container).getAttribute("loading")).toBe("lazy");
    cleanup();
    // The inspect sheet a log line, notice, lot or revealed hand opens.
    render(<InspectSheet face={face} onClose={vi.fn()} />);
    expect(artOf(screen.getByTestId("inspect-sheet")).getAttribute("loading")).toBe("lazy");
    cleanup();
    // The pile browser's list, which is also the revealed-hand dialog.
    render(<CardListSheet title="Pile" entries={[{ key: "e1", face }]} onClose={vi.fn()} />);
    expect(artOf(screen.getByTestId("inspect-list-sheet")).getAttribute("loading")).toBe("lazy");
    cleanup();
    // The hover preview.
    render(<HoverPreview face={face} anchor={{ left: 0, top: 0, width: 10, height: 10 }} />);
    expect(artOf(screen.getByTestId("inspect-hover")).getAttribute("loading")).toBe("lazy");
  });
});
