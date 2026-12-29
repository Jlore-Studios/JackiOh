// `/dev/battlegrounds`: the screens on the local game, the real module under both.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { bgConstants } from "../../battlegrounds/content.ts";
import { bgTestid } from "../../battlegrounds/testids.ts";
import BattlegroundsDevRoute from "./battlegrounds.tsx";

afterEach(cleanup);

const heroes = (): string[] => [...document.querySelectorAll(".bg-hero button")].map((button) => button.getAttribute("data-testid") ?? "");

describe("the Battlegrounds dev route", () => {
  it("plays from the hero pick to the second shop against bots, with no server", () => {
    render(<BattlegroundsDevRoute search="?seed=route" />);
    fireEvent.click(screen.getByTestId(heroes()[0] ?? ""));
    const [card] = screen.getByTestId(bgTestid.tavern).querySelectorAll<HTMLElement>(".bg-card");
    if (card === undefined) throw new Error("an empty shop");
    fireEvent.click(card);
    fireEvent.click(screen.getByTestId(bgTestid.buy));
    expect(screen.getByTestId(bgTestid.hand).querySelectorAll(".bg-card")).toHaveLength(1);
    // What is left after the Unit pays for one refresh each.
    const { goldStart, unitPrice, refreshPrice } = bgConstants();
    for (let gold = goldStart - unitPrice; gold > 0; gold -= refreshPrice) {
      expect(screen.getByTestId(bgTestid.gold).textContent).toBe(`${String(gold)} gold`);
      fireEvent.click(screen.getByTestId(bgTestid.refresh));
    }
    expect(screen.getByTestId(bgTestid.gold).textContent).toBe("0 gold");
    fireEvent.click(screen.getByTestId(bgTestid.refresh));
    expect(screen.getByTestId(bgTestid.refusal).textContent).toBe("Not enough gold: this costs 1.");
    fireEvent.click(screen.getByTestId(bgTestid.ready));
    fireEvent.click(screen.getByTestId(bgTestid.skip));
    fireEvent.click(screen.getByTestId(bgTestid.next));
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Round 2");
  });

  it("deals the same game from the same seed", () => {
    render(<BattlegroundsDevRoute search="?seed=route" />);
    const first = heroes();
    cleanup();
    render(<BattlegroundsDevRoute search="?seed=route" />);
    expect(heroes()).toEqual(first);
    expect(first).toHaveLength(4);
  });

  it("sheets every augment and hero power icon at 24, 48 and 96 pixels", () => {
    render(<BattlegroundsDevRoute search="?icons" />);
    const page = screen.getByTestId(bgTestid.iconSheetPage);
    expect(page.querySelectorAll("figure")).toHaveLength(36 + 16);
    for (const figure of page.querySelectorAll("figure")) {
      expect(figure.querySelectorAll(".bg-augicon__svg, .bg-power__svg")).toHaveLength(3);
    }
  });
});
