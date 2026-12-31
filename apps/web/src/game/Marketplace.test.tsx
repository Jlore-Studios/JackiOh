// R1853003, R2250002: the Marketplace's shop (Marketplace.tsx), mounted by Game and read off the view and
// `legal` alone. The view is a fixture shaped as the engine's `marketplace_view` builds it; the shop must
// send exactly the `marketBuy` `legal` lists, and nothing for an offer it does not (CLAUDE.md rule 7).
// R4410000: nothing sells, so the shop has no Sell section. R3047002, R7580003: a Buffed offer is drawn as the
// card its buy adds, a line a Buff under its price, and no offer is Nerfed (R7580001). R2127000: Back closes
// the open shop, as Escape does.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, MarketplaceView, PlayerView } from "@jackioh/shared";

import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";
import { guardLeaving, paths, usePathname } from "../net/navigate.ts";
import { pressBack } from "../test/history.ts";
import { baseView, card, emptySide, pendingFor } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { at } from "../test/stubServer.ts";

afterEach(cleanup);

const lookup = lookupFromDefs(CATALOG);

const BUY_0: ActionBody = { type: "marketBuy", offer: 0 };
const END_TURN: ActionBody = { type: "endTurn" };
const REASON = "Zao Gao costs 60 Credits and you have 45";

/** Mr. Vanilla at 40 Credits and a Radiant Zao Gao at 60 the engine refuses. */
const MARKET: MarketplaceView = {
  offers: [
    { offer: 0, defId: "core-008", price: 40, left: 2 },
    { offer: 1, defId: "core-080", radiant: true, price: 60, left: 1, reason: REASON },
  ],
  sales: [],
};

/** p1's main phase with 45 Credits and a Resource in hand, at `market` (absent: still closed). */
function marketView(market?: MarketplaceView): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "r9", defId: "fx-res-rare" })], marketCredits: 45 }),
    ...(market === undefined ? {} : { marketplace: market }),
  });
}

function renderGame(view: PlayerView, legal: readonly ActionBody[]) {
  const onAction = vi.fn<(body: ActionBody) => void>();
  render(
    <CatalogContext.Provider value={lookup}>
      <Game view={view} legal={legal} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return onAction;
}

/** The Marketplace's actions sent, in order (Game sends R345's preference on its own). */
function marketSent(onAction: ReturnType<typeof renderGame>): ActionBody[] {
  return onAction.mock.calls.map(([body]) => body).filter((body) => body.type === "marketBuy" || body.type === "marketSell");
}

function openShop(): HTMLElement {
  fireEvent.click(screen.getByTestId(testid.marketplace));
  return screen.getByTestId(testid.marketplacePanel);
}

function button(testId: string): HTMLButtonElement {
  return screen.getByTestId(testId) as HTMLButtonElement;
}

function gameTree(view: PlayerView, legal: readonly ActionBody[], onAction: (body: ActionBody) => void): ReactElement {
  return (
    <CatalogContext.Provider value={lookup}>
      <Game view={view} legal={legal} onAction={onAction} />
    </CatalogContext.Provider>
  );
}

describe("R1853003 the Marketplace's shop", () => {
  it("R1853003 renders nothing while the view carries no marketplace", () => {
    renderGame(marketView(), [END_TURN]);
    expect(screen.queryByTestId(testid.marketplace)).toBeNull();
    expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
  });

  it("#10064 a Marketplace with no offers says so as an empty hand does", () => {
    renderGame(marketView({ offers: [], sales: [] }), [END_TURN]);
    const panel = openShop();
    expect(panel.querySelector(".market-empty")?.textContent).toBe("Marketplace empty");
  });

  it("R1853003 a listed offer's Buy sends exactly its marketBuy", () => {
    const onAction = renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
    const panel = openShop();
    expect(panel).toHaveTextContent("45 Credits");
    expect(panel).toHaveTextContent("Restocks at the start of each of your turns");
    const buy = button(testid.marketBuy(0));
    expect(buy.disabled).toBe(false);
    expect(buy.getAttribute("aria-disabled")).toBeNull();
    expect(buy.getAttribute("data-legal")).toBe("true");
    expect(buy.title).toBe("");
    const lot = buy.closest("li");
    expect(lot).toHaveTextContent("Mr. Vanilla");
    expect(lot).toHaveTextContent("40 Credits");
    expect(lot).toHaveTextContent("2 left");
    fireEvent.click(buy);
    const sent = marketSent(onAction);
    expect(sent).toEqual([BUY_0]);
    expect(sent[0]).toBe(BUY_0);
    expect(screen.queryByTestId(testid.marketReason(0))).toBeNull();
    fireEvent.click(screen.getByTestId(testid.marketplace));
    expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
  });

  it("R1853003 an offer the engine refuses is greyed with its reason and sends nothing", () => {
    const onAction = renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    openShop();
    const refused = button(testid.marketBuy(1));
    // R3768000: greyed with `aria-disabled`, not natively disabled, so a touch press reaches it.
    expect(refused.getAttribute("aria-disabled")).toBe("true");
    expect(refused.disabled).toBe(false);
    expect(refused.getAttribute("data-legal")).toBe("false");
    expect(refused.title).toBe(REASON);
    const lot = refused.closest("li");
    expect(lot).toHaveTextContent("60 Credits");
    expect(lot).toHaveTextContent("1 left");
    expect(lot?.querySelector('[data-radiant-face="true"]')).not.toBeNull();
    fireEvent.click(refused);
    expect(marketSent(onAction)).toEqual([]);
    cleanup();
    // A lot `legal` does not list and the view gives no reason for (the viewer may not act) is greyed
    // with no tooltip.
    const waiting = renderGame(marketView(MARKET), []);
    openShop();
    const idle = button(testid.marketBuy(0));
    expect(idle.getAttribute("aria-disabled")).toBe("true");
    expect(idle.title).toBe("");
    fireEvent.click(idle);
    expect(screen.queryByTestId(testid.marketReason(0))).toBeNull();
    expect(marketSent(waiting)).toEqual([]);
  });

  it("R1853003 a press on a greyed Buy shows its offer's reason under it and sends nothing", () => {
    const onAction = renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    openShop();
    expect(screen.queryByTestId(testid.marketReason(1))).toBeNull();
    fireEvent.click(button(testid.marketBuy(1)));
    const line = screen.getByTestId(testid.marketReason(1));
    expect(line.textContent).toBe(REASON);
    expect(line.getAttribute("role")).toBe("status");
    expect(line.closest("li")).toBe(button(testid.marketBuy(1)).closest("li"));
    expect(screen.queryByTestId(testid.marketReason(0))).toBeNull();
    expect(marketSent(onAction)).toEqual([]);
    expect(screen.getByTestId(testid.marketplacePanel)).toBeInTheDocument();
  });

  it("R1853003 a greyed Buy stays focusable", () => {
    renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    openShop();
    const refused = button(testid.marketBuy(1));
    refused.focus();
    expect(refused).toHaveFocus();
    fireEvent.click(refused);
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
  });

  it("R3768000 showing and clearing the reason moves no focus", () => {
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(gameTree(marketView(MARKET), [BUY_0, END_TURN], onAction));
    openShop();
    const refused = button(testid.marketBuy(1));
    refused.focus();
    fireEvent.click(refused);
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
    expect(document.activeElement).toBe(refused);
    rerender(gameTree(marketView(MARKET), [BUY_0, END_TURN], onAction));
    expect(screen.queryByTestId(testid.marketReason(1))).toBeNull();
    expect(document.activeElement).toBe(refused);
  });

  it("R1853003 a greyed Buy the view gives no reason for says nothing when pressed", () => {
    // The words are the view's, never `legal`'s: with nothing listed, Buy 1 still reads its own reason.
    const onAction = renderGame(marketView(MARKET), []);
    openShop();
    fireEvent.click(button(testid.marketBuy(0)));
    expect(screen.queryByTestId(testid.marketReason(0))).toBeNull();
    expect(marketSent(onAction)).toEqual([]);
    fireEvent.click(button(testid.marketBuy(1)));
    expect(screen.getByTestId(testid.marketReason(1)).textContent).toBe(REASON);
    expect(marketSent(onAction)).toEqual([]);
  });

  it("R1853003 the line goes with the next view, and a press shows it again", () => {
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(gameTree(marketView(MARKET), [BUY_0, END_TURN], onAction));
    openShop();
    fireEvent.click(button(testid.marketBuy(1)));
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
    rerender(gameTree(marketView(MARKET), [BUY_0, END_TURN], onAction));
    expect(screen.queryByTestId(testid.marketReason(1))).toBeNull();
    expect(screen.getByTestId(testid.marketplacePanel)).toBeInTheDocument();
    fireEvent.click(button(testid.marketBuy(1)));
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
    expect(marketSent(onAction)).toEqual([]);
  });

  it("R1853003 a Buy that goes live after a press drops its line and sends its listed marketBuy", () => {
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(gameTree(marketView(MARKET), [BUY_0, END_TURN], onAction));
    openShop();
    fireEvent.click(button(testid.marketBuy(1)));
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
    const first = { offer: 0, defId: "core-008", price: 40, left: 2 };
    const second = { offer: 1, defId: "core-080", radiant: true, price: 60, left: 1 };
    const buy1: ActionBody = { type: "marketBuy", offer: 1 };
    rerender(gameTree(marketView({ offers: [first, second], sales: [] }), [BUY_0, buy1, END_TURN], onAction));
    expect(screen.queryByTestId(testid.marketReason(1))).toBeNull();
    expect(button(testid.marketBuy(1)).getAttribute("aria-disabled")).toBeNull();
    fireEvent.click(button(testid.marketBuy(1)));
    expect(marketSent(onAction)).toEqual([buy1]);
  });

  it("R1853003 closing and reopening the shop drops the line", () => {
    renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    openShop();
    fireEvent.click(button(testid.marketBuy(1)));
    expect(screen.getByTestId(testid.marketReason(1))).toHaveTextContent(REASON);
    fireEvent.click(screen.getByTestId(testid.marketplace));
    expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
    openShop();
    expect(screen.queryByTestId(testid.marketReason(1))).toBeNull();
  });

  it("R4410000 the shop has no Sell section, even with a sale in the view and a marketSell in legal", () => {
    // An older engine's view and listing (the engine's `sales` is always empty now): the shop draws
    // none of it and sends nothing but the listed buy.
    const sell: ActionBody = { type: "marketSell", instanceId: "r9" };
    const older: MarketplaceView = { ...MARKET, sales: [{ instanceId: "r9", defId: "fx-res-rare", credits: 2 }] };
    const onAction = renderGame(marketView(older), [BUY_0, sell, END_TURN]);
    const panel = openShop();
    expect(panel.querySelector(".marketplace-sales")).toBeNull();
    expect(within(panel).queryByText("Sell")).toBeNull();
    expect(within(panel).queryByText(/^Sell /)).toBeNull();
    const buttons = within(panel).getAllByRole("button");
    expect(buttons.map((each) => each.getAttribute("data-testid"))).toEqual([testid.marketBuy(0), testid.marketBuy(1)]);
    for (const each of buttons) fireEvent.click(each);
    expect(marketSent(onAction)).toEqual([BUY_0]);
  });
});

describe("R3047002 R7580003 a Buffed offer is drawn with its Buffs on it and a line for each", () => {
  /**
   * Mr. Vanilla, a (1) 4/4, Buffed +1 Attack then Taunt; Stockpile Buffed to Draw 3; a plain Zao Gao: as the
   * engine's `marketplace_view` builds them, each Buffed one's `card` the card its buy adds at its printed cost.
   */
  const TUNED: MarketplaceView = {
    offers: [
      {
        offer: 0,
        defId: "core-008",
        price: 64,
        left: 1,
        upgrades: [{ change: { kind: "stats", attack: 1, health: 0 } }, { change: { kind: "keyword", keyword: { kind: "Taunt" }, added: true } }],
        card: card({
          instanceId: "marketOffer0",
          defId: "core-008",
          cost: 1,
          attack: 5,
          health: 4,
          keywords: [{ kind: "Taunt" }],
          tuning: { attack: 1, addKeywords: [{ kind: "Taunt" }] },
        }),
      },
      {
        offer: 1,
        defId: "core-005",
        price: 38,
        left: 1,
        upgrades: [{ change: { kind: "number", key: "draw", delta: 1 }, from: 2, to: 3 }],
        card: card({ instanceId: "marketOffer1", defId: "core-005", cost: 1, params: { draw: 3, heal: 2 }, tuning: { numbers: { draw: 1 } } }),
      },
      { offer: 2, defId: "core-080", price: 45, left: 1 },
    ],
    sales: [],
  };

  const lot = (offer: number): HTMLElement => {
    const found = button(testid.marketBuy(offer)).closest("li");
    if (found === null) throw new Error(`no lot ${String(offer)}`);
    return found;
  };

  it("R7580003 a Buffed offer's face is its card with the changed values marked, and a line a Buff, no count", () => {
    renderGame(marketView(TUNED), [END_TURN]);
    openShop();
    const vanilla = lot(0);
    const face = vanilla.querySelector(".marketplace-face [data-tuned]");
    expect(face?.getAttribute("data-tuned")).toBe("upgraded");
    const attack = vanilla.querySelector(".cf-atk");
    expect(attack?.getAttribute("data-face-attack")).toBe("5");
    expect(attack?.getAttribute("data-tuned")).toBe("better");
    expect(vanilla.querySelector(".cf-hp")?.getAttribute("data-face-health")).toBe("4");
    expect(within(screen.getByTestId(testid.marketBuffs(0))).getAllByRole("listitem").map((line) => line.textContent)).toEqual([
      "+1 Attack",
      "Gained Taunt",
    ]);
    const stockpile = lot(1);
    const number = stockpile.querySelector(".cf-tuned");
    expect(number?.textContent).toBe("3");
    expect(number?.getAttribute("data-printed")).toBe("2");
    expect(within(screen.getByTestId(testid.marketBuffs(1))).getAllByRole("listitem").map((line) => line.textContent)).toEqual([
      "Draw 2 → 3",
    ]);
    expect(stockpile.querySelector(".market-price")).toHaveTextContent("38 Credits");
    const plain = lot(2);
    expect(screen.queryByTestId(testid.marketBuffs(2))).toBeNull();
    expect(plain.querySelector(".marketplace-face [data-tuned]")).toBeNull();
  });

  it("R7580001 no offer is marked Nerfed, nor Buffed by a count", () => {
    renderGame(marketView(TUNED), [END_TURN]);
    const panel = openShop();
    expect(panel).not.toHaveTextContent("Nerfed");
    expect(panel).not.toHaveTextContent(/Buffed ×/u);
    expect(panel.querySelector(".market-tuned")).toBeNull();
  });

  it("#6894 prices, the left counts and the purse read in the reader's digits beside the Buff lines", () => {
    const restore = writeArabicDigits();
    try {
      renderGame(marketView(TUNED), [END_TURN]);
      const panel = openShop();
      expect(panel).toHaveTextContent(`${arabicDigits(45)} Credits`);
      expect(lot(0).querySelector(".market-price")).toHaveTextContent(`${arabicDigits(64)} Credits`);
      expect(button(testid.marketBuy(0)).getAttribute("aria-label")).toContain(`${arabicDigits(64)} Credits`);
      expect(lot(1).querySelector(".market-price")).toHaveTextContent(`${arabicDigits(38)} Credits`);
      expect(lot(1)).toHaveTextContent(`${arabicDigits(1)} left`);
      expect(screen.getByTestId(testid.marketBuffs(0))).toHaveTextContent("+1 Attack");
    } finally {
      restore();
    }
  });

  it("R3047002 the Buffs change nothing the shop sends: Buy sends the listed marketBuy as before", () => {
    const buy: ActionBody = { type: "marketBuy", offer: 0 };
    const onAction = renderGame(marketView(TUNED), [buy, END_TURN]);
    openShop();
    fireEvent.click(button(testid.marketBuy(0)));
    expect(marketSent(onAction)).toEqual([buy]);
  });
});

describe("R2127000 Back closes the Marketplace", () => {
  /** Reads the path: its `usePathname` installs `navigate.ts`'s `popstate` listener, where the leave guard is read. */
  function Path(): ReactElement {
    return <p data-testid="path">{usePathname()}</p>;
  }

  function tree(view: PlayerView, legal: readonly ActionBody[], onAction: (body: ActionBody) => void): ReactElement {
    return (
      <CatalogContext.Provider value={lookup}>
        <Game view={view} legal={legal} onAction={onAction} />
        <Path />
      </CatalogContext.Provider>
    );
  }

  /** The match's address with the deck builder's under it, as a player arrives in a game. */
  function arrive(): void {
    at("/decks");
    window.history.pushState(null, "", paths.match("m1"));
  }

  it("R2127000 one Back closes the open Marketplace and keeps the match's address without asking the leave guard; the next Back meets it", async () => {
    arrive();
    const held: (() => void)[] = [];
    const release = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      render(tree(marketView(MARKET), [BUY_0, END_TURN], vi.fn()));
      openShop();
      button(testid.marketBuy(0)).focus();
      await pressBack();
      expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
      expect(screen.getByTestId(testid.marketplace)).toHaveFocus();
      expect(window.location.pathname).toBe(paths.match("m1"));
      expect(held).toHaveLength(0);
      // The layer is spent: the next Back is the page's, and the guard holds it.
      await pressBack();
      expect(held).toHaveLength(1);
      expect(window.location.pathname).toBe(paths.match("m1"));
    } finally {
      release();
    }
  });

  it("R2127000 Escape closes the Marketplace once and leaves no layer: the next Back meets the leave guard", async () => {
    arrive();
    const held: (() => void)[] = [];
    const release = guardLeaving((leave) => {
      held.push(leave);
    });
    try {
      render(tree(marketView(MARKET), [BUY_0, END_TURN], vi.fn()));
      openShop();
      const buy = button(testid.marketBuy(0));
      buy.focus();
      fireEvent.keyDown(buy, { key: "Escape" });
      expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
      expect(screen.getByTestId(testid.marketplace)).toHaveFocus();
      await pressBack();
      expect(held).toHaveLength(1);
      expect(window.location.pathname).toBe(paths.match("m1"));
    } finally {
      release();
    }
  });

  it("R2127000 with a prompt drawn over the open Marketplace, Back closes the Marketplace and the prompt stays unanswered", async () => {
    arrive();
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(tree(marketView(MARKET), [END_TURN], onAction));
    openShop();
    rerender(
      tree(
        {
          ...marketView(MARKET),
          pending: pendingFor("discover", [
            { key: "mode:core-043", label: "Flood", defId: "core-043" },
            { key: "mode:core-055", label: "Archivist", defId: "core-055" },
          ]),
        },
        [END_TURN],
        onAction,
      ),
    );
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    await pressBack();
    expect(screen.queryByTestId(testid.marketplacePanel)).toBeNull();
    expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
    expect(onAction.mock.calls.filter(([body]) => body.type === "answer")).toEqual([]);
    expect(marketSent(onAction)).toEqual([]);
    expect(window.location.pathname).toBe(paths.match("m1"));
    // A prompt is never a layer: the next Back leaves the match's page.
    await pressBack();
    expect(window.location.pathname).toBe("/decks");
  });
});

describe("R8190004 a Glitch hovering over a lot", () => {
  const GLITCHED: MarketplaceView = {
    offers: [
      { offer: 0, defId: "core-008", price: 0, left: 2, glitch: true },
      { offer: 1, defId: "core-080", price: 0, left: 1, glitch: true },
    ],
    sales: [],
  };

  it("R8190004 draws a Glitch over each glitched lot, priced at the view's 0, and its Buy sends the lot's marketBuy", () => {
    const onAction = renderGame(marketView(GLITCHED), [BUY_0, END_TURN]);
    openShop();
    expect(screen.getByTestId(testid.marketGlitch(0))).toBeTruthy();
    expect(screen.getByTestId(testid.marketGlitch(1))).toBeTruthy();
    const lot = button(testid.marketBuy(0)).closest("li");
    expect(lot?.getAttribute("data-glitch")).toBe("true");
    expect(lot).toHaveTextContent("0 Credits");
    // The Glitch hovers over the lot's own card, which stays beneath it.
    expect(lot?.contains(screen.getByTestId(testid.marketGlitch(0)))).toBe(true);
    fireEvent.click(button(testid.marketBuy(0)));
    expect(marketSent(onAction)).toEqual([BUY_0]);
  });

  it("R8190004 a lot the view no longer marks is drawn plain", () => {
    renderGame(marketView(MARKET), [BUY_0, END_TURN]);
    openShop();
    expect(screen.queryByTestId(testid.marketGlitch(0))).toBeNull();
    expect(button(testid.marketBuy(0)).closest("li")?.getAttribute("data-glitch")).toBeNull();
  });
});

describe("R10343017 R10343019 the shops' contracts, their pages and Radiant mode", () => {
  const RADIANT_REASON = "Cheap Contract costs 36 Credits and you have 20";
  const contract = (offer: number, shop: "stinkyscape" | "vainglorious", kind: string): MarketplaceView["offers"][number] => ({
    offer,
    defId: `${shop}-t-${kind}`,
    price: 18,
    left: 1,
    shop,
    radiantPrice: 36,
    radiantReason: RADIANT_REASON,
  });
  /** Two pages of contracts and a lot of its own between them. */
  const SHOPS: MarketplaceView = {
    offers: [
      contract(0, "stinkyscape", "cheap-contract"),
      { offer: 1, defId: "core-008", price: 20, left: 1, fixed: true },
      contract(2, "vainglorious", "cheap-covenant"),
    ],
    sales: [],
  };
  const PLAIN: ActionBody = { type: "marketBuy", offer: 0 };
  const RADIANT: ActionBody = { type: "marketBuy", offer: 0, radiant: true };

  const shownLots = (panel: HTMLElement): (string | null)[] =>
    [...panel.querySelectorAll(".marketplace-offer")].map((lot) => lot.getAttribute("data-offer"));
  const press = (id: string): void => {
    fireEvent.click(screen.getByTestId(id));
  };

  it("R10343017 Cycle shops turns through each shop's contracts, then the other lots, and round again", () => {
    renderGame(marketView(SHOPS), [END_TURN]);
    const panel = openShop();
    const pages: [string, string[]][] = [
      ["Stinkyscape shop", ["0"]],
      ["Vainglorious shop", ["2"]],
      ["Other offers", ["1"]],
      ["Stinkyscape shop", ["0"]],
    ];
    for (const [name, lots] of pages) {
      expect(screen.getByTestId(testid.marketShop)).toHaveTextContent(name);
      expect(shownLots(panel)).toEqual(lots);
      press(testid.marketCycle);
    }
  });

  it("R10343017 one page has nothing to turn, and a page gone shows the first", () => {
    const only: MarketplaceView = { offers: SHOPS.offers.slice(0, 1), sales: [] };
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(gameTree(marketView(SHOPS), [END_TURN], onAction));
    const panel = openShop();
    press(testid.marketCycle);
    expect(shownLots(panel)).toEqual(["2"]);
    rerender(gameTree(marketView(only), [END_TURN], onAction));
    expect(shownLots(panel)).toEqual(["0"]);
    expect(screen.queryByTestId(testid.marketCycle)).toBeNull();
    expect(screen.queryByTestId(testid.marketShop)).toBeNull();
  });

  it("R10343019 Radiant mode shows the Radiant price and face, and Buy sends the listed Radiant buy", () => {
    const onAction = renderGame(marketView(SHOPS), [PLAIN, RADIANT, END_TURN]);
    const panel = openShop();
    const mode = button(testid.marketRadiant);
    expect(mode).toHaveAttribute("aria-pressed", "false");
    expect(panel).toHaveTextContent("18 Credits");
    fireEvent.click(button(testid.marketBuy(0)));
    fireEvent.click(mode);
    expect(mode).toHaveAttribute("aria-pressed", "true");
    expect(panel).toHaveTextContent("36 Credits");
    expect(panel.querySelector('[data-radiant-face="true"]')).not.toBeNull();
    fireEvent.click(button(testid.marketBuy(0)));
    expect(marketSent(onAction)).toEqual([PLAIN, RADIANT]);
    fireEvent.click(mode);
    expect(panel).toHaveTextContent("18 Credits");
  });

  it("R10343019 a Radiant buy the engine refuses is greyed with the Radiant reason, the plain one still live", () => {
    const onAction = renderGame(marketView(SHOPS), [PLAIN, END_TURN]);
    openShop();
    expect(button(testid.marketBuy(0))).toHaveAttribute("data-legal", "true");
    press(testid.marketRadiant);
    const buy = button(testid.marketBuy(0));
    expect(buy).toHaveAttribute("data-legal", "false");
    fireEvent.click(buy);
    expect(screen.getByTestId(testid.marketReason(0))).toHaveTextContent(RADIANT_REASON);
    expect(marketSent(onAction)).toEqual([]);
  });

  it("R10343019 a lot with no Radiant price keeps its own in Radiant mode, on a page without the button", () => {
    const lot: ActionBody = { type: "marketBuy", offer: 1 };
    const onAction = renderGame(marketView(SHOPS), [lot, END_TURN]);
    const panel = openShop();
    press(testid.marketRadiant);
    press(testid.marketCycle);
    press(testid.marketCycle);
    expect(screen.queryByTestId(testid.marketRadiant)).toBeNull();
    expect(panel).toHaveTextContent("20 Credits");
    fireEvent.click(button(testid.marketBuy(1)));
    expect(marketSent(onAction)).toEqual([lot]);
  });
});
