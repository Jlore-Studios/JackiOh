import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";

import type { AssaultLevel } from "@jackioh/run";

import { CHINESE } from "../../cards/chinese.ts";
import { REF_TOOLTIP_TESTID } from "../../cards/CardRef.tsx";
import { REF_HOVER_DELAY_MS } from "../../cards/constants.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import zhCN from "../../i18n/zh-CN.json";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { assaultTestid } from "../testids.ts";
import { CONTENT, DAY } from "../test/fixtures.ts";
import { Briefing } from "./Briefing.tsx";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  vi.useRealTimers();
});

function levelTwo(): AssaultLevel {
  const level = DAY.levels[1];
  if (level === undefined) throw new Error("fixture level 2 is missing");
  return level;
}

/** Level 2 with a second boost that is not new beside its new one. */
function twoBoosts(): AssaultLevel {
  const level = levelTwo();
  return { ...level, upgrades: [...level.upgrades, { kind: "extraDraw", stacks: 2 }] };
}

function boostRow(name: RegExp): HTMLElement {
  const row = within(screen.getByTestId(assaultTestid.briefing)).getByText(name).closest("li");
  if (row === null) throw new Error(`no boost row for ${String(name)}`);
  return row;
}

it("names the enemy, the doctrine line, the Commander's two cards and the new upgrades", () => {
  const level = DAY.levels[1];
  if (level === undefined) throw new Error("fixture level 2 is missing");
  render(<Briefing content={CONTENT} level={level} onFight={() => undefined} onAbandon={() => undefined} />);

  const briefing = screen.getByTestId(assaultTestid.briefing);
  expect(briefing).toHaveTextContent("Bastion Node");
  expect(briefing).toHaveTextContent("Walls, shields and Traps punish attacks.");
  expect(briefing).toHaveTextContent("Big D-fender");
  expect(briefing).toHaveTextContent("Speciesist");
  const fresh = within(briefing).getByText(/Hardened Shell/).closest("li");
  expect(fresh).toHaveAttribute("data-new", "true");
  expect(screen.getByTestId(assaultTestid.fightStart)).toHaveTextContent("Fight");
});

it("R711000 the level, the deck and the strength print in the reader's digits", () => {
  const restore = writeArabicDigits();
  try {
    const level = DAY.levels[1];
    if (level === undefined) throw new Error("fixture level 2 is missing");
    render(<Briefing content={CONTENT} level={level} onFight={() => undefined} onAbandon={() => undefined} />);
    const briefing = screen.getByTestId(assaultTestid.briefing);
    expect(briefing).toHaveTextContent(`Level ${arabicDigits(2)}`);
    expect(briefing).toHaveTextContent(`Deck: ${arabicDigits(2)} cards`);
    expect(briefing).toHaveTextContent(`× ${arabicDigits(1)}`);
  } finally {
    restore();
  }
});

it("R711000 a language switch redraws the Commander's card names without leaving the briefing", async () => {
  const level = DAY.levels[1];
  if (level === undefined) throw new Error("fixture level 2 is missing");
  render(<Briefing content={CONTENT} level={level} onFight={() => undefined} onAbandon={() => undefined} />);

  const briefing = screen.getByTestId(assaultTestid.briefing);
  expect(briefing).toHaveTextContent("Big D-fender");
  expect(briefing).toHaveTextContent("Speciesist");

  await act(async () => {
    await setLocale("zh-CN");
  });
  expect(briefing).toHaveTextContent(CHINESE["core-001"]?.name ?? "missing core-001 name");
  expect(briefing).toHaveTextContent(CHINESE["core-002"]?.name ?? "missing core-002 name");

  await act(async () => {
    await setLocale("en");
  });
  expect(briefing).toHaveTextContent("Big D-fender");
  expect(briefing).toHaveTextContent("Speciesist");
});

it("R4582002 each boost shows its name, stacks and effect line, the new one still marked", () => {
  render(<Briefing content={CONTENT} level={twoBoosts()} onFight={() => undefined} onAbandon={() => undefined} />);

  const armor = boostRow(/Hardened Shell/);
  expect(armor).toHaveTextContent("Hardened Shell × 1");
  expect(within(armor).getByText("Its hero starts with Armor.")).toBeInTheDocument();
  expect(armor).toHaveAttribute("data-new", "true");
  expect(armor).toHaveTextContent("New this level");

  const draw = boostRow(/Parallel Inference/);
  expect(draw).toHaveTextContent("Parallel Inference × 2");
  expect(within(draw).getByText("An extra draw each turn.")).toBeInTheDocument();
  expect(draw).not.toHaveAttribute("data-new");
  expect(draw).not.toHaveTextContent("New this level");
});

it("R4582002 a boost's effect line reads in the reader's language", async () => {
  render(<Briefing content={CONTENT} level={levelTwo()} onFight={() => undefined} onAbandon={() => undefined} />);
  const briefing = screen.getByTestId(assaultTestid.briefing);
  expect(briefing).toHaveTextContent("Its hero starts with Armor.");

  await act(async () => {
    await setLocale("zh-CN");
  });
  expect(briefing).not.toHaveTextContent("Its hero starts with Armor.");
  expect(briefing).toHaveTextContent(zhCN["Its hero starts with Armor."]);
});

it("R279 a tap on a Commander's card opens its face, and a second tap closes it", async () => {
  const user = userEvent.setup();
  render(<Briefing content={CONTENT} level={levelTwo()} onFight={() => undefined} onAbandon={() => undefined} />);
  const name = screen.getByText("Big D-fender");
  expect(screen.queryByTestId(REF_TOOLTIP_TESTID)).not.toBeInTheDocument();

  await user.pointer({ keys: "[TouchA]", target: name });
  const tooltip = screen.getByTestId(REF_TOOLTIP_TESTID);
  expect(tooltip).toHaveAttribute("data-ref", "core-001");
  expect(tooltip).toHaveAttribute("data-ref-face", "base");

  await user.pointer({ keys: "[TouchA]", target: name });
  expect(screen.queryByTestId(REF_TOOLTIP_TESTID)).not.toBeInTheDocument();
});

it("R279 a mouse resting on a Commander's card opens its face", () => {
  vi.useFakeTimers();
  render(<Briefing content={CONTENT} level={levelTwo()} onFight={() => undefined} onAbandon={() => undefined} />);

  fireEvent.pointerEnter(screen.getByText("Speciesist"), { pointerType: "mouse" });
  expect(screen.queryByTestId(REF_TOOLTIP_TESTID)).not.toBeInTheDocument();
  act(() => {
    vi.advanceTimersByTime(REF_HOVER_DELAY_MS);
  });
  expect(screen.getByTestId(REF_TOOLTIP_TESTID)).toHaveAttribute("data-ref", "core-002");
});

it("a Commander's card the catalog lacks stays plain text", () => {
  const content = {
    ...CONTENT,
    commanders: CONTENT.commanders.map((commander) => ({ ...commander, cards: ["core-001", "no-such-card"] })),
  };
  render(<Briefing content={content} level={levelTwo()} onFight={() => undefined} onAbandon={() => undefined} />);

  expect(screen.getByText("no-such-card").closest(".cf-ref")).toBeNull();
  expect(screen.getByText("Big D-fender").closest(".cf-ref")).not.toBeNull();
});

it("Abandon attempt asks in visible text, and Cancel puts the button back", async () => {
  const user = userEvent.setup();
  const onFight = vi.fn();
  const onAbandon = vi.fn();
  render(<Briefing content={CONTENT} level={levelTwo()} onFight={onFight} onAbandon={onAbandon} />);
  expect(screen.queryByText("Abandon this attempt?")).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Abandon attempt" }));
  expect(screen.getByText("Abandon this attempt?")).toBeVisible();
  expect(screen.getByRole("alertdialog")).toHaveAccessibleName("Abandon this attempt?");

  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByText("Abandon this attempt?")).not.toBeInTheDocument();
  expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Abandon attempt" })).toBeInTheDocument();
  expect(onAbandon).not.toHaveBeenCalled();
  expect(onFight).not.toHaveBeenCalled();

  await user.click(screen.getByRole("button", { name: "Abandon attempt" }));
  await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Abandon attempt" }));
  expect(onAbandon).toHaveBeenCalledTimes(1);
  expect(onFight).not.toHaveBeenCalled();
});
