// `auth/Username.tsx`: every screen draws a player's name through it (R1436), isolated so a name
// written right to left never reorders the text around it, nor its own `#n`.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { BADGE_BUBBLE_TESTID } from "../game/badgeBubble.tsx";
import Username, { splitHandle, splitUsername } from "./Username.tsx";

afterEach(() => {
  cleanup();
});

describe("R1436 a username on screen", () => {
  it("R1436 an Arabic name sits in a left-to-right <bdi>, its base in a dir=auto <bdi> and its tag apart", () => {
    const { container } = render(
      <p>
        Max is taken, so you'd be <Username name="محمد#2" />
      </p>,
    );
    const outer = container.querySelector("p bdi.username");
    expect(outer).not.toBeNull();
    expect(outer).toHaveAttribute("dir", "ltr");
    expect(outer).toHaveAttribute("title", "محمد#2");

    const base = outer?.querySelector(":scope > bdi");
    expect(base).toHaveAttribute("dir", "auto");
    expect(base?.textContent, "the base alone, without its tag").toBe("محمد");

    const tag = outer?.querySelector(":scope > .username__tag");
    expect(tag?.tagName).toBe("SPAN");
    expect(tag?.textContent).toBe("#2");
    expect(base?.contains(tag ?? null), "the tag is outside the base's own direction").toBe(false);
    expect(outer?.textContent).toBe("محمد#2");
  });

  it("R1436 a Hebrew name is isolated the same way", () => {
    const { container } = render(<Username name="שרה#14" />);
    const outer = container.querySelector("bdi.username");
    expect(outer).toHaveAttribute("dir", "ltr");
    expect(outer?.querySelector(":scope > bdi")?.textContent).toBe("שרה");
    expect(outer?.querySelector(".username__tag")?.textContent).toBe("#14");
  });

  it("R1436 a name with no tag renders no tag element, and carries its whole self on the title", () => {
    const { container } = render(<Username name="Max" />);
    const outer = container.querySelector("bdi.username");
    expect(outer).toHaveAttribute("title", "Max");
    expect(outer?.querySelector(".username__tag")).toBeNull();
    expect(outer?.textContent).toBe("Max");
  });

  it("R10222006 a display name and its handle sit apart, and the title holds both", () => {
    const { container } = render(<Username name="محمد علي @mo_2" />);
    const outer = container.querySelector("bdi.username");
    expect(outer).toHaveAttribute("title", "محمد علي @mo_2");
    expect(outer?.querySelector(":scope > .username__base")?.textContent).toBe("محمد علي");
    expect(outer?.querySelector(":scope > .username__handle")?.textContent).toBe(" @mo_2");
    expect(outer?.querySelector(".username__tag")).toBeNull();
    expect(splitHandle("Max#3")).toEqual({ shown: "Max#3", handle: null });
  });

  it("R1436 a row from a server that sends no username shows no name rather than failing", () => {
    const { container } = render(
      <p>
        #1 <Username name={undefined} />
      </p>,
    );
    expect(container.querySelector("bdi")).toBeNull();
    expect(container.textContent).toBe("#1 ");
  });

  it("R1436 only digits after the last # are a tag", () => {
    expect(splitUsername("Max#3")).toEqual({ base: "Max", tag: "3" });
    expect(splitUsername("Player#120")).toEqual({ base: "Player", tag: "120" });
    expect(splitUsername("Max")).toEqual({ base: "Max", tag: null });
    expect(splitUsername("#3")).toEqual({ base: "#3", tag: null });
    expect(splitUsername("Max#")).toEqual({ base: "Max#", tag: null });
    expect(splitUsername("Max#x1")).toEqual({ base: "Max#x1", tag: null });
  });

  it("R1436 the visible name still truncates with ellipsis and keeps title", () => {
    const name = "ANameFarTooLongToFitInNineteenEm#7";
    const { container } = render(<Username name={name} />);
    const outer = container.querySelector("bdi.username");
    expect(outer).not.toBeNull();
    // The ellipsis CSS keys off these classes, so they stay as they were.
    expect(outer).toHaveAttribute("title", name);
    expect(outer?.querySelector(":scope > bdi")).toHaveClass("username__base");
    expect(outer?.querySelector(":scope > .username__tag")?.textContent).toBe("#7");
    expect(outer?.textContent).toBe(name);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("R1436 a tap on a cut name opens a bubble holding the full name, and the tap reaches the host", () => {
    const name = "ANameFarTooLongToFitInNineteenEm#7";
    const onHostClick = vi.fn();
    render(
      <div onClick={onHostClick}>
        <Username name={name} />
      </div>,
    );
    const shown = screen.getByTitle(name);
    expect(shown.closest("[data-tap-note]")).not.toHaveAttribute("tabindex");
    fireEvent.click(shown);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble.textContent).toBe(shown.getAttribute("title"));
    expect(bubble).toHaveTextContent(name);
    expect(bubble.parentElement).toBe(document.body);
    // The tap explains and then goes on to the row, link or panel the name sits in.
    expect(onHostClick).toHaveBeenCalledTimes(1);
  });

  it("R1436 a tap elsewhere, a resize or a scroll closes the username bubble", () => {
    const name = "ANameFarTooLongToFitInNineteenEm#7";
    render(<Username name={name} />);
    const shown = screen.getByTitle(name);
    fireEvent.click(shown);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toBeInTheDocument();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(shown);
    fireEvent(window, new Event("resize"));
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(shown);
    fireEvent.scroll(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });
});
