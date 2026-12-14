// ME-SECRET's badges (Meditative MB05, R860): one badge per secret a seat holds, naming the
// choice only where the view carries it. Presentation only (CLAUDE.md rule 7): whether the choice
// is there is the engine's `viewFor` to decide.

import type { PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import Board from "./Board.tsx";
import { fullBoardView } from "../test/fixtures.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { SECRET_WORDS } from "./secrets.ts";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

function secreted(): PlayerView {
  const base = fullBoardView();
  return {
    ...base,
    you: { ...base.you, secrets: [{ id: "secret-1", choice: "greed" }] },
    opponent: { ...base.opponent, secrets: [{ id: "secret-2" }] },
  };
}

describe("secrets badges", () => {
  it("R860 the owner's badge names the choice, the opponent's says only Secret", () => {
    render(<Board view={secreted()} />);

    const mine = screen.getByTestId("secrets-you");
    const badges = [...mine.querySelectorAll(".secret-badge")];
    expect(badges.map((badge) => badge.textContent)).toEqual(["Secret: Greed"]);
    expect(badges.map((badge) => badge.getAttribute("data-secret-id"))).toEqual(["secret-1"]);
    expect(badges.map((badge) => badge.getAttribute("data-choice"))).toEqual(["greed"]);

    const theirs = screen.getByTestId("secrets-opponent");
    const foe = [...theirs.querySelectorAll(".secret-badge")];
    expect(foe.map((badge) => badge.textContent)).toEqual(["Secret"]);
    expect(foe.map((badge) => badge.getAttribute("data-secret-id"))).toEqual(["secret-2"]);
    expect(foe.map((badge) => badge.getAttribute("data-choice"))).toEqual([null]);
  });

  it("R860 a side with no secret draws no badge", () => {
    render(<Board view={fullBoardView()} />);
    expect(screen.queryByTestId("secrets-you")).toBeNull();
    expect(screen.queryByTestId("secrets-opponent")).toBeNull();
  });
});

// #7195: the secret badge is the tray's last chip with no touch path, so a tap on it opens the
// same kind of bubble the counter and Rift chips open (#7105, #6988). The badge still names the
// choice only where the view carries it (R860, CLAUDE.md rule 7).
describe("#7195 the secret badges explain themselves on tap", () => {
  it("#7195 tapping the owner's badge opens its choice-naming bubble, and a tap elsewhere closes it", () => {
    render(<Board view={secreted()} />);
    const badge = screen.getByTestId("secrets-you").querySelector(".secret-badge") as HTMLElement;
    expect(badge).toHaveTextContent("Secret: Greed");
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(badge);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    // The bubble carries the badge's own choice-naming text, and the badge is unchanged.
    expect(bubble.textContent).toBe(badge.textContent);
    expect(bubble).toHaveTextContent("Secret: Greed");
    expect(badge).toHaveTextContent("Secret: Greed");
    expect(badge).toHaveAttribute("data-choice", "greed");

    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("#7195 the opponent's bubble names no choice word and the badge carries no data-choice", () => {
    render(<Board view={secreted()} />);
    const badge = screen.getByTestId("secrets-opponent").querySelector(".secret-badge") as HTMLElement;
    expect(badge).toHaveTextContent("Secret");
    expect(badge.getAttribute("data-choice")).toBeNull();

    fireEvent.click(badge);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    for (const word of Object.values(SECRET_WORDS)) expect(bubble.textContent).not.toContain(word);
    // The badge still says only "Secret" and still carries no choice.
    expect(badge).toHaveTextContent("Secret");
    expect(badge.getAttribute("data-choice")).toBeNull();
  });

  it("#7195 secret bubbles read translated in zh-CN", async () => {
    await setLocale("zh-CN");
    render(<Board view={secreted()} />);

    const mine = screen.getByTestId("secrets-you").querySelector(".secret-badge") as HTMLElement;
    fireEvent.click(mine);
    const ownerBubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(ownerBubble.textContent).toBe(mine.textContent);
    expect(ownerBubble.textContent).toContain("秘密");
    expect(ownerBubble.textContent).not.toContain("Secret");
    fireEvent.click(mine);

    const foe = screen.getByTestId("secrets-opponent").querySelector(".secret-badge") as HTMLElement;
    fireEvent.click(foe);
    const foeBubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(foeBubble.textContent).toContain("隐藏的选择");
    expect(foeBubble.textContent).not.toContain("hidden choice");
    for (const word of Object.values(SECRET_WORDS)) expect(foeBubble.textContent).not.toContain(word);
    for (const word of ["贪婪", "攻击", "防御"]) expect(foeBubble.textContent).not.toContain(word);
  });
});
