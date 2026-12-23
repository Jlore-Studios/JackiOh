// The practice sandbox panel (#923): every tool sends the engine's `sandbox` op built from the player's picks (rule 7).

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { registeredCatalog } from "@jackioh/engine";
import type { SandboxOp } from "@jackioh/shared";

import { CHINESE } from "../cards/chinese.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { baseView, card, emptySide, unit } from "../test/fixtures.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { SandboxPanel } from "./SandboxPanel.tsx";
import { practiceTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

function setup(held = false): { onTool: ReturnType<typeof vi.fn<(op: SandboxOp) => void>>; onHold: ReturnType<typeof vi.fn<(held: boolean) => void>> } {
  const onTool = vi.fn<(op: SandboxOp) => void>();
  const onHold = vi.fn<(held: boolean) => void>();
  const view = baseView({
    you: emptySide("p1", { units: [unit("p1", { instanceId: "mine-1" }), null, null, null, null], hand: [card({ instanceId: "held-1" })] }),
    opponent: emptySide("p2", { hand: { count: 2 }, units: [null, unit("p2", { instanceId: "theirs-1" }), null, null, null] }),
  });
  render(<SandboxPanel view={view} defs={registeredCatalog()} held={held} onHold={onHold} onTool={onTool} />);
  return { onTool, onHold };
}

function type(testid: string, value: string): void {
  fireEvent.change(screen.getByTestId(testid), { target: { value } });
}

describe("R923000 the sandbox's dev tools panel", () => {
  it("R923000 opens over the board, hides to a button and comes back; its hold checkbox asks to hold the AI", () => {
    const { onHold } = setup();
    expect(screen.getByTestId(practiceTestid.sandboxPanel)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxHold));
    expect(onHold).toHaveBeenCalledWith(true);

    fireEvent.click(screen.getByTestId(practiceTestid.sandboxToggle));
    expect(screen.queryByTestId(practiceTestid.sandboxPanel)).toBeNull();
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxToggle));
    expect(screen.getByTestId(practiceTestid.sandboxPanel)).toBeInTheDocument();
  });

  it("R923001 a found card is spawned for the seat and zone picked, Radiant when asked", () => {
    const { onTool } = setup();
    const speciesist = Object.values(registeredCatalog()).find((def) => def.name === "Speciesist");
    expect(speciesist).toBeDefined();
    if (speciesist === undefined) return;

    expect(screen.getByTestId(practiceTestid.sandboxSpawn), "nothing picked yet").toBeDisabled();
    type(practiceTestid.sandboxSearch, "speciesist");
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxResult(speciesist.id)));
    expect(screen.getByTestId(practiceTestid.sandboxResult(speciesist.id))).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSpawn));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "spawn", player: "p1", defId: speciesist.id, to: { zone: "hand" } });

    // The AI's unit row, lane 3, Radiant; every zone of the field is offered, and the piles.
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxRadiant));
    fireEvent.change(screen.getByTestId(practiceTestid.sandboxSpawnSeat), { target: { value: "opponent" } });
    const where = screen.getByTestId(practiceTestid.sandboxSpawnWhere);
    const values = within(where)
      .getAllByRole("option")
      .map((option) => (option as HTMLOptionElement).value);
    expect(values).toEqual(["hand", "units:1", "units:2", "units:3", "units:4", "units:5", "backrow:1", "backrow:2", "backrow:3", "backrow:4", "backrow:5", "graveyard", "libraryTop"]);
    fireEvent.change(where, { target: { value: "units:3" } });
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSpawn));
    expect(onTool).toHaveBeenLastCalledWith({
      kind: "spawn",
      player: "p2",
      defId: speciesist.id,
      radiant: true,
      to: { zone: "field", row: "units", lane: 3 },
    });

    fireEvent.change(where, { target: { value: "libraryTop" } });
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSpawn));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "spawn", player: "p2", defId: speciesist.id, radiant: true, to: { zone: "libraryTop" } });
  });

  it("R923002 sets a hero's health and Armor and a player's mana, sending only the values given", () => {
    const { onTool } = setup();
    expect(screen.getByTestId(practiceTestid.sandboxSetHero), "nothing to set yet").toBeDisabled();
    type(practiceTestid.sandboxHealth, "12");
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSetHero));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "setHero", player: "p1", health: 12 });

    fireEvent.change(screen.getByTestId(practiceTestid.sandboxHeroSeat), { target: { value: "opponent" } });
    type(practiceTestid.sandboxHealth, "");
    type(practiceTestid.sandboxArmor, "5");
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSetHero));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "setHero", player: "p2", armor: 5 });

    expect(screen.getByTestId(practiceTestid.sandboxSetMana)).toBeDisabled();
    type(practiceTestid.sandboxManaCurrent, "3");
    type(practiceTestid.sandboxManaMax, "7");
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxSetMana));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "setMana", player: "p1", current: 3, max: 7 });
  });

  it("R923002 draws the count asked for the seat picked", () => {
    const { onTool } = setup();
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxDraw));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "draw", player: "p1", count: 1 });
    fireEvent.change(screen.getByTestId(practiceTestid.sandboxDrawSeat), { target: { value: "opponent" } });
    type(practiceTestid.sandboxDrawCount, "3");
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxDraw));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "draw", player: "p2", count: 3 });
    type(practiceTestid.sandboxDrawCount, "");
    expect(screen.getByTestId(practiceTestid.sandboxDraw)).toBeDisabled();
  });

  it("R923003 destroys a card on the field and removes any card it can see; a card in hand is removed, never destroyed", () => {
    const { onTool } = setup();
    const target = screen.getByTestId(practiceTestid.sandboxTarget);
    const offered = within(target)
      .getAllByRole("option")
      .map((option) => (option as HTMLOptionElement).value);
    expect(offered).toEqual(["", "mine-1", "held-1", "theirs-1"]);
    expect(screen.getByTestId(practiceTestid.sandboxDestroy)).toBeDisabled();
    expect(screen.getByTestId(practiceTestid.sandboxRemove)).toBeDisabled();

    fireEvent.change(target, { target: { value: "theirs-1" } });
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxDestroy));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "destroy", instanceId: "theirs-1" });
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxRemove));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "remove", instanceId: "theirs-1" });

    fireEvent.change(target, { target: { value: "held-1" } });
    expect(screen.getByTestId(practiceTestid.sandboxDestroy)).toBeDisabled();
    fireEvent.click(screen.getByTestId(practiceTestid.sandboxRemove));
    expect(onTool).toHaveBeenLastCalledWith({ kind: "remove", instanceId: "held-1" });
  });

  it("R711000 a language switch renames the results, Spawn and the remove menu in place, and searches again", async () => {
    setup();
    const defs = registeredCatalog();
    const speciesist = Object.values(defs).find((def) => def.name === "Speciesist");
    if (speciesist === undefined) throw new Error("the catalog has Speciesist");
    const chinese = CHINESE[speciesist.id]?.name ?? "";
    expect(chinese).not.toBe("");
    const mineId = unit("p1").defId;
    const mine = { english: defs[mineId]?.name ?? "", chinese: CHINESE[mineId]?.name ?? "" };
    const offered = (): string => screen.getByTestId(practiceTestid.sandboxTarget).textContent ?? "";

    expect(offered()).toContain(mine.english);
    type(practiceTestid.sandboxSearch, "speciesist");
    const result = screen.getByTestId(practiceTestid.sandboxResult(speciesist.id));
    expect(result).toHaveAttribute("aria-label", "Speciesist");
    fireEvent.click(result);
    expect(screen.getByRole("heading", { name: "Spawn Speciesist" })).toBeInTheDocument();
    type(practiceTestid.sandboxSearch, chinese);
    expect(screen.getByText("No card matches.")).toBeInTheDocument();

    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(practiceTestid.sandboxResult(speciesist.id))).toHaveAttribute("aria-label", chinese);
    expect(screen.getByRole("heading", { name: t("Spawn {name}", { name: chinese }) })).toBeInTheDocument();
    expect(mine.chinese).not.toBe("");
    expect(offered()).toContain(mine.chinese);
    expect(offered()).not.toContain(mine.english);
  });

  it("#2115 the card search waits behind a grid until the catalog is in", () => {
    const view = baseView({ you: emptySide("p1"), opponent: emptySide("p2") });
    const panel = (defs: ReturnType<typeof registeredCatalog> | null) => (
      <SandboxPanel view={view} defs={defs} held={false} onHold={vi.fn()} onTool={vi.fn()} />
    );
    const { rerender } = render(panel(null));
    expectSkeleton(screen.getByText("Loading the cards…"), "grid");

    rerender(panel(registeredCatalog()));
    expect(screen.queryByText("Loading the cards…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });
});
