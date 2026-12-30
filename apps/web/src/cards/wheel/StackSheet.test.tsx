// A Stack pile opened as a wheel (cards/wheel/StackSheet.tsx): the top with its face, each buried
// card as the view lists it (R10178000), and a Close that reports.

import { CATALOG } from "@jackioh/cards";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { INSPECT_CLOSE, INSPECT_NOTE, INSPECT_SHEET } from "../inspect/testids.ts";
import { faceModel } from "../model.ts";
import { wheelTestid } from "./CardWheel.tsx";
import StackSheet, { STACK_NOTES, stackItems, stackTestid, type BeneathCard } from "./StackSheet.tsx";

afterEach(cleanup);

function topFace() {
  const def = CATALOG["core-004"];
  if (def === undefined) throw new Error("the catalog has no core-004");
  return faceModel({ defId: "core-004", def, radiant: false });
}

function beneathFace(id: string, note?: string): BeneathCard {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`the catalog has no ${id}`);
  return { id: `i-${id}`, face: faceModel({ defId: id, def, radiant: false }), ...(note === undefined ? {} : { note }) };
}

const nameOf = (id: string): string => CATALOG[id]?.name ?? id;

describe("stackItems", () => {
  it("holds the top up over one back per buried card, naming only the top", () => {
    const items = stackItems(topFace(), "Top", 2);
    expect(items.map((item) => [item.face === null ? "back" : "face", item.note])).toEqual([
      ["face", STACK_NOTES.top],
      ["back", "Buried"],
      ["back", STACK_NOTES.bottom],
    ]);
    expect(items[0]?.name).toBe("Top");
    expect(items[1]?.name).toBe("Unknown card");
  });

  it("R10178000 shows each readable card beneath by name and a back called Unknown card for a hidden one", () => {
    const items = stackItems(topFace(), "Top", 3, [beneathFace("core-008"), null, beneathFace("core-020")]);
    expect(items.map((item) => [item.name, item.face === null ? "back" : "face", item.note])).toEqual([
      ["Top", "face", STACK_NOTES.top],
      [nameOf("core-008"), "face", STACK_NOTES.buried],
      ["Unknown card", "back", STACK_NOTES.buried],
      [nameOf("core-020"), "face", STACK_NOTES.bottom],
    ]);
    // A back opens nothing.
    expect(items.map((item) => item.inspect?.key)).toEqual([undefined, "pile-i-core-008", undefined, "pile-i-core-020"]);
  });
});

describe("StackSheet", () => {
  it("shows the pile's cards on a wheel and closes on Close", () => {
    const onClose = vi.fn();
    render(<StackSheet title="Stack pile" top={topFace()} topName="Top" buried={2} onClose={onClose} />);
    expect(screen.getByTestId(stackTestid.sheet)).toBeDefined();
    expect(screen.getByTestId(stackTestid.title)).toHaveTextContent("Stack pile");
    expect(screen.getByTestId(stackTestid.count)).toHaveTextContent("3 cards");
    expect(screen.getByTestId(wheelTestid.position)).toHaveTextContent("1 of 3");
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("#7002 a one-card pile writes its count in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(<StackSheet title="Stack pile" top={topFace()} topName="Top" buried={0} onClose={() => {}} />);
      expect(screen.getByTestId(stackTestid.count)).toHaveTextContent(`${arabicDigits(1)} card`);
      expect(screen.getByTestId(stackTestid.count)).not.toHaveTextContent("cards");
    } finally {
      restore();
    }
  });

  it("#6937 the count writes the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(<StackSheet title="Stack pile" top={topFace()} topName="Top" buried={2} onClose={() => {}} />);
      expect(screen.getByTestId(stackTestid.count)).toHaveTextContent(`${arabicDigits(3)} cards`);
      expect(screen.getByTestId(stackTestid.count)).toHaveAttribute("data-count", "3");
    } finally {
      restore();
    }
  });

  it("R10178000 draws backs when the view lists nothing beneath", () => {
    render(<StackSheet title="Stack pile" top={topFace()} topName="Top" buried={2} onClose={() => {}} />);
    expect(screen.getAllByTestId(wheelTestid.card).map((card) => card.getAttribute("data-face"))).toEqual(["face", "back", "back"]);
  });

  it("R10178000 a card beneath opens its inspect sheet, and Escape closes that before the wheel", () => {
    const onClose = vi.fn();
    const beneath = [beneathFace("core-008", "a note"), null];
    render(<StackSheet title="Stack pile" top={topFace()} topName="Top" buried={2} beneath={beneath} onClose={onClose} />);
    const wheel = screen.getByTestId(wheelTestid.wheel);
    fireEvent.keyDown(wheel, { key: "ArrowRight" });
    fireEvent.keyDown(wheel, { key: "i" });
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet).toHaveAttribute("aria-label", nameOf("core-008"));
    expect(within(sheet).getByTestId(INSPECT_NOTE)).toHaveTextContent("a note");

    // Scrolling the open sheet leaves the wheel under it where it stands.
    fireEvent.wheel(sheet, { deltaY: 100 });
    expect(screen.getByTestId(wheelTestid.position)).toHaveTextContent("2 of 3");

    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByTestId(stackTestid.sheet)).toBeInTheDocument();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);

    // The back after it opens nothing.
    fireEvent.keyDown(wheel, { key: "ArrowRight" });
    fireEvent.keyDown(wheel, { key: "i" });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });

  it("draws a back on top when the pile names nothing", () => {
    render(<StackSheet title="Stack pile" top={null} topName="Unknown card" buried={1} onClose={() => {}} />);
    const primary = screen.getAllByTestId(wheelTestid.card).find((element) => element.getAttribute("data-offset") === "0");
    expect(primary?.getAttribute("data-face")).toBe("back");
  });
});
