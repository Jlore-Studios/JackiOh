import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { assaultTestid } from "../testids.ts";
import { CONTENT, RECORD, TOWER_CONSTANTS, TOWER_DAY, towerRecord } from "../test/fixtures.ts";
import { AbandonedScreen, AfterLevelScreen, LostScreen, RepelledScreen, type TowerContext } from "./ResultScreens.tsx";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

it("the after-level, repelled and abandoned screens", () => {
  const { rerender } = render(<AfterLevelScreen beaten={1} next={2} onContinue={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent("Level 1 beaten");

  rerender(<LostScreen record={RECORD} onTryAgain={() => undefined} onBack={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent("The Assault repelled you");
  expect(screen.getByTestId(assaultTestid.record)).toHaveTextContent("Attempts: 2");

  rerender(<RepelledScreen record={RECORD} turns={17} onBack={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent("Assault repelled");
  expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent("17 turns");

  rerender(<AbandonedScreen record={RECORD} onBack={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent("Attempt abandoned");
});

it("R711000 the after-level and repelled lines read in the reader's digits", () => {
  const restore = writeArabicDigits();
  try {
    const { unmount } = render(<AfterLevelScreen beaten={12} next={13} onContinue={() => undefined} />);
    expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent(`Level ${arabicDigits(12)} beaten`);
    expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent(`level ${arabicDigits(13)}.`);
    unmount();

    render(<RepelledScreen record={RECORD} turns={17} onBack={() => undefined} />);
    expect(screen.getByTestId(assaultTestid.result)).toHaveTextContent(`${arabicDigits(17)} turns`);
  } finally {
    restore();
  }
});

const towerOf = (best: number, over: Partial<typeof RECORD> = {}): TowerContext => ({
  day: TOWER_DAY,
  content: CONTENT,
  constants: TOWER_CONSTANTS,
  record: towerRecord(best, over),
});

it("#8350 after a won level the tower shows the climber one floor higher", () => {
  render(<AfterLevelScreen beaten={7} next={8} tower={towerOf(7)} onContinue={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.level(8))).toContainElement(screen.getByTestId(assaultTestid.climber));
  expect(screen.getByTestId(assaultTestid.level(7))).toHaveAttribute("data-beaten", "true");
  expect(screen.getByTestId(assaultTestid.towerHeight)).toHaveTextContent("Floor 8 of 20");
  expect(screen.getByTestId(assaultTestid.climber)).toHaveAttribute("data-motion", "climb");
});

it("#8350 a lost attempt shows the highest floor beaten and marks the checkpoint Try again starts from", () => {
  render(<LostScreen record={towerRecord(8, { checkpoints: [6] })} tower={towerOf(8, { checkpoints: [6] })} onTryAgain={() => undefined} onBack={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.level(8))).toContainElement(screen.getByTestId(assaultTestid.climber));
  expect(screen.getByTestId(assaultTestid.level(6))).toHaveAttribute("data-restart", "true");
});

it("#8350 a repelled week puts the climber on the summit", () => {
  render(<RepelledScreen record={towerRecord(20)} turns={30} tower={towerOf(20)} onBack={() => undefined} />);
  expect(screen.getByTestId(assaultTestid.level(20))).toContainElement(screen.getByTestId(assaultTestid.climber));
});
