// #10802: while the browser asks to save data, a Jlards game's mount fetches only the entries it draws at once. The
// entry modules are cold once a file, so this file imports none of them and holds one test.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { jlardsTestid } from "../jlards/testids.ts";
import { withCatalog } from "../test/board.tsx";
import { fullBoardView, jlardsView } from "../test/fixtures.ts";
import Game from "./Game.tsx";

/** Each entry module's name, noted as its code is first asked for. A chunk's `load` is not: its draw does not call it. */
const imported = vi.hoisted(() => new Set<string>());

vi.mock("../jlards/Shop.tsx", (importOriginal) => {
  imported.add("Shop");
  return importOriginal();
});
vi.mock("../jlards/Purse.tsx", (importOriginal) => {
  imported.add("Purse");
  return importOriginal();
});
vi.mock("../jlards/Premoves.tsx", (importOriginal) => {
  imported.add("Premoves");
  return importOriginal();
});
vi.mock("../jlards/HandDeal.tsx", (importOriginal) => {
  imported.add("HandDeal");
  return importOriginal();
});

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(navigator, "connection");
});

describe("#10802 a Jlards game under Save-Data", () => {
  it("#10802 saver on: a Jlards mount fetches no shop or premove code until the Shop toggle is pressed", async () => {
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    // The viewer's own turn, with no docked sidebar: jsdom matches no media query.
    render(withCatalog(<Game view={fullBoardView({ jlards: jlardsView() })} legal={[]} onAction={() => undefined} />));

    expect(await screen.findByTestId(jlardsTestid.valor("you"))).toBeInTheDocument();
    await vi.waitFor(() => expect(imported).toContain("HandDeal"));
    expect([...imported].sort()).toEqual(["HandDeal", "Purse"]);
    const toggle = screen.getByTestId(jlardsTestid.toggle);
    expect(toggle).toBeEnabled();
    expect(toggle).not.toHaveAttribute("aria-hidden");

    toggle.focus();
    fireEvent.click(toggle);
    expect(await screen.findByTestId(jlardsTestid.shop)).toBeInTheDocument();
    // The shop's piles draw the queued moves' marks, so its code brings theirs (ShopPile.tsx).
    expect([...imported].sort()).toEqual(["HandDeal", "Premoves", "Purse", "Shop"]);
    expect(screen.getByTestId(jlardsTestid.toggle)).toBe(toggle);
    expect(toggle).toHaveFocus();
  });
});
