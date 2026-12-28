// The Trade control (R1838000, TradeControl.tsx): the Duos pass control's bar over a Tradable hand
// card, read off the view and `legal` alone; it sends the listed `trade` and nothing else (CLAUDE.md rule 7).

import { readFileSync } from "node:fs";
import { useState } from "react";
import { act, cleanup, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import { CardActions } from "../duos/CardActions.tsx";
import { duosTestid } from "../duos/testids.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";
import { handHintsTestid } from "./HandHints.tsx";
import { disenchantOfferFor, offersDisenchant, offersTrade, tradeOfferFor, useDisenchantControlOffer, useTradeControlOffer } from "./TradeControl.tsx";
import { __resetSettingsForTests, writeSettings } from "../settings/index.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

const TRADE_H1: ActionBody = { type: "trade", instanceId: "h1" };
const END_TURN: ActionBody = { type: "endTurn" };
const REASON = "you have made this turn's 1 Trade";

/** p1's main phase holding Prestige (`h1`) and a Stockpile (`h2`). */
function holding(over: { left?: number; reason?: string; trades?: boolean } = {}): PlayerView {
  const { left = 1, reason, trades = true } = over;
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "h1", defId: "meditative-053", cost: 1, tradable: true, ...(reason === undefined ? {} : { tradeReason: reason }) }),
        card({ instanceId: "h2", defId: "core-005", cost: 1 }),
      ],
    }),
    ...(trades ? { trades: { cost: 0, left } } : {}),
  });
}

function renderGame(view: PlayerView, legal: readonly ActionBody[]) {
  const onAction = vi.fn<(body: ActionBody) => void>();
  render(<Game view={view} legal={legal} onAction={onAction} />);
  return onAction;
}

/** Point at a hand card as a mouse does, the bar's own trigger (cardBar.ts). */
function pointAt(instanceId: string): void {
  fireEvent.pointerOver(screen.getByTestId(testid.handCard(instanceId)), { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(0);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  // R8377000: the Trade bar shows only with drag to play off; with it on, a Trade is a drag onto the Deck.
  writeSettings({ dragToPlay: false });
});

afterEach(() => {
  cleanup();
  localStorage.clear();
  __resetSettingsForTests();
  vi.restoreAllMocks();
  resetLocaleForTests();
  vi.useRealTimers();
});

describe("R1838000 the Trade offer is the view's and legal's", () => {
  it("R1838000 lists the hand cards legal lets trade, and the reasons the view gives the others", () => {
    const offer = tradeOfferFor(holding(), [TRADE_H1, END_TURN]);
    expect(offer).not.toBeNull();
    expect(offer?.left).toBe(1);
    expect(offer === null ? false : offersTrade(offer, "h1")).toBe(true);
    expect(offer === null ? true : offersTrade(offer, "h2")).toBe(false);
    const spent = tradeOfferFor(holding({ left: 0, reason: REASON }), [END_TURN]);
    expect(spent?.legal.size).toBe(0);
    expect(spent?.reasons.get("h1")).toBe(REASON);
    // No Tradable card in hand: the view carries no `trades`, and nothing is offered.
    expect(tradeOfferFor(holding({ trades: false }), [TRADE_H1])).toBeNull();
  });
});

/** The three Tradable cards `h1` (first), `h2` (middle) and `h3` (last) of a hand. */
function threeTradable(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: ["h1", "h2", "h3"].map((instanceId) => card({ instanceId, defId: "meditative-053", cost: 1, tradable: true })),
    }),
    trades: { cost: 0, left: 1 },
  });
}

/** The layout a 390-wide phone gives: a hand card per 100px (`CARD_LEFT`), the bar 160px wide. */
const PHONE_WIDTH = 390;
const BAR_WIDTH = 160;
const CARD_LEFT: Record<string, number> = { h1: 0, h2: 145, h3: 290 };

function stubPhoneLayout(): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const id = this.getAttribute("data-testid") ?? "";
    const owner = Object.keys(CARD_LEFT).find((key) => id === testid.handCard(key));
    const [left, width] = owner !== undefined ? [CARD_LEFT[owner] ?? 0, 100] : id === testid.tradeBar ? [0, BAR_WIDTH] : [0, 0];
    return { left, right: left + width, width, top: 300, bottom: 300, height: 0, x: left, y: 300, toJSON: () => ({}) } as DOMRect;
  });
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(PHONE_WIDTH);
}

describe("#7049 the Trade bar stays inside the screen at the row's ends", () => {
  const barSpan = (): [number, number] => {
    const [x] = screen.getByTestId(testid.tradeBar).style.translate.split(" ");
    const center = Number.parseFloat(x ?? "");
    return [center - BAR_WIDTH / 2, center + BAR_WIDTH / 2];
  };

  it("#7049 on the first and last hand cards of a 390-wide phone the bar lies inside the viewport", () => {
    stubPhoneLayout();
    renderGame(threeTradable(), [{ type: "trade", instanceId: "h1" }, { type: "trade", instanceId: "h3" }, END_TURN]);
    for (const [id, edge] of [["h1", 0], ["h3", PHONE_WIDTH]] as const) {
      pointAt(id);
      const [from, to] = barSpan();
      expect(from).toBeGreaterThanOrEqual(0);
      expect(to).toBeLessThanOrEqual(PHONE_WIDTH);
      // Pinned to the edge, not merely inside.
      expect(edge === 0 ? from : to).toBe(edge);
    }
  });

  it("#7049 on a middle card the bar is still centered on the card", () => {
    stubPhoneLayout();
    renderGame(threeTradable(), [{ type: "trade", instanceId: "h2" }, END_TURN]);
    pointAt("h2");
    expect(screen.getByTestId(testid.tradeBar).style.translate).toBe("195px 300px");
  });

  it("#7049 with nothing to measure (jsdom's zero rects) the bar stays centered on its card", () => {
    renderGame(threeTradable(), [{ type: "trade", instanceId: "h1" }, END_TURN]);
    pointAt("h1");
    expect(screen.getByTestId(testid.tradeBar).style.translate).toBe("0px");
  });

  it("#7659 the Trade bar sits at the origin and rides translate, never left/top", () => {
    stubPhoneLayout();
    renderGame(threeTradable(), [{ type: "trade", instanceId: "h2" }, END_TURN]);
    pointAt("h2");
    const bar = screen.getByTestId(testid.tradeBar);
    expect(bar.style.left).toBe("0px");
    expect(bar.style.top).toBe("0px");
    expect(bar.style.translate).toBe("195px 300px");
  });
});

describe("R1838000 the Trade bar on a 1v1 board", () => {
  it("R1838000 on a hand card legal lets trade, the control sends the listed trade", () => {
    const onAction = renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h1");
    expect(screen.getByTestId(testid.tradeBar)).toBeTruthy();
    const control = screen.getByTestId(testid.trade("h1")) as HTMLButtonElement;
    expect(control.disabled).toBe(false);
    expect(control).not.toHaveAttribute("aria-disabled");
    expect(control).not.toHaveAttribute("aria-describedby");
    expect(control.textContent).toContain("Trade");
    expect(control.textContent).toContain("1 Trade left");
    expect(control.textContent).not.toContain("1 Trades");
    expect(control.textContent).not.toContain("mana");
    fireEvent.click(control);
    expect(onAction).toHaveBeenCalledWith(TRADE_H1);
  });

  it("shows N Trades left with two or more Trades left", () => {
    renderGame(holding({ left: 2 }), [TRADE_H1, END_TURN]);
    pointAt("h1");
    const control = screen.getByTestId(testid.trade("h1")) as HTMLButtonElement;
    expect(control.textContent).toContain("2 Trades left");
  });

  it("#7002 writes the Trades left in the reader's digits, one and many", () => {
    const restore = writeArabicDigits();
    try {
      renderGame(holding(), [TRADE_H1, END_TURN]);
      pointAt("h1");
      expect(screen.getByTestId(testid.trade("h1")).textContent).toContain(`${arabicDigits(1)} Trade left`);
      cleanup();
      renderGame(holding({ left: 2 }), [TRADE_H1, END_TURN]);
      pointAt("h1");
      expect(screen.getByTestId(testid.trade("h1")).textContent).toContain(`${arabicDigits(2)} Trades left`);
    } finally {
      restore();
    }
  });

  it("shows Trades left in zh-CN and neither mana nor 法力", async () => {
    await setLocale("zh-CN");
    renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h1");
    const control = screen.getByTestId(testid.trade("h1")) as HTMLButtonElement;
    expect(control.textContent).toContain("交易");
    expect(control.textContent).toContain("剩余 1 次");
    expect(control.textContent).not.toContain("mana");
    expect(control.textContent).not.toContain("法力");
  });

  it("the Duos pass control still shows its mana cost", () => {
    function DuosHost() {
      const [container, setContainer] = useState<HTMLDivElement | null>(null);
      return (
        <div ref={setContainer}>
          <div data-testid={testid.handCard("h1")} />
          <CardActions
            container={container}
            view={holding()}
            duel={0}
            enabled={true}
            pass={{ legal: new Set(["h1"]), cost: 1, left: 1 }}
            onPass={vi.fn()}
            onPing={vi.fn()}
            markers={[]}
          />
        </div>
      );
    }
    render(<DuosHost />);
    pointAt("h1");
    const passButton = screen.getByTestId(duosTestid.pass);
    expect(passButton.textContent).toContain("1 mana · 1 left");
  });

  function DuosPassHost({ cost, left }: { cost: number; left: number }) {
    const [container, setContainer] = useState<HTMLDivElement | null>(null);
    return (
      <div ref={setContainer}>
        <div data-testid={testid.handCard("h1")} />
        <CardActions
          container={container}
          view={holding()}
          duel={0}
          enabled={true}
          pass={{ legal: new Set(["h1"]), cost, left }}
          onPass={vi.fn()}
          onPing={vi.fn()}
          markers={[]}
        />
      </div>
    );
  }

  it("#7050 the Duos pass line writes cost and passes left in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(<DuosPassHost cost={2} left={1} />);
      pointAt("h1");
      expect(screen.getByTestId(duosTestid.pass).textContent).toContain(
        `${arabicDigits(2)} mana · ${arabicDigits(1)} left`,
      );
    } finally {
      restore();
    }
  });

  it("#7050 the Duos pass line keeps its English wording at 1 and N left", () => {
    render(<DuosPassHost cost={1} left={1} />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.pass).textContent).toContain("1 mana · 1 left");
    cleanup();
    render(<DuosPassHost cost={2} left={3} />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.pass).textContent).toContain("2 mana · 3 left");
  });

  it("R3768000 a card the engine refuses is greyed, focusable, described by its reason; a press shows the notice and sends no trade", () => {
    const onAction = renderGame(holding({ left: 0, reason: REASON }), [END_TURN]);
    pointAt("h1");
    const control = screen.getByTestId(testid.trade("h1")) as HTMLButtonElement;
    expect(control.disabled).toBe(false);
    expect(control.getAttribute("aria-disabled")).toBe("true");
    expect(control.getAttribute("data-legal")).toBe("false");
    expect(control.title).toBe(REASON);
    control.focus();
    expect(document.activeElement).toBe(control);
    expect(document.getElementById(control.getAttribute("aria-describedby") ?? "")?.textContent).toBe(REASON);
    expect(screen.queryByTestId("attack-reason")).toBeNull();
    fireEvent.click(control);
    expect(screen.getByTestId("attack-reason")).toHaveTextContent(REASON);
    expect(onAction).not.toHaveBeenCalledWith(expect.objectContaining({ type: "trade" }));
  });

  it("R1838000 a hand card with no Trade on offer gets no bar", () => {
    renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h2");
    expect(screen.queryByTestId(testid.tradeBar)).toBeNull();
    expect(screen.queryByTestId(testid.trade("h2"))).toBeNull();
  });

  it("R1838000 #2269 the Trade control still appears over a Tradable card wearing the hint pip", () => {
    const onAction = vi.fn<(body: ActionBody) => void>();
    render(withCatalog(<Game view={holding()} legal={[TRADE_H1, END_TURN]} onAction={onAction} />));
    pointAt("h1");
    const pip = within(screen.getByTestId(handHintsTestid("h1"))).getByRole("img", { name: "Tradable" });
    expect(pip).toHaveAttribute("data-hint", "tradable");
    expect(pip).not.toHaveAttribute("data-dimmed");
    expect(screen.getByTestId(testid.tradeBar)).toBeTruthy();
    const control = screen.getByTestId(testid.trade("h1")) as HTMLButtonElement;
    expect(control.disabled).toBe(false);
    fireEvent.click(control);
    expect(onAction).toHaveBeenCalledWith(TRADE_H1);
  });

  it("#8074 the Trade and Pass buttons draw their common styles from one sheet", () => {
    const read = (name: string): string => readFileSync(new URL(name, import.meta.url), "utf8");
    const shared = read("./cardBarButton.css");
    const coarseAt = shared.indexOf("@media (pointer: coarse)");
    expect(coarseAt).toBeGreaterThan(0);
    const base = shared.slice(0, coarseAt);
    const coarse = shared.slice(coarseAt);
    for (const line of [
      "display: flex;",
      "flex-direction: column;",
      "align-items: center;",
      "min-height: 0;",
      "padding: var(--space-1) var(--space-4);",
      "border-radius: var(--radius-sm);",
      "line-height: max(1.2, var(--line-floor, 0));",
      "white-space: nowrap;",
      "pointer-events: auto;",
      "font-weight: var(--weight-bold);",
      "color: var(--text-dim);",
    ]) {
      expect(base).toContain(line);
    }
    for (const line of ["min-height: 40px;", "padding: var(--space-2) var(--space-6);", "justify-content: center;"]) {
      expect(coarse).toContain(line);
    }
    // The font size differs per side, so the shared sheet sets none.
    expect(shared).not.toContain("font-size");
    // Neither side's sheet restates the shared declarations for these buttons.
    const trade = read("./trade.css").slice(read("./trade.css").indexOf(".trade-control {"));
    const duos = read("../duos/duos.css");
    const duosPass = duos.slice(duos.indexOf(".duos-pass {"), duos.indexOf(".duos-pass:disabled"));
    for (const own of [trade, duosPass]) {
      for (const property of ["flex-direction", "white-space", "padding", "font-weight", "min-height", "border-radius"]) {
        expect(own).not.toContain(property);
      }
    }
    expect(duos).not.toMatch(/\.duos-pass__(label|meta)/u);
    expect(trade).toContain("font-size: var(--type-xs-em);");
    expect(duosPass).toContain("font-size: var(--type-xs-em);");
    // Both buttons wear the shared class.
    renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h1");
    expect(screen.getByTestId(testid.trade("h1")).classList.contains("card-bar-button")).toBe(true);
    cleanup();
    render(<DuosPassHost cost={1} left={1} />);
    pointAt("h1");
    const pass = screen.getByTestId(duosTestid.pass);
    expect(pass.classList.contains("card-bar-button")).toBe(true);
    expect(pass.querySelector(".card-bar-button__label")).not.toBeNull();
    expect(pass.querySelector(".card-bar-button__meta")).not.toBeNull();
  });
});

describe("R8377000 with drag to play on, a Trade is a drag onto the Deck, as a Disenchant onto the graveyard", () => {
  it("R8377000 with drag to play on, pointing at a Tradable card shows no Trade bar", () => {
    writeSettings({ dragToPlay: true });
    renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h1");
    expect(screen.queryByTestId(testid.tradeBar)).toBeNull();
    expect(screen.queryByTestId(testid.trade("h1"))).toBeNull();
  });

  it("R8377000 with drag to play off, the Trade bar is the way to Trade and sends the listed trade", () => {
    const onAction = renderGame(holding(), [TRADE_H1, END_TURN]);
    pointAt("h1");
    fireEvent.click(screen.getByTestId(testid.trade("h1")));
    expect(onAction).toHaveBeenCalledWith(TRADE_H1);
  });

  it("R8377000 the Duos card bar's offer is null with drag to play on and the view's offer with it off", () => {
    const view = holding();
    const legal = [TRADE_H1, END_TURN];
    writeSettings({ dragToPlay: true });
    expect(renderHook(() => useTradeControlOffer(view, legal)).result.current).toBeNull();
    writeSettings({ dragToPlay: false });
    expect(renderHook(() => useTradeControlOffer(view, legal)).result.current).toEqual(tradeOfferFor(view, legal));
  });

  it("R8377000 with drag to play on, the Duos card bar shows Pass and no Trade", () => {
    writeSettings({ dragToPlay: true });
    function DuosTradeHost() {
      const [container, setContainer] = useState<HTMLDivElement | null>(null);
      const trade = useTradeControlOffer(holding(), [TRADE_H1]);
      return (
        <div ref={setContainer}>
          <div data-testid={testid.handCard("h1")} />
          <CardActions
            container={container}
            view={holding()}
            duel={0}
            enabled={true}
            pass={{ legal: new Set(["h1"]), cost: 1, left: 1 }}
            onPass={vi.fn()}
            trade={trade}
            onTrade={vi.fn()}
            onPing={vi.fn()}
            markers={[]}
          />
        </div>
      );
    }
    render(<DuosTradeHost />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.pass)).toBeTruthy();
    expect(screen.queryByTestId(testid.trade("h1"))).toBeNull();
  });
});

describe("R8538000 the Disenchant offer is the view's and legal's", () => {
  const DISENCHANT_H1: ActionBody = { type: "disenchant", instanceId: "h1" };
  const withHand = (reason?: string): PlayerView =>
    baseView({
      you: emptySide("p1", {
        hand: [
          card({ instanceId: "h1", defId: "core-005", cost: 1, disenchantable: true, ...(reason === undefined ? {} : { disenchantReason: reason }) }),
          card({ instanceId: "h2", defId: "core-005", cost: 1 }),
        ],
      }),
    });

  it("R8538000 lists the cards legal lets Disenchant and the reasons the view gives the others, with no trades in the view", () => {
    const listed = disenchantOfferFor(withHand(), [DISENCHANT_H1, END_TURN]);
    expect(listed).not.toBeNull();
    expect(listed && offersDisenchant(listed, "h1")).toBe(true);
    expect(listed && offersDisenchant(listed, "h2")).toBe(false);
    const refused = disenchantOfferFor(withHand(REASON), [END_TURN]);
    expect(refused?.legal.size).toBe(0);
    expect(refused?.reasons.get("h1")).toBe(REASON);
    expect(refused && offersDisenchant(refused, "h1")).toBe(true);
  });

  it("R8538000 no offer while the viewer has no listed disenchant and no reason", () => {
    expect(disenchantOfferFor(withHand(), [END_TURN])).toBeNull();
  });

  it("R8538000 the offer is null with drag to play on and the view's offer with it off", () => {
    const view = withHand();
    const legal = [DISENCHANT_H1, END_TURN];
    writeSettings({ dragToPlay: true });
    expect(renderHook(() => useDisenchantControlOffer(view, legal)).result.current).toBeNull();
    writeSettings({ dragToPlay: false });
    expect(renderHook(() => useDisenchantControlOffer(view, legal)).result.current).toEqual(disenchantOfferFor(view, legal));
  });
});
