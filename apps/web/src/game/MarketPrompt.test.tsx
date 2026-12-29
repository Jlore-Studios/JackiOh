// ME-MARKET (Meditative #42 CN Flea Market, R1000–R1002): the night market's stall. The view is a
// fixture shaped as the engine's `viewFor` builds a `market` prompt (lots `mode:<defId>` with their
// price as `cost`, barters `instance:<id>` with their yuan written negative, Leave `none`, the yuan
// left as `budget`); the stall must send exactly `{ type: "answer", choiceId, selection }`.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { PendingOption, PlayerView } from "@jackioh/shared";

import { INSPECT_HOVER, INSPECT_SHEET, closeInspect } from "../cards/index.ts";
import { INSPECT_COMPLEXITY } from "../cards/inspect/testids.ts";
import { LONG_PRESS_MS } from "../cards/inspect/index.ts";
import es from "../i18n/es.json";
import { resetLocaleForTests, setLocaleForTests } from "../i18n/i18n.ts";
import zhCN from "../i18n/zh-CN.json";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import Prompt from "./Prompt.tsx";
import { baseView, pendingFor, waitingPending } from "../test/fixtures.ts";

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
});

const lookup = lookupFromDefs(CATALOG);

const LOT: PendingOption = { key: "mode:core-080", label: "Lot", defId: "core-080", cost: 30 };
const AI_LOT: PendingOption = { key: "mode:classicplus-t-ai-01", label: "AI lot", defId: "classicplus-t-ai-01", cost: 15 };
const BARTER: PendingOption = { key: "instance:h1", label: "Traded", instanceId: "h1", defId: "core-005", cost: -30 };
const LEAVE: PendingOption = { key: "none", label: "Leave" };
const RADIANT_LOT: PendingOption = {
  key: "mode:core-080:radiant",
  label: "Lot",
  defId: "core-080",
  cost: 60,
  radiant: true,
};

function marketView(options: PendingOption[]): PlayerView {
  return baseView({ pending: pendingFor("market", options, { budget: 50 }) });
}

function renderMarket(view: PlayerView) {
  const onAction = vi.fn();
  render(
    <CatalogContext.Provider value={lookup}>
      <Prompt view={view} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return onAction;
}

function sent(onAction: ReturnType<typeof vi.fn>, selection: unknown[]): void {
  expect(onAction).toHaveBeenCalledTimes(1);
  expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection });
}

describe("R1000 the night market's stall", () => {
  it("R1000 shows the lots with their prices and the purse", () => {
    renderMarket(marketView([LOT, AI_LOT, LEAVE]));
    const modal = screen.getByTestId("prompt-modal");
    expect(modal.getAttribute("data-prompt-kind")).toBe("market");
    expect(screen.getByTestId("market-purse")).toHaveTextContent("¥50");
    expect(screen.getByTestId("prompt-option-mode:core-080")).toHaveTextContent("¥30");
    expect(screen.getByTestId("prompt-option-mode:classicplus-t-ai-01")).toHaveTextContent("¥15");
    expect(screen.getByRole("button", { name: "Lot, 30 yuan" })).toBeInTheDocument();
    // R432: a price is yuan, never a card's "cost N".
    expect(modal.textContent ?? "").not.toMatch(/cost \d/i);
    expect(screen.queryByTestId("market-empty")).toBeNull();
  });

  it("R831002 a lot sold on its Radiant face shows that face and answers its own option, not the base lot", () => {
    const onAction = renderMarket(marketView([LOT, RADIANT_LOT, LEAVE]));
    const radiant = screen.getByTestId("prompt-option-mode:core-080:radiant");
    expect(radiant).toHaveTextContent("¥60");
    expect(radiant.querySelector('[data-radiant-face="true"]')).not.toBeNull();
    expect(screen.getByTestId("prompt-option-mode:core-080").querySelector('[data-radiant-face="true"]')).toBeNull();
    fireEvent.click(radiant);
    sent(onAction, [{ pick: "mode", option: "core-080:radiant" }]);
  });

  it("R1000 a lot answers its card, and Leave answers none", () => {
    const onAction = renderMarket(marketView([LOT, LEAVE]));
    fireEvent.click(screen.getByTestId("prompt-option-mode:core-080"));
    sent(onAction, [{ pick: "mode", option: "core-080" }]);
    cleanup();
    const leaving = renderMarket(marketView([LOT, LEAVE]));
    fireEvent.click(screen.getByTestId("prompt-option-none"));
    sent(leaving, [{ pick: "none" }]);
  });

  it("R1001 a barter shows what it adds and answers its instance; with none offered there is no barter section", () => {
    const onAction = renderMarket(marketView([LOT, BARTER, LEAVE]));
    expect(screen.getByTestId("prompt-option-instance:h1")).toHaveTextContent("+¥30");
    expect(screen.getByRole("region", { name: "Barter from your hand" })).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("prompt-option-instance:h1"));
    sent(onAction, [{ pick: "instance", instanceId: "h1" }]);
    cleanup();
    renderMarket(marketView([LOT, LEAVE]));
    expect(screen.queryByRole("region", { name: "Barter from your hand" })).toBeNull();
  });

  it("R1000 with no lot it can buy the stall says so, and Leave stays", () => {
    renderMarket(marketView([BARTER, LEAVE]));
    expect(screen.getByTestId("market-empty").textContent).toBe("Night market empty");
    expect(screen.getByTestId("prompt-option-none")).toBeInTheDocument();
  });

  it("R1000 the first deal has the focus as it opens, and the arrows walk the deals", () => {
    renderMarket(marketView([LOT, AI_LOT, LEAVE]));
    const first = screen.getByTestId("prompt-option-mode:core-080");
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first, { key: "ArrowRight" });
    expect(document.activeElement).toBe(screen.getByTestId("prompt-option-mode:classicplus-t-ai-01"));
    fireEvent.keyDown(document.activeElement ?? first, { key: "ArrowLeft" });
    expect(document.activeElement).toBe(first);
  });

  it("R97 a waiting seat sees no stall", () => {
    renderMarket(baseView({ pending: waitingPending }));
    expect(document.querySelector('[data-prompt-kind="market"]')).toBeNull();
  });
});

// #552 (MN09, mobile): a lot is read before it is bought, as a Discover's card is (Prompt.tsx): a
// long-press opens its card's sheet and buys nothing, and a plain tap still buys it.
describe("#552 a lot shows its card on a touch hold, and only a tap buys it", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("#552 R2617000 a touch held on a lot shows the lot's card in its preview while the finger is down, and sends no deal", () => {
    vi.useFakeTimers();
    const onAction = renderMarket(marketView([LOT, LEAVE]));
    const lot = screen.getByTestId("prompt-option-mode:core-080");
    fireEvent.pointerDown(lot, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toHaveTextContent(CATALOG["core-080"]?.name ?? "core-080");
    // R693: a match hides the lines of code and, with them, the level (R5558000).
    expect(screen.queryByTestId(INSPECT_COMPLEXITY)).toBeNull();
    fireEvent.pointerUp(lot, { pointerType: "touch", pointerId: 1 });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    fireEvent.click(lot);
    expect(onAction).not.toHaveBeenCalled();
  });

  it("#552 a tap on a lot still buys it", () => {
    const onAction = renderMarket(marketView([LOT, LEAVE]));
    fireEvent.click(screen.getByTestId("prompt-option-mode:core-080"));
    sent(onAction, [{ pick: "mode", option: "core-080" }]);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });
});

// R7769010 (VG #101 VG Item Shop): the same stall in gold, when the engine's prompt names its money.
describe("R7769010 the item shop's stall is in gold", () => {
  function shopView(options: PendingOption[]): PlayerView {
    return baseView({ pending: pendingFor("market", options, { budget: 50, money: "gold" }) });
  }

  it("R7769010 titles the item shop and prices the purse, lots and barters in gold", () => {
    renderMarket(shopView([LOT, BARTER, LEAVE]));
    const modal = screen.getByTestId("prompt-modal");
    expect(modal.getAttribute("aria-label")).toBe("Item shop");
    expect(screen.getByTestId("market-purse")).toHaveTextContent("50 gold");
    expect(screen.getByTestId("market-purse").getAttribute("data-money")).toBe("gold");
    expect(screen.getByRole("button", { name: "Lot, 30 gold" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Barter Traded for 30 gold" })).toBeInTheDocument();
    expect(modal.textContent ?? "").not.toContain("¥");
  });

  it("R7769010 an item shop with no lot it can buy says so by its own name", () => {
    renderMarket(shopView([LEAVE]));
    expect(screen.getByTestId("market-empty").textContent).toBe("Item shop empty");
  });

  it("R7769010 a deal at the item shop sends the same answer as the night market's", () => {
    const onAction = renderMarket(shopView([LOT, LEAVE]));
    fireEvent.click(screen.getByTestId("prompt-option-mode:core-080"));
    sent(onAction, [{ pick: "mode", option: "core-080" }]);
  });
});

describe("#10135 an empty stall in the reader's language", () => {
  afterEach(() => {
    // Unmounts first: the reset drops the stall's subscriber.
    cleanup();
    resetLocaleForTests();
  });

  it.each([
    ["es", es, "yuan", "Mercado nocturno vacío"],
    ["es", es, "gold", "Tienda de objetos vacía"],
    ["zh-CN", zhCN, "yuan", "夜市为空"],
    ["zh-CN", zhCN, "gold", "道具商店为空"],
  ] as const)("#10135 an empty stall reads in %s (case %#)", (locale, dictionary, money, line) => {
    setLocaleForTests(locale, dictionary);
    renderMarket(baseView({ pending: pendingFor("market", [LEAVE], { budget: 50, money }) }));
    expect(screen.getByTestId("market-empty").textContent).toBe(line);
  });
});
