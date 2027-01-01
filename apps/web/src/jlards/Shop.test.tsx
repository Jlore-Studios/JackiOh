// The shop of Jlore Jlards (#10376): one press buys what `legal` lists, the engine's reason answers any other press, and
// the lists of its foot count what the view says.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useRef, useState, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, JlardsView, PlayerView } from "@jackioh/shared";

import { fullBoardView, jlardsPile, jlardsView } from "../test/fixtures.ts";
import { withCatalog } from "../test/board.tsx";
import { boughtCards, deckCards, totalOf } from "./cardLists.ts";
import { DockedShop, ShopSheet } from "./Shop.tsx";
import { ShopToggle } from "./slots.tsx";
import { jlardsTestid } from "./testids.ts";

afterEach(cleanup);

const COPPER = "jlorejlards-001";
const DIAMONDS = "jlorejlards-004";
const TIX = "jlorejlards-005";
const ACOLYTE = "jlorejlards-008";
const DOGMA = "jlorejlards-012";

const LEGAL: readonly ActionBody[] = [
  { type: "buy", pile: COPPER },
  { type: "buy", pile: COPPER, radiant: true },
  { type: "buy", pile: TIX },
  { type: "endTurn" },
];

function shown(over: Partial<PlayerView> = {}, legal = LEGAL): { onAction: ReturnType<typeof vi.fn>; rerender: (view: PlayerView) => void; view: PlayerView } {
  const view = fullBoardView({ jlards: jlardsView(), ...over });
  const onAction = vi.fn();
  const shop = (next: PlayerView): ReactElement => withCatalog(<DockedShop view={next} jlards={next.jlards ?? jlardsView()} legal={legal} onAction={onAction} />);
  const { rerender } = render(shop(view));
  return { onAction, view, rerender: (next) => rerender(shop(next)) };
}

const pile = (id: string): HTMLElement => screen.getByTestId(jlardsTestid.pile(id));
const note = (): HTMLElement => screen.getByTestId(jlardsTestid.note);

describe("#10376 the shop's piles", () => {
  it("#10376 stand in four named groups, each pile saying its price and its copies", () => {
    shown();
    const groups = screen.getAllByRole("group").map((group) => [group.getAttribute("aria-label"), within(group).getAllByRole("button").length]);
    expect(groups).toEqual([["Resources", 2], ["Valor", 1], ["Draft", 1], ["Prophet Shop", 1]]);
    expect(pile(DIAMONDS)).toHaveAccessibleName("Buy Diamonds for 4 mana, 8 left");
    expect(pile(DOGMA)).toHaveAccessibleName(/^Buy .+ for 4 Prophet, 2 left$/u);
  });

  it("#10376 one press buys, with the body the engine listed", () => {
    const { onAction } = shown();
    fireEvent.click(pile(TIX));
    expect(onAction.mock.calls).toEqual([[LEGAL[2]]]);
    expect(note()).toBeEmptyDOMElement();
  });

  it("#10376 a pile the engine refuses sends nothing and says the engine's reason, until the next view", () => {
    const { onAction, view, rerender } = shown();
    expect(pile(DIAMONDS)).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(pile(DIAMONDS));
    expect(onAction).not.toHaveBeenCalled();
    expect(note()).toHaveTextContent("It costs (4) and you have 2 mana");
    rerender({ ...view });
    expect(note()).toBeEmptyDOMElement();
  });

  it("#10376 a Locked pile shows its lock in place of its copies", () => {
    shown();
    expect(pile(ACOLYTE)).toHaveAttribute("data-locked", "true");
    expect(pile(ACOLYTE)).not.toHaveTextContent("×");
    expect(pile(COPPER)).not.toHaveAttribute("data-locked");
  });

  it("#10376 the Radiant switch shows the Radiant price and buys the Radiant copy, for that turn alone", () => {
    const { onAction, view, rerender } = shown();
    const radiant = screen.getByRole("switch", { name: "Radiant" });
    fireEvent.click(radiant);
    expect(radiant).toBeChecked();
    expect(pile(DIAMONDS)).toHaveAccessibleName("Buy Radiant Diamonds for 8 mana, 8 left");
    expect(pile(TIX)).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(pile(COPPER));
    expect(onAction.mock.calls).toEqual([[LEGAL[1]]]);
    rerender({ ...view, turn: view.turn + 2 });
    expect(radiant).not.toBeChecked();
    expect(pile(DIAMONDS)).toHaveAccessibleName("Buy Diamonds for 4 mana, 8 left");
  });

  it("#10376 on the other player's turn no pile is greyed, and none buys", () => {
    const { onAction } = shown({ active: "p2" }, []);
    expect(pile(DIAMONDS)).not.toHaveAttribute("data-refused");
    fireEvent.click(pile(COPPER));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("#10376 a dead pile is marked empty", () => {
    const jlards = jlardsView({ piles: [jlardsPile(TIX, "valor", 1, { left: 0, reason: "this pile is empty" })] });
    shown({ jlards }, []);
    expect(pile(TIX)).toHaveAttribute("data-empty", "true");
    fireEvent.click(pile(TIX));
    expect(note()).toHaveTextContent("This pile is empty");
  });
});

/** What the engine sends of a game below Radiant: no Prophet pile, no Prophet count and no Radiant price. */
function basicView(): JlardsView {
  const whole = jlardsView({ complexity: 1 });
  const bare = <T extends { prophet?: number }>({ prophet: _, ...rest }: T): Omit<T, "prophet"> => rest;
  return {
    ...whole,
    piles: whole.piles.filter((each) => each.kind !== "prophet").map(({ radiantPrice: _, radiantReason: __, ...rest }) => rest),
    you: bare(whole.you),
    opponent: bare(whole.opponent),
    thresholds: [],
  };
}

describe("R10807001 the shop of a level without Radiant and Prophet", () => {
  it("R10807001 has no Radiant switch and no Prophet group, and still sells", () => {
    const { onAction } = shown({ jlards: basicView() });
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.getAllByRole("group").map((group) => group.getAttribute("aria-label"))).toEqual(["Resources", "Valor", "Draft"]);
    fireEvent.click(pile(TIX));
    expect(onAction.mock.calls).toEqual([[LEGAL[2]]]);
  });
});

describe("#10376 the lists of the shop's foot", () => {
  it("#10376 count every card you own and every card the enemy bought", () => {
    shown();
    expect(screen.getByTestId(jlardsTestid.deck)).toHaveTextContent("Your cards 9");
    expect(screen.getByTestId(jlardsTestid.bought)).toHaveTextContent("Enemy bought 3");
    fireEvent.click(screen.getByTestId(jlardsTestid.deck));
    expect(screen.getByRole("dialog")).toHaveTextContent("Your cards");
  });

  it("#10376 group a card's copies across its zones, Resources first, and the enemy's newest first", () => {
    const { you, opponent } = jlardsView();
    const deck = deckCards(you.deck ?? [], null);
    expect(totalOf(deck)).toBe(9);
    expect(deck.find((card) => card.defId === COPPER)).toEqual({ defId: COPPER, radiant: false, count: 7 });
    expect(boughtCards(opponent.bought).map(({ defId, count }) => [defId, count])).toEqual([[COPPER, 2], [TIX, 1]]);
  });
});

describe("#10376 the shop's sheet", () => {
  /** The button and the sheet together, as the board draws them. */
  function Sheet({ onAction }: { onAction: (action: ActionBody) => void }): ReactElement {
    const [open, setOpen] = useState(false);
    const toggle = useRef<HTMLButtonElement>(null);
    const view = fullBoardView({ jlards: jlardsView() });
    const jlards = view.jlards ?? jlardsView();
    return withCatalog(
      <>
        <ShopToggle ref={toggle} view={view} jlards={jlards} open={open} onOpenChange={setOpen} sheetId="sheet" />
        {open ? <ShopSheet sheetId="sheet" toggle={toggle} onOpenChange={setOpen} view={view} jlards={jlards} legal={LEGAL} onAction={onAction} /> : null}
      </>,
    );
  }

  it("#10376 opens from a button that says the mana and Buys there are, and gives focus back when it closes", () => {
    const onAction = vi.fn();
    render(<Sheet onAction={onAction} />);
    const toggle = screen.getByTestId(jlardsTestid.toggle);
    expect(toggle).toHaveAccessibleName("Shop: 2 mana, 1 Buys");
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    fireEvent.click(pile(TIX));
    expect(onAction).toHaveBeenCalledTimes(1);
    pile(TIX).focus();
    fireEvent.keyDown(pile(TIX), { key: "Escape" });
    expect(screen.queryByTestId(jlardsTestid.shop)).toBeNull();
    expect(toggle).toHaveFocus();
  });
});
