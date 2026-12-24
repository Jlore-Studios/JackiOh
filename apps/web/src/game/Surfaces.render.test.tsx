// #8678: the board's leftover per-render face crossings memoize on what they draw. Every face on
// these surfaces keeps drawing what it draws today; what changes is how often the client asks the
// engine for that face. Each case renders the surface, clears the engine `face` call count, then
// re-renders with unchanged inputs (the same view object, a hover, a keystroke, a timer tick, a
// menu toggle) and expects zero new `face` calls, in the `#3609` style (`Game.render.test.tsx`).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type {
  ActionBody,
  CraftRecipe,
  GameEvent,
  MarketplaceView,
  PendingOption,
  PendingPromptView,
  PendingView,
  PlayerView,
} from "@jackioh/shared";

import { INSPECT_CLOSE, INSPECT_LIST_SHEET } from "../cards/inspect/testids.ts";
import { closeInspect } from "../cards/index.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { __resetSettingsForTests } from "../settings/index.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, pendingFor, unit, withEvents } from "../test/fixtures.ts";
import type { FaceAnswer } from "../wire/generated/FaceAnswer.ts";
import type { FaceCall } from "../wire/generated/FaceCall.ts";
import { GLITCH_DEF_ID } from "../wire/engineConfig.ts";
import type { CraftMode } from "../wire/index.ts";
import type { Interaction } from "./actions.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { DISCOVER_OPTION_LIMIT, testid } from "./contract.ts";
import { CraftEditor } from "./craft/CraftEditor.tsx";
import MarketPrompt from "./MarketPrompt.tsx";
import Marketplace from "./Marketplace.tsx";
import { BurnNotice, PileNotice, noticeTestid } from "./OverflowNotices.tsx";
import Prompt from "./Prompt.tsx";
import CardShowcase from "./showcase/CardShowcase.tsx";
import TakeoverStill from "./TakeoverStill.tsx";
import { TheirHand, TheirHandButton } from "./TheirHand.tsx";
import Zone from "./Zone.tsx";
import { resetFxSettingsForTests } from "../fx/settings.ts";

/** Every engine `face` call made since the calls were last cleared, in order. */
const calls = vi.hoisted(() => [] as FaceCall[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    face: (request: FaceCall): FaceAnswer => {
      calls.push(request);
      return real.face(request);
    },
  };
});

const lookup = lookupFromDefs(CATALOG);

/** The `live` calls for one card since the last clear. */
function liveFor(instanceId: string): FaceCall[] {
  return calls.filter((request) => request.call === "live" && request.card.instanceId === instanceId);
}

/** Whether any call since the last clear built the Glitch's face. */
function glitchCalls(): FaceCall[] {
  return calls.filter((request) => request.call === "card" && request.source.defId === GLITCH_DEF_ID);
}

function clearCalls(): void {
  calls.length = 0;
}

afterEach(() => {
  cleanup();
  act(() => {
    closeInspect();
  });
  clearCalls();
  resetLocaleForTests();
  vi.useRealTimers();
});

beforeEach(() => {
  __resetSettingsForTests();
  resetFxSettingsForTests();
});

function renderPrompt(view: PlayerView, interaction?: Interaction, legal: readonly ActionBody[] = []) {
  const onAction = vi.fn();
  const tree =
    interaction === undefined ? (
      <Prompt view={view} onAction={onAction} />
    ) : (
      <Prompt view={view} interaction={interaction} legal={legal} onAction={onAction} />
    );
  const utils = render(<CatalogContext.Provider value={lookup}>{tree}</CatalogContext.Provider>);
  return { ...utils, onAction };
}

describe("Surfaces.render: a re-render with unchanged inputs builds no face", () => {
  it("PickerTitle: picking through a modes list re-renders its title with no new face", () => {
    const view = baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "stinkyscape-163" })] }) });
    // R7962000: five factions are bare choice cards with no title; past the limit they are a titled list.
    const factions = ["Vanguard Coalition", "ETHICS", "Golden Accord", "Pegasus", "Star-jumper Core"];
    const modes = [...factions, ...Array.from({ length: DISCOVER_OPTION_LIMIT + 1 - factions.length }, (_, at) => `extra-${String(at)}`)];
    const candidates: ActionBody[] = modes.map((mode) => ({ type: "play", instanceId: "h1", modes: [mode] }));
    const interaction: Interaction = { stage: "playing", instanceId: "h1", candidates, picked: {} };
    const { rerender } = renderPrompt(view, interaction, candidates);
    // The play's card heads the title, so it can be read while its choice is open (#617).
    expect(screen.getByTestId("prompt-title-source")).toHaveTextContent("Swear Loyalities");
    expect(liveFor("h1")).toHaveLength(1);

    clearCalls();
    rerender(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} interaction={interaction} legal={candidates} onAction={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(calls).toEqual([]);
  });

  it("WaitingCard: a re-render of the sealed mulligan builds no face", () => {
    const hand = [
      card({ instanceId: "h1", defId: "core-002" }),
      card({ instanceId: "h2", defId: "core-019" }),
      card({ instanceId: "h3", defId: "core-004" }),
    ];
    const view = baseView({
      turn: 0,
      phase: "mulligan",
      you: emptySide("p1", { hand }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
      pending: { forYou: false, pendingFor: "p2" },
      mulligan: { youReady: true, opponentReady: false, kept: ["h1"] },
    });
    const { rerender } = renderPrompt(view);
    expect(screen.getByTestId("mulligan-waiting-card-h1")).toBeInTheDocument();
    expect(screen.getByTestId("mulligan-waiting-card-h2")).toBeInTheDocument();
    expect(liveFor("h1")).toHaveLength(1);

    clearCalls();
    rerender(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} onAction={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(calls).toEqual([]);
  });

  it("MarketPrompt lot: a re-render builds no face, and a language switch rebuilds", async () => {
    const lots: PendingOption[] = [
      { key: "mode:core-080", label: "Lot", defId: "core-080", cost: 30 },
      { key: "mode:core-002", label: "Lot", defId: "core-002", cost: 10 },
    ];
    const view = baseView({ pending: pendingFor("market", lots, { budget: 50 }) });
    const { rerender } = render(
      <CatalogContext.Provider value={lookup}>
        <MarketPrompt view={view} pending={view.pending as Extract<PendingView, { forYou: true }>} legal={[]} onAction={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId("prompt-option-mode:core-080")).toBeInTheDocument();

    clearCalls();
    rerender(
      <CatalogContext.Provider value={lookup}>
        <MarketPrompt view={view} pending={view.pending as Extract<PendingView, { forYou: true }>} legal={[]} onAction={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(calls).toEqual([]);

    // The locale is a memo key (R711000): a switch rebuilds every face.
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(calls.length).toBeGreaterThan(0);
  });

  it("Marketplace offer: a greyed Buy's press builds no face, and no glitch face without a glitch", () => {
    const market: MarketplaceView = { offers: [{ offer: 0, defId: "core-008", price: 40, left: 2 }], sales: [] };
    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "r9", defId: "fx-res-rare" })], marketCredits: 45 }),
      marketplace: market,
    });
    const onOpenChange = vi.fn();
    render(
      <CatalogContext.Provider value={lookup}>
        <Marketplace view={view} legal={[]} onAction={vi.fn()} open onOpenChange={onOpenChange} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(testid.marketBuy(0))).toBeInTheDocument();
    // No offer is glitched, so no crossing names the Glitch.
    expect(glitchCalls()).toEqual([]);

    clearCalls();
    // Nothing lists the lot, so the press only keeps the view for the reason line: the faces stay.
    fireEvent.click(screen.getByTestId(testid.marketBuy(0)));
    expect(calls).toEqual([]);
  });

  it("OverflowNotices: a re-render builds no face for either notice", () => {
    const returning = unit("p1", { instanceId: "u1", defId: "core-004" });
    const kept = card({ instanceId: "k1", defId: "core-002" });
    const view = baseView({
      you: emptySide("p1", { units: [returning, null, null, null, null], graveyard: [kept] }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
    });
    const pile = { kind: "libraryFull", card: { instanceId: "u1", defId: "core-004" }, outcome: "graveyard", playing: false, entry: 0 } as const;
    const burn = { card: { instanceId: "k1", defId: "core-002" }, playing: false, entry: 0 } as const;
    const { rerender } = render(
      <CatalogContext.Provider value={lookup}>
        <PileNotice notice={pile} side="you" view={view} />
        <BurnNotice notice={burn} side="you" view={view} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(noticeTestid.overflowCard("you"))).toHaveAttribute("data-face", "face");
    expect(screen.getByTestId(noticeTestid.burnCard("you"))).toHaveAttribute("data-face", "face");
    expect(liveFor("u1")).toHaveLength(1);
    expect(liveFor("k1")).toHaveLength(1);

    clearCalls();
    rerender(
      <CatalogContext.Provider value={lookup}>
        <PileNotice notice={pile} side="you" view={view} />
        <BurnNotice notice={burn} side="you" view={view} />
      </CatalogContext.Provider>,
    );
    expect(calls).toEqual([]);
  });

  it("Zone reserved bubble: heldFor crosses once per render, and a hover re-render crosses none", () => {
    const spatula = unit("p1", {
      instanceId: "spatula-p1",
      defId: "classicplus-012-8",
      attack: 10,
      maxHealth: 3,
      health: 3,
      keywords: [{ kind: "Rush" }],
      animated: { home: 2 },
    });
    const none = [false, false, false, false, false];
    const view = baseView({
      you: emptySide("p1", { units: [spatula, null, null, null, null], reserved: { units: none, backrow: [false, true, false, false, false] } }),
    });
    const { rerender } = render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="you" row="backrow" lane={2} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(testid.zone("you", "backrow", 2)).querySelector(".reserved-icon")).toHaveAttribute(
      "title",
      "Held for Frostspatula to return",
    );
    // The bubble's note and title share one computation.
    expect(liveFor("spatula-p1")).toHaveLength(1);

    clearCalls();
    rerender(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="you" row="backrow" lane={2} />
      </CatalogContext.Provider>,
    );
    expect(calls).toEqual([]);
  });

  it("TheirHand: a re-render builds no face, and the dialog reopens with none", () => {
    const cards = [
      card({ instanceId: "t1", defId: "core-002" }),
      card({ instanceId: "t2", defId: "core-019" }),
    ];
    const view = baseView({ opponent: emptySide("p2", { hand: { count: 2 } }) });
    const row = render(withCatalog(<TheirHand view={view} cards={cards} />));
    expect(screen.getByTestId("result-their-hand")).toBeInTheDocument();
    clearCalls();
    row.rerender(withCatalog(<TheirHand view={view} cards={cards} />));
    expect(calls).toEqual([]);
    row.unmount();

    render(withCatalog(<TheirHandButton view={view} cards={cards} />));
    fireEvent.click(screen.getByTestId("result-their-hand-open"));
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toBeInTheDocument();
    clearCalls();
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_LIST_SHEET)).toBeNull();
    fireEvent.click(screen.getByTestId("result-their-hand-open"));
    expect(screen.getByTestId(INSPECT_LIST_SHEET)).toBeInTheDocument();
    expect(calls).toEqual([]);
  });

  it("TakeoverStill: a re-render builds no face", () => {
    vi.useFakeTimers();
    const view = baseView();
    const onDone = vi.fn();
    const { rerender } = render(
      withCatalog(<TakeoverStill defId="core-097" instanceId="i-core-097" view={view} onDone={onDone} />),
    );
    expect(screen.getByTestId("takeover-still")).toBeInTheDocument();

    clearCalls();
    rerender(withCatalog(<TakeoverStill defId="core-097" instanceId="i-core-097" view={view} onDone={onDone} />));
    expect(calls).toEqual([]);
  });

  it("CardShowcase: a re-render and a timer tick build no face", () => {
    vi.useFakeTimers();
    const turn: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
    const played: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "e1", defId: "core-032", costPaid: 2 };
    const view = withEvents(baseView(), [turn, played]);
    const { rerender } = render(withCatalog(<CardShowcase view={withEvents(baseView(), [turn])} />));
    rerender(withCatalog(<CardShowcase view={view} />));
    expect(screen.getByTestId("showcase-live").textContent).toContain("Panther");
    expect(calls.length).toBeGreaterThan(0);

    clearCalls();
    // A hover re-render while the play still shows.
    rerender(withCatalog(<CardShowcase view={view} />));
    expect(calls).toEqual([]);

    // The timer takes the play down with no further face.
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(calls).toEqual([]);
  });

  it("CraftEditor: a keystroke that reads no new recipe builds no face", () => {
    const recipe: CraftRecipe = {
      cost: 2,
      type: "Unit",
      adjective: "Pure",
      noun: "Closure",
      attack: 5,
      health: 6,
      keywords: [],
      echo: 0,
      hats: [],
    };
    const pending: PendingPromptView = {
      forYou: true,
      choiceId: "ch-craft",
      kind: "craft",
      options: [{ key: "craft:preset-0", label: "Pure Closure", recipe }],
      min: 1,
      max: 1,
      prompt: "Craft a card",
      budget: 2,
      craftMode: "scratch" as CraftMode,
    };
    render(<CraftEditor pending={pending} onAction={vi.fn()} />);
    expect(screen.getByTestId("craft-face")).toHaveTextContent("Pure Closure");

    clearCalls();
    // Text that reads as no recipe: the code changes, the card shown does not (R1563010).
    fireEvent.change(screen.getByTestId("craft-code"), { target: { value: "not a recipe (((" } });
    expect(screen.getByTestId("craft-code-error").textContent).not.toBe("");
    expect(screen.getByTestId("craft-face")).toHaveTextContent("Pure Closure");
    expect(calls).toEqual([]);
  });

});
