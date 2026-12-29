// #6988: a badge only a hover `title` explained opens its words on a tap, in the bubble ModifierBadge's
// placement lays on the page, and a tap anywhere else closes it. The badge takes no tab stop.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { BADGE_BUBBLE_TESTID, BadgeBubble } from "./badgeBubble.tsx";

const HERE = dirname(fileURLToPath(import.meta.url));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function rectAt(top: number, left = 100): DOMRect {
  return { top, bottom: top + 20, left, right: left + 20, width: 20, height: 20, x: left, y: top, toJSON: () => ({}) };
}

function renderBadge(onParentClick = vi.fn()): { badge: HTMLElement; onParentClick: ReturnType<typeof vi.fn> } {
  render(
    <div onClick={onParentClick} data-testid="parent">
      <BadgeBubble note="No action left this turn" title="No action left this turn" className="spent-badge" data-testid="badge">
        Zz
      </BadgeBubble>
    </div>,
  );
  return { badge: screen.getByTestId("badge"), onParentClick };
}

describe("#6988 BadgeBubble", () => {
  it("#6988 tap opens the bubble with the hover text, and a tap elsewhere closes it", () => {
    const { badge, onParentClick } = renderBadge();
    expect(badge).toHaveAttribute("title", "No action left this turn");
    expect(badge).not.toHaveAttribute("tabindex");
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(badge);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble).toHaveTextContent("No action left this turn");
    expect(bubble.parentElement).toBe(document.body);
    expect(badge).toHaveAttribute("data-open", "true");
    // The tap still reaches the card it sits on: its press path is unchanged.
    expect(onParentClick).toHaveBeenCalledTimes(1);

    // A press on the bubble itself keeps it open; a press elsewhere closes it.
    fireEvent.pointerDown(bubble);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toBeInTheDocument();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("#8623 a click on the bubble is not stopped: it reaches what sits beneath, as the badge's own tap does", () => {
    const { badge, onParentClick } = renderBadge();
    fireEvent.click(badge);
    onParentClick.mockClear();
    fireEvent.click(screen.getByTestId(BADGE_BUBBLE_TESTID));
    expect(onParentClick).toHaveBeenCalledTimes(1);
  });

  it("#8623 a scroll inside the bubble keeps it open", () => {
    const { badge } = renderBadge();
    fireEvent.click(badge);
    fireEvent.scroll(screen.getByTestId(BADGE_BUBBLE_TESTID));
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toBeInTheDocument();
  });

  it("#6988 a second tap on the badge, a resize and a scroll close it", () => {
    const { badge } = renderBadge();
    fireEvent.click(badge);
    fireEvent.click(badge);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(badge);
    fireEvent(window, new Event("resize"));
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    fireEvent.click(badge);
    fireEvent.scroll(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("#6988 the bubble opens below a badge in the top half and above one in the bottom half, 16px from the edges", () => {
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 800);
    try {
      const { badge } = renderBadge();
      vi.spyOn(badge, "getBoundingClientRect").mockReturnValue(rectAt(100, 2));
      fireEvent.click(badge);
      let bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      expect(bubble.style.top).toBe("126px");
      expect(bubble.style.left).toBe("16px");
      expect(bubble.style.maxWidth).toBe("320px");
      expect(bubble.style.maxHeight).toBe("658px");
      fireEvent.click(badge);

      vi.spyOn(badge, "getBoundingClientRect").mockReturnValue(rectAt(700, 380));
      fireEvent.click(badge);
      bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      expect(bubble.style.bottom).toBe("106px");
      expect(bubble.style.left).toBe("54px");
      expect(bubble.style.maxHeight).toBe("678px");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("#10108 a tall bubble fits the room on its side with maxHeight at a phone's size", () => {
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 844);
    try {
      const tall = "Seat effect. ".repeat(200);
      render(
        <BadgeBubble note={tall} title={tall} data-testid="tall-badge">
          Tb
        </BadgeBubble>,
      );
      const badge = screen.getByTestId("tall-badge");

      // A badge near the top opens below, capped at the room down to the 16px gutter.
      vi.spyOn(badge, "getBoundingClientRect").mockReturnValue(rectAt(20));
      fireEvent.click(badge);
      let bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      expect(bubble.style.top).toBe("46px");
      expect(bubble.style.maxHeight).toBe("782px");
      // The placed top plus the cap ends at the gutter, never past the viewport edge.
      expect(parseFloat(bubble.style.top) + parseFloat(bubble.style.maxHeight)).toBe(844 - 16);
      fireEvent.click(badge);

      // A badge near the bottom opens above, capped at the room up to the gutter.
      vi.spyOn(badge, "getBoundingClientRect").mockReturnValue(rectAt(800));
      fireEvent.click(badge);
      bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      expect(bubble.style.bottom).toBe("50px");
      expect(bubble.style.maxHeight).toBe("778px");
      expect(parseFloat(bubble.style.bottom) + parseFloat(bubble.style.maxHeight)).toBe(844 - 16);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("#7900 badgeBubble imports its own bubble stylesheet", () => {
    // board.css loads only with the board's route chunks, so a menu screen (leaderboard, account,
    // stats, together, daily, inbox, UsernamePrompt) would leave the body-portalled bubble
    // unstyled: the sheet must ride the bubble module itself. jsdom stubs CSS imports, so this is
    // proved here at source level, the static-pages.test.ts import-assertion pattern.
    expect(readFileSync(join(HERE, "badgeBubble.tsx"), "utf8")).toMatch(/^import "\.\/badgeBubble\.css";$/mu);
  });

  it("#7900 the bubble sheet styles .modifier-full as a fixed page bubble", () => {
    // jsdom lays nothing out, so the five load-bearing declarations the inline left/top style
    // needs are proved here as text: without position: fixed the placement style does nothing,
    // and without the rest the bubble is plain inline text after the app root. #10108 adds the
    // scroll half: the inline maxHeight caps each opening at its side's room, and overflow-y
    // makes the cap scroll instead of spill.
    const strip = (text: string): string => text.replace(/\/\*[\s\S]*?\*\//g, "");
    const css = strip(readFileSync(join(HERE, "badgeBubble.css"), "utf8"));
    const bodies = [...css.matchAll(/\.modifier-full\s*\{([^}]*)\}/g)].map((match) => match[1] ?? "");
    expect(bodies).toHaveLength(1);
    const body = bodies[0] ?? "";
    expect(body).toMatch(/position:\s*fixed/);
    expect(body).toMatch(/z-index:\s*var\(--z-drag\)/);
    expect(body).toMatch(/padding:/);
    expect(body).toMatch(/border:/);
    expect(body).toMatch(/background:/);
    expect(body).toMatch(/overflow-y:\s*auto/);
    // board.css's copy is gone (#10108): one source of the rule across the two sheets.
    const board = strip(readFileSync(join(HERE, "board.css"), "utf8"));
    expect([...board.matchAll(/\.modifier-full\s*\{/g)]).toHaveLength(0);
  });

  it("#10108 the hero tray list's entries never shrink, so a capped list scrolls", () => {
    // jsdom lays nothing out, so this is proved as text: the list is a flex column, and its
    // `.modifier-badge` entries hide their overflow, so without `flex: none` they are squashed
    // to fit the cap and the list never scrolls.
    const board = readFileSync(join(HERE, "board.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const entries = [...board.matchAll(/\.hero-tray-list\s*>\s*\*\s*\{([^}]*)\}/g)].map((match) => match[1] ?? "");
    expect(entries).toHaveLength(1);
    expect(entries[0]).toMatch(/flex:\s*none/);
  });

  it("#6988 only one bubble is open: tapping a second badge closes the first", () => {
    render(
      <>
        <BadgeBubble note="One" data-testid="one">1</BadgeBubble>
        <BadgeBubble note="Two" data-testid="two">2</BadgeBubble>
      </>,
    );
    fireEvent.pointerDown(screen.getByTestId("one"));
    fireEvent.click(screen.getByTestId("one"));
    fireEvent.pointerDown(screen.getByTestId("two"));
    fireEvent.click(screen.getByTestId("two"));
    expect(screen.getAllByTestId(BADGE_BUBBLE_TESTID)).toHaveLength(1);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Two");
  });
});
