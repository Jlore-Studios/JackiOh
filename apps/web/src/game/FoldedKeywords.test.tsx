// #6896: a folded "+n" keyword list read in full on touch, as a modifier badge's label is (ModifierBadge.test.tsx).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ModifierBadge } from "./ModifierBadge.tsx";
import FoldedKeywords, { foldedBubbleTestid } from "./FoldedKeywords.tsx";

afterEach(() => {
  cleanup();
});

const WORDS = ["Rush", "Lifesteal", "Reborn"];

describe("#6896 the folded keywords", () => {
  it("R4747000 a tap on +n opens a bubble naming exactly the folded keywords in the order given, on the page", () => {
    render(<FoldedKeywords words={WORDS} join=", " />);
    const more = screen.getByRole("button", { name: "+3, Rush, Lifesteal, Reborn" });
    expect(more).toHaveTextContent("+3");
    expect(screen.queryByTestId(foldedBubbleTestid())).toBeNull();
    fireEvent.click(more);
    const bubble = screen.getByTestId(foldedBubbleTestid());
    expect(bubble).toHaveTextContent("Rush, Lifesteal, Reborn");
    expect(bubble.parentElement).toBe(document.body);
    expect(more).toHaveAttribute("aria-controls", bubble.id);
  });

  it("the hover text is the same list", () => {
    render(<FoldedKeywords words={WORDS} join="、" />);
    expect(screen.getByRole("button")).toHaveAttribute("title", "Rush、Lifesteal、Reborn");
  });

  it("its name holds the count it prints (WCAG 2.5.3), then the list", () => {
    render(<FoldedKeywords words={WORDS} join=", " />);
    const more = screen.getByRole("button", { name: "+3, Rush, Lifesteal, Reborn" });
    expect(more).toHaveTextContent(/^\+3$/);
  });

  it("a second tap, a tap elsewhere or focus leaving closes it; focus into the bubble keeps it", () => {
    render(<FoldedKeywords words={WORDS} join=", " />);
    const more = screen.getByRole("button");
    fireEvent.click(more);
    fireEvent.click(more);
    expect(screen.queryByTestId(foldedBubbleTestid())).toBeNull();
    fireEvent.click(more);
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(foldedBubbleTestid())).toBeNull();
    fireEvent.click(more);
    fireEvent.blur(more, { relatedTarget: document.body });
    expect(screen.queryByTestId(foldedBubbleTestid())).toBeNull();
    fireEvent.click(more);
    fireEvent.blur(more, { relatedTarget: screen.getByTestId(foldedBubbleTestid()) });
    expect(screen.getByTestId(foldedBubbleTestid())).toBeInTheDocument();
  });

  it("opening another badge's bubble closes it", () => {
    render(
      <>
        <FoldedKeywords words={WORDS} join=", " />
        <ModifierBadge modifier={{ id: "m1", label: "A modifier" }} />
      </>,
    );
    fireEvent.click(screen.getByRole("button", { name: "+3, Rush, Lifesteal, Reborn" }));
    expect(screen.getByTestId(foldedBubbleTestid())).toBeInTheDocument();
    const other = screen.getByRole("button", { name: "A modifier" });
    fireEvent.pointerDown(other);
    fireEvent.click(other);
    expect(screen.queryByTestId(foldedBubbleTestid())).toBeNull();
    expect(screen.getByTestId("modifier-full-m1")).toBeInTheDocument();
  });

  it("the press never reaches the card beneath: not the click, not a click on the bubble (a key is the card's to ignore: field-badges.test.tsx)", () => {
    const card = vi.fn();
    render(
      // A stand-in for Card.tsx's own click, which selects or targets.
      <div role="presentation" onClick={card}>
        <FoldedKeywords words={WORDS} join=", " />
      </div>,
    );
    const more = screen.getByRole("button");
    fireEvent.click(more);
    fireEvent.click(screen.getByTestId(foldedBubbleTestid()));
    expect(card).not.toHaveBeenCalled();
  });
});
