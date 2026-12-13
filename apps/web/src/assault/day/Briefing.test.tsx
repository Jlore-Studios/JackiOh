import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { CHINESE } from "../../cards/chinese.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { assaultTestid } from "../testids.ts";
import { CONTENT, DAY } from "../test/fixtures.ts";
import { Briefing } from "./Briefing.tsx";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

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
