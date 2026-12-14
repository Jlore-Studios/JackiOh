// The end of a lesson (tutorial/TutorialResult.tsx): a win, a loss, and a concede that says so (R2434002).
// R3221000: it draws through Dialog.tsx, a layer of its own, where its ✕, Escape, Back and a click outside
// the panel mean View the board.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { TURN_CAP_PLAYER_TURNS } from "@jackioh/engine/config";

import { LANES } from "../game/contract.ts";
import { dialogTestid } from "../game/Dialog.tsx";
import { pressBack } from "../test/history.ts";
import { at } from "../test/stubServer.ts";
import { TUTORIAL_LESSONS } from "./lessons.ts";
import { __resetTutorialProgressForTests, lessonStatus, readTutorialProgress } from "./progress.ts";
import { tutorialTestid } from "./testids.ts";
import { TutorialResult } from "./TutorialResult.tsx";
import { lesson } from "../test/lookups.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

function handlers() {
  return {
    onNext: vi.fn(),
    onRetry: vi.fn(),
    onBack: vi.fn(),
    onPlayPractice: vi.fn(),
    onMenu: vi.fn(),
    onViewBoard: vi.fn(),
  };
}

beforeEach(() => {
  window.localStorage.clear();
  __resetTutorialProgressForTests();
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  __resetTutorialProgressForTests();
});

describe("the end of a lesson", () => {
  it("a win completes the lesson, names what it opened and offers the next lesson", () => {
    const on = handlers();
    render(
      <TutorialResult
        result={{ winner: "p1", reason: "hero-death" }}
        viewer="p1"
        lesson={lesson(2)}
        next={lesson(3)}
        unlockedNow
        {...on}
      />,
    );
    const dialog = screen.getByTestId(tutorialTestid.result);
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(dialog).toHaveAttribute("data-outcome", "win");
    expect(dialog).toHaveAccessibleName("Lesson complete");
    expect(dialog).toHaveTextContent(`Lesson 3: ${lesson(3).title} is unlocked.`);
    expect(readTutorialProgress().completed).toContain(lesson(2).id);
    expect(lessonStatus(readTutorialProgress(), lesson(2))).toBe("completed");

    const next = screen.getByTestId(tutorialTestid.next);
    expect(next).toHaveTextContent("Next lesson");
    expect(next).toHaveFocus();
    fireEvent.click(next);
    expect(on.onNext).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId(tutorialTestid.back));
    expect(on.onBack).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(tutorialTestid.retry)).toBeNull();
  });

  it("a replayed win says what is next rather than what it unlocked", () => {
    render(
      <TutorialResult
        result={{ winner: "p2", reason: "hero-death" }}
        viewer="p2"
        lesson={lesson(1)}
        next={lesson(2)}
        unlockedNow={false}
        {...handlers()}
      />,
    );
    expect(screen.getByTestId(tutorialTestid.result)).toHaveTextContent(`Next up: Lesson 2: ${lesson(2).title}.`);
  });

  it("#7060 the unlock, next-up and lesson lines read in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const { unmount } = render(
        <TutorialResult result={{ winner: "p1", reason: "hero-death" }} viewer="p1" lesson={lesson(2)} next={lesson(3)} unlockedNow {...handlers()} />,
      );
      expect(screen.getByTestId(tutorialTestid.result)).toHaveTextContent(`Lesson ${arabicDigits(3)}: ${lesson(3).title} is unlocked.`);
      expect(screen.getByTestId(tutorialTestid.result)).toHaveTextContent(`Tutorial · Lesson ${arabicDigits(2)}: ${lesson(2).title}`);
      unmount();
      render(
        <TutorialResult result={{ winner: "p2", reason: "hero-death" }} viewer="p2" lesson={lesson(1)} next={lesson(2)} unlockedNow={false} {...handlers()} />,
      );
      expect(screen.getByTestId(tutorialTestid.result)).toHaveTextContent(`Next up: Lesson ${arabicDigits(2)}: ${lesson(2).title}.`);
    } finally {
      restore();
    }
  });

  it("#7060 the draw-turn line reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <TutorialResult
          result={{ winner: "p1", reason: "hero-death" }}
          viewer="p1"
          lesson={lesson(TUTORIAL_LESSONS.length)}
          next={undefined}
          unlockedNow={false}
          {...handlers()}
        />,
      );
      expect(screen.getByTestId(tutorialTestid.whatsNext)).toHaveTextContent(
        `A game still going at the end of turn ${arabicDigits(TURN_CAP_PLAYER_TURNS)} is a draw.`,
      );
    } finally {
      restore();
    }
  });

  it("the last lesson won completes the tutorial and offers a practice game instead of Next", () => {
    const on = handlers();
    const last = lesson(TUTORIAL_LESSONS.length);
    render(
      <TutorialResult result={{ winner: "p1", reason: "hero-death" }} viewer="p1" lesson={last} next={undefined} unlockedNow={false} {...on} />,
    );
    expect(screen.getByTestId(tutorialTestid.result)).toHaveAccessibleName("Tutorial complete");
    expect(screen.queryByTestId(tutorialTestid.next)).toBeNull();
    fireEvent.click(screen.getByTestId(tutorialTestid.playPractice));
    expect(on.onPlayPractice).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(tutorialTestid.back)).toBeInTheDocument();
  });

  it("the tutorial complete says what's next: the practice tiers, your own decks, and how a game is drawn", () => {
    const last = lesson(TUTORIAL_LESSONS.length);
    render(
      <TutorialResult result={{ winner: "p1", reason: "hero-death" }} viewer="p1" lesson={last} next={undefined} unlockedNow={false} {...handlers()} />,
    );
    const next = screen.getByTestId(tutorialTestid.whatsNext);
    expect(next).toHaveAccessibleName("What's next");
    const lines = [...next.querySelectorAll("li")].map((item) => item.textContent);
    expect(lines).toEqual([
      "Practice games at Easy, Medium or Hard: the AI plays the same, only its resources change.",
      "Build decks of your own under Decks.",
      `A game still going at the end of turn ${String(TURN_CAP_PLAYER_TURNS)} is a draw. Online, you can also offer a draw on your turn.`,
    ]);
  });

  it("says what's next only once the last lesson is won", () => {
    const { unmount } = render(
      <TutorialResult result={{ winner: "p1", reason: "hero-death" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...handlers()} />,
    );
    expect(screen.queryByTestId(tutorialTestid.whatsNext)).toBeNull();
    unmount();
    const last = lesson(TUTORIAL_LESSONS.length);
    render(
      <TutorialResult result={{ winner: "p2", reason: "hero-death" }} viewer="p1" lesson={last} next={undefined} unlockedNow={false} {...handlers()} />,
    );
    expect(screen.queryByTestId(tutorialTestid.whatsNext)).toBeNull();
  });

  it("a loss is Not quite, with the lesson's tip and Retry, and completes nothing", () => {
    const on = handlers();
    render(
      <TutorialResult
        result={{ winner: "p2", reason: "hero-death" }}
        viewer="p1"
        lesson={lesson(1)}
        next={lesson(2)}
        unlockedNow
        {...on}
      />,
    );
    const dialog = screen.getByTestId(tutorialTestid.result);
    expect(dialog).toHaveAttribute("data-outcome", "loss");
    expect(dialog).toHaveAccessibleName("Not quite");
    expect(dialog).toHaveTextContent(`Tip: ${lesson(1).retryTip}`);
    expect(screen.queryByTestId(tutorialTestid.next)).toBeNull();
    const retry = screen.getByTestId(tutorialTestid.retry);
    expect(retry).toHaveFocus();
    fireEvent.click(retry);
    expect(on.onRetry).toHaveBeenCalledTimes(1);
    expect(readTutorialProgress().completed).toEqual([]);
    // Only a concede is kept as a loss (R2434002).
    expect(readTutorialProgress().lost).toEqual([]);
  });

  it("R2434002 a concede is a loss and says so plainly: the lesson is not won, and this device keeps it as lost", () => {
    render(
      <TutorialResult result={{ winner: "p2", reason: "concede" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...handlers()} />,
    );
    const dialog = screen.getByTestId(tutorialTestid.result);
    expect(dialog).toHaveAttribute("data-outcome", "loss");
    expect(dialog).toHaveAccessibleName("Lesson lost");
    expect(dialog).toHaveTextContent("You conceded. That counts as a loss.");
    expect(screen.getByTestId(tutorialTestid.retry)).toHaveFocus();
    const progress = readTutorialProgress();
    expect(progress.completed).toEqual([]);
    expect(progress.lost).toEqual([lesson(1).id]);
    expect(lessonStatus(progress, lesson(2))).toBe("locked");
  });

  it("a draw is Not quite too", () => {
    render(
      <TutorialResult result={{ winner: "draw", reason: "turn-cap" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...handlers()} />,
    );
    expect(screen.getByTestId(tutorialTestid.result)).toHaveAttribute("data-outcome", "draw");
    expect(screen.getByTestId(tutorialTestid.retry)).toBeInTheDocument();
    expect(readTutorialProgress().completed).toEqual([]);
  });

  it("the result fills a missed rule's numbers", () => {
    render(
      <TutorialResult
        result={{ winner: "p1", reason: "hero-death" }}
        viewer="p1"
        lesson={lesson(1)}
        next={lesson(2)}
        unlockedNow
        missed={["play-unit"]}
        {...handlers()}
      />,
    );
    const still = screen.getByTestId(tutorialTestid.stillToFind);
    expect(still).toHaveTextContent(String(LANES.length));
    expect(still.textContent).not.toContain("{lanes}");
  });

  it("View the board and Escape close it", () => {
    const on = handlers();
    render(
      <TutorialResult result={{ winner: "p2", reason: "hero-death" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...on} />,
    );
    fireEvent.click(screen.getByTestId(tutorialTestid.viewBoard));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(on.onViewBoard).toHaveBeenCalledTimes(2);
  });
});

describe("R3221000 a lesson's result is a dialog", () => {
  it("R3221000 it draws through Dialog, and its ✕ and a click outside the panel view the board", () => {
    const on = handlers();
    render(
      <TutorialResult result={{ winner: "p2", reason: "hero-death" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...on} />,
    );
    const dialog = screen.getByTestId(tutorialTestid.result);
    expect(dialog).toHaveClass("dialog", "practice-result", "tutorial-result");
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveAttribute("data-lesson", lesson(1).id);
    expect(dialog).toHaveAccessibleDescription("Your hero has fallen this time.");
    expect(screen.getByTestId(tutorialTestid.retry)).toHaveClass("button-primary");
    expect(screen.getByTestId(tutorialTestid.back)).toHaveClass("button-secondary");

    const close = screen.getByTestId(dialogTestid.close);
    expect(close).toHaveAccessibleName("Close");
    fireEvent.click(close);
    const scrim = dialog.parentElement;
    if (scrim === null) throw new Error("no scrim");
    fireEvent.click(scrim);
    fireEvent.click(dialog);
    expect(on.onViewBoard).toHaveBeenCalledTimes(2);
    expect(on.onRetry).not.toHaveBeenCalled();
    expect(on.onBack).not.toHaveBeenCalled();
  });

  it("R3221000 Back views the board and keeps the address (amends R2127000)", async () => {
    at("/decks");
    window.history.pushState(null, "", "/practice");
    const on = handlers();
    render(
      <TutorialResult result={{ winner: "p1", reason: "hero-death" }} viewer="p1" lesson={lesson(1)} next={lesson(2)} unlockedNow {...on} />,
    );
    await pressBack();
    expect(on.onViewBoard).toHaveBeenCalledTimes(1);
    expect(on.onBack).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe("/practice");
  });
});

describe("R4742000 a lesson's result offers Main menu", () => {
  const CASES = [
    { name: "a win with a next lesson", result: { winner: "p1", reason: "hero-death" }, next: lesson(3), primary: tutorialTestid.next },
    { name: "a concede", result: { winner: "p2", reason: "concede" }, next: lesson(3), primary: tutorialTestid.retry },
    { name: "the last lesson", result: { winner: "p1", reason: "hero-death" }, next: undefined, primary: tutorialTestid.playPractice },
  ] as const;

  for (const { name, result, next, primary } of CASES) {
    it(`R4742000 a lesson's result offers Main menu last, for ${name}`, () => {
      const on = handlers();
      render(<TutorialResult result={result} viewer="p1" lesson={lesson(2)} next={next} unlockedNow={false} {...on} />);
      const row = screen.getByTestId(tutorialTestid.result).querySelector(".dialog__actions");
      if (row === null) throw new Error("no answers");
      expect(Array.from(row.querySelectorAll("button"), (button) => button.dataset.testid)).toEqual([
        primary,
        tutorialTestid.back,
        tutorialTestid.mainMenu,
      ]);
      expect(screen.getByTestId(primary)).toHaveFocus();
      const menu = screen.getByTestId(tutorialTestid.mainMenu);
      expect(menu).toHaveTextContent("Main menu");
      expect(menu).toHaveClass("button-secondary");

      fireEvent.click(menu);
      expect(on.onMenu).toHaveBeenCalledTimes(1);
      expect(on.onBack).not.toHaveBeenCalled();
      expect(on.onNext).not.toHaveBeenCalled();
      expect(on.onRetry).not.toHaveBeenCalled();
      expect(on.onPlayPractice).not.toHaveBeenCalled();
    });
  }
});
