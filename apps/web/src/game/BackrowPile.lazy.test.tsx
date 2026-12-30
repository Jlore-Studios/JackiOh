// #8073: a backrow pile builds its wheel's top face only when the wheel opens. Every board
// redraw (each animation step) used to build the top card's face through the WebAssembly `faceModel`
// crossing, even though the face is drawn only inside the wheel, which mounts solely while open.

import { CATALOG } from "@jackioh/cards";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { BackrowView, PlayerView } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CHINESE, loadCardTables } from "../cards/chinese.ts";
import { faceModel, type FaceModel } from "../cards/model.ts";
import { wheelTestid } from "../cards/wheel/CardWheel.tsx";
import { stackTestid } from "../cards/wheel/StackSheet.tsx";
import { __resetSettingsForTests } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, emptySide, faceUpBackrow } from "../test/fixtures.ts";
import { face } from "../wasm/index.ts";
import Board from "./Board.tsx";
import { testid } from "./contract.ts";

// PileDepth resolves `faceModel` from this module, so the spy counts every printed-face build the
// pile path makes, with the real implementation behind it. Mocking the WebAssembly `face` instead
// would also count the `liveFace` crossings of the board's other cards and drown the assertion.
vi.mock("../cards/model.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../cards/model.ts")>();
  return { ...actual, faceModel: vi.fn(actual.faceModel) };
});

const spy = vi.mocked(faceModel);

// R10178000: a card beneath is built by `liveFace`, so its builds are counted at the crossing itself.
vi.mock("../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../wasm/index.ts")>();
  return { ...actual, face: vi.fn(actual.face) };
});

/** How many live faces of the card beneath were built. */
function beneathBuilds(): number {
  return vi.mocked(face).mock.calls.filter(([call]) => call.call === "live" && call.card.defId === BENEATH_DEF).length;
}

/** The pile top's card, seen nowhere else on the board, so the spy's calls filter cleanly. */
const PILE_DEF = "core-002";

/** A card beneath it, likewise. */
const BENEATH_DEF = "core-073";

function pileView(over: Partial<Extract<BackrowView, { faceDown: false }>> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      backrow: [faceUpBackrow("p1", { defId: PILE_DEF, type: "Field Spell", buried: 2, ...over }), null, null, null, null],
    }),
  });
}

/** The `faceModel` sources carrying the pile top's card. */
function pileSources(): { defId: string; radiant: boolean; chinese?: boolean }[] {
  return spy.mock.calls.filter(([source]) => source.defId === PILE_DEF).map(([source]) => source);
}

function pileFaces(): FaceModel[] {
  return spy.mock.results
    .map((result, index) => ({ result, index }))
    .filter(({ index }) => spy.mock.calls[index]?.[0].defId === PILE_DEF)
    .map(({ result }) => {
      if (result.type !== "return") throw new Error("the pile top build threw");
      return result.value as FaceModel;
    });
}

function badgeIn(container: HTMLElement): HTMLElement {
  const badge = container.querySelector<HTMLElement>(".backrow-pile");
  if (badge === null) throw new Error("the pile has no depth badge");
  return badge;
}

beforeEach(async () => {
  __resetSettingsForTests();
  spy.mockClear();
  await loadCardTables();
});

afterEach(() => {
  cleanup();
  __resetSettingsForTests();
});

describe("#8073 a backrow pile builds its wheel's top face only when the wheel opens", () => {
  it("a board with a buried backrow pile builds no top face while the wheel is closed", () => {
    const { container } = render(withCatalog(<Board view={pileView()} />));
    // Still browsable, and named with the whole count, without a face built.
    const zone = screen.getByTestId(testid.zone("you", "backrow", 1));
    const badge = badgeIn(container);
    expect(zone.contains(badge)).toBe(true);
    expect(badge.tagName).toBe("BUTTON");
    expect(badge.getAttribute("data-buried")).toBe("2");
    expect(badge.textContent).toBe("2");
    expect(pileSources()).toHaveLength(0);
    expect(screen.queryByTestId(stackTestid.sheet)).toBeNull();
  });

  it("opening the wheel builds the pile top exactly once, R1301 Chinese top included", () => {
    const view = pileView({ chinese: true });
    const { container, rerender } = render(withCatalog(<Board view={view} />));
    expect(pileSources()).toHaveLength(0);

    fireEvent.click(badgeIn(container));

    const sources = pileSources();
    expect(sources).toHaveLength(1);
    expect(sources[0]).toMatchObject({ defId: PILE_DEF, radiant: false, chinese: true });
    const faces = pileFaces();
    expect(faces).toHaveLength(1);
    const face = faces[0];
    if (face === undefined) throw new Error("the pile top built no face");
    // The same face a direct build gives: the Chinese name from the Chinese tables (R1301), never
    // the English fallback. (`face` is the `faceModel` return; PileDepth spreads the view's type
    // over it, so the B2.7 line below is read off the wheel.)
    expect(face.name).toBe(CHINESE[PILE_DEF]?.name);
    expect(face.name).not.toBe(CATALOG[PILE_DEF]?.name);
    const sheet = screen.getByTestId(stackTestid.sheet);
    const primary = screen
      .getAllByTestId(wheelTestid.card)
      .find((element) => element.getAttribute("data-offset") === "0");
    expect(primary?.textContent).toContain(face.name);
    expect(sheet.textContent).not.toContain(CATALOG[PILE_DEF]?.name ?? PILE_DEF);
    // B2.7: the wheel draws the top as the type the view names (the spread over the built
    // face, exactly as the per-render build did; the printed type line under it is the same too,
    // since the moved build crosses with the identical source).
    expect(primary?.querySelector(".cf")?.getAttribute("data-card-type")).toBe("Field Spell");

    // A redraw with the wheel open builds nothing again.
    rerender(withCatalog(<Board view={view} />));
    expect(pileSources()).toHaveLength(1);
  });

  it("R10178000 builds no face beneath while the wheel is closed", () => {
    const beneath = [faceUpBackrow("p1", { defId: BENEATH_DEF, type: "Field Spell" }), { faceDown: true } as const];
    const view = pileView({ beneath });
    const { container, rerender } = render(withCatalog(<Board view={view} />));
    expect(beneathBuilds()).toBe(0);
    fireEvent.click(badgeIn(container));
    expect(beneathBuilds()).toBe(1);
    // A redraw of the same view with the wheel open builds nothing again.
    rerender(withCatalog(<Board view={view} />));
    expect(beneathBuilds()).toBe(1);
  });

  it("R10178000 the open wheel follows the pile as its top leaves, and a later pile starts closed", () => {
    const lower = faceUpBackrow("p1", { defId: BENEATH_DEF, type: "Field Spell" });
    const { container, rerender } = render(withCatalog(<Board view={pileView({ beneath: [lower, { faceDown: true }] })} />));
    fireEvent.click(badgeIn(container));
    const names = (): (string | null)[] =>
      screen.getAllByTestId(wheelTestid.card).map((card) => card.getAttribute("aria-label")?.replace(/^Show /, "") ?? null);
    const [top, under] = [CATALOG[PILE_DEF]?.name, CATALOG[BENEATH_DEF]?.name];
    expect(names()).toEqual([top, under, "Unknown card"]);

    const left = pileView({ defId: BENEATH_DEF, instanceId: "left", buried: 1, beneath: [{ faceDown: true }] });
    rerender(withCatalog(<Board view={left} />));
    expect(names()).toEqual([under, "Unknown card"]);

    rerender(withCatalog(<Board view={pileView({ defId: BENEATH_DEF, instanceId: "left", buried: undefined })} />));
    expect(screen.queryByTestId(stackTestid.sheet)).toBeNull();
    rerender(withCatalog(<Board view={left} />));
    expect(screen.queryByTestId(stackTestid.sheet)).toBeNull();
  });
});
