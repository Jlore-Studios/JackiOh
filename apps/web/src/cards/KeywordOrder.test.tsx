// R4747000 (§6.1): every card's keyword line prints in one fixed order, and the face model sorts
// live keywords into it. These tests hold the web to the face's order: `KeywordIcons` and
// `FieldBadges` render a sorted face's words even when the view's `unit.keywords` arrive shuffled,
// with each icon's accessible name still its own keyword's words.

import type { Keyword } from "@jackioh/shared";
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { card, unit } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import FieldBadges from "../game/FieldBadges.tsx";
import { KeywordIcons } from "./MinionFace.tsx";

/** The face's sorted order for a unit that arrived as Ranged, Flying, Can't Defend. */
const faceKeywords: Keyword[] = [{ kind: "Can't Defend" }, { kind: "Flying" }, { kind: "Ranged" }];
const faceWords = ["Can't Defend", "Flying", "Ranged"];

/** The same keywords as the view lists them: shuffled arrival order. */
const unitKeywords: Keyword[] = [{ kind: "Ranged" }, { kind: "Flying" }, { kind: "Can't Defend" }];

const kindsOf = (root: ParentNode): string[] =>
  [...root.querySelectorAll(".keyword-icon")].map((mark) => mark.getAttribute("data-keyword") ?? "");
const namesOf = (root: ParentNode): (string | null)[] =>
  [...root.querySelectorAll(".keyword-icon")].map((mark) => mark.getAttribute("aria-label"));

afterEach(() => {
  cleanup();
});

describe("R4747000 the keyword marks follow the face's fixed order", () => {
  it("R4747000 KeywordIcons renders the face's order with each icon named by its own words", () => {
    render(<KeywordIcons keywords={faceKeywords} words={faceWords} join=", " armor={0} />);
    expect(kindsOf(document)).toEqual(["Can't Defend", "Flying", "Ranged"]);
    expect(namesOf(document)).toEqual(["Can't Defend", "Flying", "Ranged"]);
  });

  it("#6894 a numbered chip and the +n fold read in the reader's digits while data-n stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      const keywords: Keyword[] = [
        { kind: "Lucky", n: 12 },
        { kind: "Rush" },
        { kind: "Can't Defend" },
        { kind: "Lifesteal" },
      ];
      const { container } = render(
        <KeywordIcons keywords={keywords} words={["Lucky", "Rush", "Can't Defend", "Lifesteal"]} join=", " armor={0} />,
      );
      const lucky = container.querySelector('[data-keyword="Lucky"]');
      expect(lucky?.getAttribute("data-n")).toBe("12");
      expect(lucky?.textContent).toContain(arabicDigits(12));
      expect(container.querySelector(".cf-kw-more")?.textContent).toBe(`+${arabicDigits(2)}`);
    } finally {
      restore();
    }
  });

  it("#6896 off the board the +n fold is a plain mark, not a button (a preview is aria-hidden and has no bubble style)", () => {
    const keywords: Keyword[] = [{ kind: "Lucky", n: 1 }, { kind: "Rush" }, { kind: "Can't Defend" }, { kind: "Lifesteal" }];
    const words = ["Lucky", "Rush", "Can't Defend", "Lifesteal"];
    const { container } = render(<KeywordIcons keywords={keywords} words={words} join=", " armor={0} />);
    expect(container.querySelector("button")).toBeNull();
    expect(container.querySelector(".cf-kw-more")?.getAttribute("aria-label")).toBe("Can't Defend, Lifesteal");
    cleanup();
    const opens = render(<KeywordIcons keywords={keywords} words={words} join=", " armor={0} foldOpens />);
    expect(opens.container.querySelector("button.cf-kw-more")).not.toBeNull();
  });

  it("R4747000 FieldBadges renders the face's order over shuffled unit.keywords, still paired", () => {
    render(
      <FieldBadges
        card={card()}
        unit={unit("p1", { keywords: unitKeywords })}
        keywords={faceKeywords}
        words={faceWords}
        join=", "
        cost={{ text: "3", value: "3", tone: "base", alt: null }}
      />,
    );
    expect(kindsOf(document)).toEqual(["Can't Defend", "Flying", "Ranged"]);
    expect(namesOf(document)).toEqual(["Can't Defend", "Flying", "Ranged"]);
  });
});
