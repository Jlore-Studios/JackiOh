import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { assaultTestid } from "../testids.ts";
import { RECORD } from "../test/fixtures.ts";
import { AbandonedScreen, AfterLevelScreen, LostScreen, RepelledScreen } from "./ResultScreens.tsx";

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
