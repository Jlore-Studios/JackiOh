// The Duos card bar's place on the board (#7049): centered on its card, kept inside the container.

import { useState } from "react";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { PING_KINDS } from "../net/duos.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { disenchantOfferFor, type DisenchantOffer, type TradeOffer } from "../game/TradeControl.tsx";
import { CardActions, type PingMarker } from "./CardActions.tsx";
import { PING_LABEL } from "./pings.ts";
import { duosTestid } from "./testids.ts";

const CONTAINER_LEFT = 50;
const CONTAINER_WIDTH = 390;
const BAR_WIDTH = 160;
/** Hand cards by their left edge inside the container, 100px wide. */
const CARD_LEFT: Record<string, number> = { h1: 0, h2: 145, h3: 290 };

const view = baseView({
  you: emptySide("p1", {
    hand: ["h1", "h2", "h3"].map((instanceId) => card({ instanceId, defId: "core-005", cost: 1 })),
  }),
});

function Host({ markers = [] }: { markers?: readonly PingMarker[] }) {
  const [container, setContainer] = useState<HTMLDivElement | null>(null);
  return (
    <div ref={setContainer} data-testid="duos-test-board">
      {Object.keys(CARD_LEFT).map((id) => (
        <div key={id} data-testid={testid.handCard(id)} />
      ))}
      <CardActions
        container={container}
        view={view}
        duel={0}
        enabled={true}
        pass={{ legal: new Set(["h1", "h2", "h3"]), cost: 1, left: 1 }}
        onPass={vi.fn()}
        onPing={vi.fn()}
        markers={markers}
      />
    </div>
  );
}

/** The layout: the container at CONTAINER_LEFT on the page, its cards inside it, the bar BAR_WIDTH wide. */
function stubLayout(): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const id = this.getAttribute("data-testid") ?? "";
    const owner = Object.keys(CARD_LEFT).find((key) => id === testid.handCard(key));
    const [left, width] =
      id === "duos-test-board" ? [CONTAINER_LEFT, CONTAINER_WIDTH]
        : owner !== undefined ? [CONTAINER_LEFT + (CARD_LEFT[owner] ?? 0), 100]
          : id === duosTestid.cardActions ? [0, BAR_WIDTH] : [0, 0];
    return { left, right: left + width, width, top: 0, bottom: 0, height: 0, x: left, y: 0, toJSON: () => ({}) } as DOMRect;
  });
}

function pointAt(instanceId: string): void {
  fireEvent.pointerOver(screen.getByTestId(testid.handCard(instanceId)), { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(0);
  });
}

function barTranslate(): { x: number; y: number } {
  const bar = screen.getByTestId(duosTestid.cardActions);
  expect(bar.style.left).toBe("0px");
  expect(bar.style.top).toBe("0px");
  const [x, y] = bar.style.translate.split(" ").map((part) => Number.parseFloat(part));
  return { x: x ?? Number.NaN, y: y ?? Number.NaN };
}

function barCenter(): number {
  return barTranslate().x;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("#7049 the Duos card bar stays inside its board container", () => {
  it("#7049 on an edge card the bar with pass and ping lies inside the container", () => {
    stubLayout();
    render(<Host />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.pass)).toBeTruthy();
    expect(barCenter() - BAR_WIDTH / 2).toBe(0);
    pointAt("h3");
    expect(barCenter() + BAR_WIDTH / 2).toBe(CONTAINER_WIDTH);
  });

  it("#7049 on a middle card the bar is still centered on the card", () => {
    stubLayout();
    render(<Host />);
    pointAt("h2");
    expect(barCenter()).toBe(195);
  });

  it("a ping marker rides translate at its card's box, anchored at the origin", () => {
    stubLayout();
    render(
      <Host
        markers={[{ key: "m1", spot: { at: "hand", instanceId: "h2" }, ping: "thumbsUp", from: "a2", mine: false }]}
      />,
    );
    const marker = screen.getByTestId(duosTestid.pingMarker);
    // h2's box is container-relative: its offset inside the container, 100px wide.
    expect(marker.style.left).toBe("0px");
    expect(marker.style.top).toBe("0px");
    expect(marker.style.translate).toBe("145px");
    expect(marker.style.width).toBe("100px");
  });
});

describe("R8538000 the Duos card bar offers Disenchant on the seat's own hand, with drag to play off", () => {
  const REASON = "Only in your main phase";
  const DISENCHANT_H1 = { type: "disenchant", instanceId: "h1" } as const;
  const disenchantView = baseView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "core-005", cost: 1, disenchantable: true, disenchantReason: REASON })],
    }),
  });

  function DisenchantHost({ offer, onDisenchant }: { offer: DisenchantOffer | null; onDisenchant: (instanceId: string) => void }) {
    const [container, setContainer] = useState<HTMLDivElement | null>(null);
    return (
      <div ref={setContainer}>
        <div data-testid={testid.handCard("h1")} />
        <CardActions
          container={container}
          view={disenchantView}
          duel={0}
          enabled={true}
          pass={null}
          onPass={vi.fn()}
          disenchant={offer}
          onDisenchant={onDisenchant}
          onPing={vi.fn()}
          markers={[]}
        />
      </div>
    );
  }

  it("R8538000 a listed disenchant shows the live button, which sends it once", () => {
    const onDisenchant = vi.fn();
    render(<DisenchantHost offer={disenchantOfferFor(disenchantView, [DISENCHANT_H1])} onDisenchant={onDisenchant} />);
    pointAt("h1");
    const button = screen.getByTestId(testid.disenchant("h1"));
    expect(button).toHaveAttribute("data-legal", "true");
    fireEvent.click(button);
    expect(onDisenchant.mock.calls).toEqual([["h1"]]);
  });

  it("R8538000 a disenchantReason alone shows the button greyed with the reason, and a press sends nothing", () => {
    const onDisenchant = vi.fn();
    render(<DisenchantHost offer={disenchantOfferFor(disenchantView, [])} onDisenchant={onDisenchant} />);
    pointAt("h1");
    const button = screen.getByTestId(testid.disenchant("h1"));
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button.title).toBe(REASON);
    fireEvent.click(button);
    expect(onDisenchant).not.toHaveBeenCalled();
  });

  it("R8538000 with no offer (drag to play on, or the teammate's board) the card bar shows no Disenchant", () => {
    render(<DisenchantHost offer={null} onDisenchant={vi.fn()} />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.cardActions)).toBeTruthy();
    expect(screen.queryByTestId(testid.disenchant("h1"))).toBeNull();
  });
});

describe("R8539000 a press on a greyed Trade on the Duos card bar says why, in a line in the bar", () => {
  const REASON = "Only in your main phase";
  const tradeView = (): ReturnType<typeof baseView> =>
    baseView({
      you: emptySide("p1", {
        hand: ["h1", "h2"].map((instanceId) => card({ instanceId, defId: "core-005", cost: 1, tradeReason: REASON })),
      }),
    });
  const greyed: TradeOffer = { legal: new Set(), reasons: new Map([["h1", REASON], ["h2", REASON]]), left: 0 };
  const live: TradeOffer = { legal: new Set(["h1"]), reasons: new Map(), left: 1 };

  function TradeHost({ offer, shown, onTrade }: { offer: TradeOffer | null; shown: ReturnType<typeof baseView>; onTrade: (instanceId: string) => void }) {
    const [container, setContainer] = useState<HTMLDivElement | null>(null);
    return (
      <div ref={setContainer}>
        <div data-testid={testid.handCard("h1")} />
        <div data-testid={testid.handCard("h2")} />
        <CardActions
          container={container}
          view={shown}
          duel={0}
          enabled={true}
          pass={null}
          onPass={vi.fn()}
          trade={offer}
          onTrade={onTrade}
          onPing={vi.fn()}
          markers={[]}
        />
      </div>
    );
  }

  it("R8539000 a press on a greyed Trade shows the engine's reason by the bar and sends nothing", () => {
    const onTrade = vi.fn();
    const shown = tradeView();
    render(<TradeHost offer={greyed} shown={shown} onTrade={onTrade} />);
    pointAt("h1");
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
    fireEvent.click(screen.getByTestId(testid.trade("h1")));
    expect(screen.getByTestId(duosTestid.tradeReason)).toHaveTextContent(REASON);
    expect(onTrade).not.toHaveBeenCalled();
    expect(screen.getByTestId(duosTestid.cardActions)).toBeTruthy();
  });

  it("R8539000 the reason line goes when the bar moves to another card or the view changes", () => {
    const shown = tradeView();
    const { rerender } = render(<TradeHost offer={greyed} shown={shown} onTrade={vi.fn()} />);
    pointAt("h1");
    fireEvent.click(screen.getByTestId(testid.trade("h1")));
    expect(screen.getByTestId(duosTestid.tradeReason)).toBeTruthy();
    pointAt("h2");
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
    pointAt("h1");
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
    fireEvent.click(screen.getByTestId(testid.trade("h1")));
    expect(screen.getByTestId(duosTestid.tradeReason)).toBeTruthy();
    rerender(<TradeHost offer={greyed} shown={tradeView()} onTrade={vi.fn()} />);
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
  });

  it("R8539000 a press on a live Trade sends it once and closes the bar, with no line", () => {
    const onTrade = vi.fn();
    render(<TradeHost offer={live} shown={tradeView()} onTrade={onTrade} />);
    pointAt("h1");
    fireEvent.click(screen.getByTestId(testid.trade("h1")));
    expect(onTrade.mock.calls).toEqual([["h1"]]);
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
    expect(screen.queryByTestId(duosTestid.cardActions)).toBeNull();
  });

  it("R8539000 with no offer (the teammate's board) the bar shows no Trade and no line", () => {
    render(<TradeHost offer={null} shown={tradeView()} onTrade={vi.fn()} />);
    pointAt("h1");
    expect(screen.getByTestId(duosTestid.cardActions)).toBeTruthy();
    expect(screen.queryByTestId(testid.trade("h1"))).toBeNull();
    expect(screen.queryByTestId(duosTestid.tradeReason)).toBeNull();
  });
});

describe("#8998 the pings are the game's own drawings", () => {
  const MARKERS: PingMarker[] = PING_KINDS.map((ping, i) => ({
    key: ping,
    spot: { at: "hand", instanceId: `h${(i % 3) + 1}` },
    ping,
    from: "a2",
    mine: false,
  }));

  function shown(): { wheel: HTMLElement[]; markers: HTMLElement[] } {
    stubLayout();
    render(<Host markers={MARKERS} />);
    pointAt("h1");
    return {
      wheel: PING_KINDS.map((kind) => screen.getByTestId(duosTestid.ping(kind))),
      markers: screen.getAllByTestId(duosTestid.pingMarker),
    };
  }

  it("#8998 each ping has its own drawing, the same on the wheel and on the marker", () => {
    const { wheel, markers } = shown();
    const drawn = PING_KINDS.map((kind, i) => {
      const onWheel = wheel[i]?.querySelector("svg");
      const marker = markers.find((element) => element.getAttribute("data-ping") === kind);
      expect(onWheel?.getAttribute("aria-hidden"), kind).toBe("true");
      expect(marker?.querySelector("svg")?.outerHTML, kind).toBe(onWheel?.outerHTML);
      expect(marker?.textContent, kind).toBe("");
      // The wheel's one text is the label a touch screen prints under the drawing (#7433).
      expect(wheel[i]?.textContent, kind).toBe(PING_LABEL[kind]);
      return onWheel?.innerHTML;
    });
    expect(new Set(drawn).size).toBe(PING_KINDS.length);
  });

  it("#8998 a ping keeps its label", () => {
    const { wheel, markers } = shown();
    PING_KINDS.forEach((kind, i) => {
      expect(wheel[i]).toHaveAttribute("aria-label", PING_LABEL[kind]);
      expect(wheel[i]).toHaveAttribute("title", PING_LABEL[kind]);
      const marker = markers.find((element) => element.getAttribute("data-ping") === kind);
      expect(marker?.getAttribute("aria-label")).toContain(PING_LABEL[kind]);
    });
  });
});
