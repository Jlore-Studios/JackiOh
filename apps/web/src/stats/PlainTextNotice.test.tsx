// R6984000: the Plain text button arms its kept/refused notice from its own press only. The Statistics page's
// end-to-end proof is routes/stats.test.tsx's.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  PLAIN_TEXT_KEY,
  PlainTextButton,
  isPlainTextUnsaved,
  resetPlainTextForTests,
  usePlainText,
} from "./PlainText.tsx";
import { statsTestid } from "./testids.ts";

function Harness() {
  const { shown, toggle } = usePlainText();
  return <PlainTextButton shown={shown} onToggle={toggle} />;
}

const notice = `storage-notice-${statsTestid.plainTextToggle}`;
const retry = `storage-retry-${statsTestid.plainTextToggle}`;

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  resetPlainTextForTests();
  vi.restoreAllMocks();
});

describe("R6984000 the Plain text button says when the device refused to keep the choice", () => {
  it("R6984000 a refused flip shows the notice with Try again, and a kept retry keeps the same choice and clears it", () => {
    render(<Harness />);
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    fireEvent.click(screen.getByTestId(statsTestid.plainTextToggle));
    expect(screen.getByTestId(statsTestid.plainTextToggle)).toHaveAttribute("aria-pressed", "true");
    expect(isPlainTextUnsaved()).toBe(true);
    expect(screen.getByTestId(notice)).toHaveTextContent("This device could not keep this setting");
    // Still refused: Try again leaves the notice up.
    fireEvent.click(screen.getByTestId(retry));
    expect(screen.getByTestId(notice)).toBeInTheDocument();
    refuse.mockRestore();
    fireEvent.click(screen.getByTestId(retry));
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("1");
    expect(isPlainTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.getByTestId(statsTestid.plainTextToggle)).toHaveAttribute("aria-pressed", "true");
  });

  it("R6984000 a kept flip shows no notice", () => {
    render(<Harness />);
    fireEvent.click(screen.getByTestId(statsTestid.plainTextToggle));
    expect(window.localStorage.getItem(PLAIN_TEXT_KEY)).toBe("1");
    expect(isPlainTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("R6984000 nothing renders unprompted: a stored choice on mount and another tab's write say nothing", () => {
    window.localStorage.setItem(PLAIN_TEXT_KEY, "1");
    render(<Harness />);
    expect(screen.getByTestId(statsTestid.plainTextToggle)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("status")).toBeNull();
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    fireEvent.click(screen.getByTestId(statsTestid.plainTextToggle));
    refuse.mockRestore();
    expect(screen.getByTestId(notice)).toBeInTheDocument();
    window.localStorage.setItem(PLAIN_TEXT_KEY, "0");
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: PLAIN_TEXT_KEY, newValue: "0" }));
    });
    expect(isPlainTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
  });
});
