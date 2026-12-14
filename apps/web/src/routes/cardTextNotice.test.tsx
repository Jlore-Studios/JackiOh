// R6984000: the Show card text buttons (the page header's and the Statistics breakdown's) arm their own kept/refused
// notice from their own press only. The Statistics page's end-to-end proof is stats.test.tsx's.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  CARD_TEXT_KEY,
  CardTextButton,
  cardTextTestid,
  isCardTextUnsaved,
  resetCardTextForTests,
  useCardText,
} from "./cardText.tsx";

/** The header's and the dialog's buttons sharing one choice, as the Statistics page draws them. */
function Harness() {
  const { shown, toggle } = useCardText();
  return (
    <>
      <CardTextButton shown={shown} onToggle={toggle} />
      <CardTextButton shown={shown} onToggle={toggle} testid={cardTextTestid.dialog} className="stats-view-btn" />
    </>
  );
}

const noticeId = (testid: string): string => `storage-notice-${testid}`;
const retryId = (testid: string): string => `storage-retry-${testid}`;

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  resetCardTextForTests();
  vi.restoreAllMocks();
});

describe("R6984000 the Show card text buttons say when the device refused to keep the choice", () => {
  it("R6984000 a refused flip shows the notice beside the pressed button only, and Try again keeps the same choice", () => {
    render(<Harness />);
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    fireEvent.click(screen.getByTestId(cardTextTestid.dialog));
    // The choice holds for the page, the dialog's button says so, and the header's, never pressed, does not.
    expect(screen.getByTestId(cardTextTestid.dialog)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
    expect(isCardTextUnsaved()).toBe(true);
    expect(screen.getByTestId(noticeId(cardTextTestid.dialog))).toHaveTextContent("This device could not keep this setting");
    expect(screen.getByTestId(retryId(cardTextTestid.dialog))).toBeInTheDocument();
    expect(screen.queryByTestId(noticeId(cardTextTestid.toggle))).toBeNull();
    // Try again with storage still refusing keeps the notice.
    fireEvent.click(screen.getByTestId(retryId(cardTextTestid.dialog)));
    expect(screen.getByTestId(noticeId(cardTextTestid.dialog))).toBeInTheDocument();
    refuse.mockRestore();
    // Once storage keeps it, the same choice lands and the notice clears.
    fireEvent.click(screen.getByTestId(retryId(cardTextTestid.dialog)));
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    expect(isCardTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.getByTestId(cardTextTestid.dialog)).toHaveAttribute("aria-pressed", "true");
  });

  it("R6984000 a kept flip shows no notice, either button", () => {
    render(<Harness />);
    fireEvent.click(screen.getByTestId(cardTextTestid.toggle));
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("1");
    fireEvent.click(screen.getByTestId(cardTextTestid.dialog));
    expect(window.localStorage.getItem(CARD_TEXT_KEY)).toBe("0");
    expect(isCardTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("R6984000 nothing renders unprompted: a stored choice on mount and another tab's write say nothing", () => {
    window.localStorage.setItem(CARD_TEXT_KEY, "1");
    render(<Harness />);
    expect(screen.getByTestId(cardTextTestid.toggle)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("status")).toBeNull();
    // Another tab's write while this page holds a refused choice clears it without arming a notice.
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    fireEvent.click(screen.getByTestId(cardTextTestid.toggle));
    refuse.mockRestore();
    expect(screen.getByTestId(noticeId(cardTextTestid.toggle))).toBeInTheDocument();
    window.localStorage.setItem(CARD_TEXT_KEY, "0");
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: CARD_TEXT_KEY, newValue: "0" }));
    });
    expect(isCardTextUnsaved()).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    // The dialog's button was never pressed, so a later refusal by the header never lights it.
    expect(screen.queryByTestId(noticeId(cardTextTestid.dialog))).toBeNull();
  });
});
