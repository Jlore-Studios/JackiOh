// #2267: the hand hints and their row (HandHints.tsx, handHints.ts). The shipped list holds
// the Tradable pip (#2269), the Tribute pip (#2268) and the spent Once Per Game pip (R7760000), the
// last two tested at the end; the `test-*` hints below are this file's own.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { faceModel } from "../cards/index.ts";
import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import type { FaceAnswer } from "../wire/generated/FaceAnswer.ts";
import type { FaceCall } from "../wire/generated/FaceCall.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import Hand from "./Hand.tsx";
import HandHints, { handHintsTestid } from "./HandHints.tsx";
import { HAND_HINTS, ONCE_PER_GAME_SPENT_HINT, TRIBUTE_HINT, hintsFor, type HandHint } from "./handHints.ts";
import { testid, type AnimatingMap } from "./contract.ts";

/** Every engine `face` call the suite made since the calls were last cleared, in order. */
const calls = vi.hoisted(() => [] as FaceCall[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    face: (request: FaceCall): FaceAnswer => {
      calls.push(request);
      return real.face(request);
    },
  };
});

const HERE = dirname(fileURLToPath(import.meta.url));

/** handHints.css without its comments, as the row's rules. */
function hintCss(): string {
  return readFileSync(join(HERE, "handHints.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
}

const COST: HandHint = {
  id: "test-cost",
  icon: "target",
  applies: (c) => ({ n: c.cost, label: t("Cost") }),
};

const DIMMED: HandHint = {
  id: "test-dimmed",
  icon: "cog",
  applies: () => ({ dimmed: true, label: t("Target") }),
};

const NEVER: HandHint = {
  id: "test-never",
  icon: "cog",
  applies: () => null,
};

const VIEW = baseView();

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("#2267 the hand hints and their row", () => {
  it("#2267 #2268 R7760000 the shipped list holds the Tradable, Tribute and spent Once Per Game pips, so a plain card wears no hint", () => {
    expect(HAND_HINTS.map((hint) => hint.id)).toEqual(["tradable", "tribute", "oncePerGameSpent"]);
    const { container } = render(<HandHints card={card()} view={VIEW} />);
    expect(container.firstChild).toBeNull();
  });

  it("#2267 a hint that returns null draws nothing, and a card with no hints has no row element", () => {
    const c = card();
    expect(hintsFor(c, VIEW, faceModel({ defId: c.defId, def: undefined, radiant: false }), [NEVER])).toEqual([]);
    const { container } = render(<HandHints card={c} view={VIEW} hints={[NEVER]} />);
    expect(container.firstChild).toBeNull();
    expect(screen.queryByTestId(handHintsTestid(c.instanceId))).toBeNull();
  });

  it("#2267 two hints draw two pips in the list's order", () => {
    const c = card();
    const { container } = render(<HandHints card={c} view={VIEW} hints={[COST, NEVER, DIMMED]} />);
    const pips = container.querySelectorAll(".hand-hint");
    expect(pips).toHaveLength(2);
    expect([...pips].map((pip) => pip.getAttribute("data-hint"))).toEqual(["test-cost", "test-dimmed"]);

    cleanup();
    const rerendered = render(<HandHints card={c} view={VIEW} hints={[DIMMED, COST]} />);
    const swapped = rerendered.container.querySelectorAll(".hand-hint");
    expect([...swapped].map((pip) => pip.getAttribute("data-hint"))).toEqual(["test-dimmed", "test-cost"]);
  });

  it("#6894 a pip's number reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const { container } = render(<HandHints card={card({ cost: 3 })} view={VIEW} hints={[COST, DIMMED]} />);
      expect(container.querySelector('[data-hint="test-cost"] .hand-hint-n')).toHaveTextContent(arabicDigits(3));
    } finally {
      restore();
    }
  });

  it("#2267 n is printed when given, and a hint without one prints no number", () => {
    const c = card({ cost: 3 });
    const { container } = render(<HandHints card={c} view={VIEW} hints={[COST, DIMMED]} />);
    expect(container.querySelector('[data-hint="test-cost"] .hand-hint-n')).toHaveTextContent("3");
    expect(container.querySelector('[data-hint="test-dimmed"] .hand-hint-n')).toBeNull();
  });

  it("#2267 dimmed: true sets data-dimmed, and a plain pip has none", () => {
    const { container } = render(<HandHints card={card()} view={VIEW} hints={[COST, DIMMED]} />);
    expect(container.querySelector('[data-hint="test-dimmed"]')).toHaveAttribute("data-dimmed", "true");
    expect(container.querySelector('[data-hint="test-cost"]')).not.toHaveAttribute("data-dimmed");
  });

  it("#2267 each pip's accessible label goes through t() in the reader's language", async () => {
    render(<HandHints card={card()} view={VIEW} hints={[COST, DIMMED]} />);
    expect(screen.getByRole("img", { name: "Cost" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Cost" })).toHaveAttribute("title", "Cost");
    expect(screen.getByRole("img", { name: "Target" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Target" })).toHaveAttribute("title", "Target");

    cleanup();
    await setLocale("zh-CN");
    render(<HandHints card={card()} view={VIEW} hints={[COST, DIMMED]} />);
    expect(screen.getByRole("img", { name: "费用" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "费用" })).toHaveAttribute("title", "费用");
    expect(screen.getByRole("img", { name: "目标" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "目标" })).toHaveAttribute("title", "目标");
  });

  it("#2269 #2574 a hand card whose view has tradable: true gets the pip; one without does not", () => {
    const tradable = card({ tradable: true });
    const { container } = render(<HandHints card={tradable} view={VIEW} />);
    const pips = container.querySelectorAll(".hand-hint");
    expect(pips).toHaveLength(1);
    const pip = container.querySelector('[data-hint="tradable"]');
    expect(pip).not.toBeNull();
    expect(pip?.querySelector(".hand-hint-n")).toBeNull();
    expect(pip).not.toHaveAttribute("data-dimmed");
    expect(screen.getByRole("img", { name: "Tradable" })).toBe(pip);
    expect(pip).toHaveAttribute("title", "Tradable");

    cleanup();
    const { container: bare } = render(<HandHints card={card()} view={VIEW} />);
    expect(bare.firstChild).toBeNull();
  });

  it("#2269 a Tradable card by its printed keywords gets the pip, dimmed once the turn's Trade is spent", async () => {
    const tradable = card({ defId: "meditative-053", cost: 1, tradable: true });
    const live = render(withCatalog(<HandHints card={tradable} view={baseView({ trades: { cost: 0, left: 1 } })} />));
    const pip = live.container.querySelector('[data-hint="tradable"]');
    expect(pip).not.toBeNull();
    expect(pip).not.toHaveAttribute("data-dimmed");
    expect(screen.getByRole("img", { name: "Tradable" })).toBe(pip);
    expect(pip).toHaveAttribute("title", "Tradable");

    cleanup();
    render(withCatalog(<HandHints card={tradable} view={baseView({ trades: { cost: 0, left: 0 } })} />));
    const spent = screen.getByRole("img", { name: "No Trades left this turn" });
    expect(spent).toHaveAttribute("data-hint", "tradable");
    expect(spent).toHaveAttribute("data-dimmed", "true");
    expect(spent).toHaveAttribute("title", "No Trades left this turn");

    cleanup();
    await setLocale("zh-CN");
    render(withCatalog(<HandHints card={tradable} view={baseView({ trades: { cost: 0, left: 0 } })} />));
    const zh = screen.getByRole("img", { name: "本回合没有剩余交易次数" });
    expect(zh).toHaveAttribute("data-hint", "tradable");
    expect(zh).toHaveAttribute("data-dimmed", "true");
    expect(zh).toHaveAttribute("title", "本回合没有剩余交易次数");

    cleanup();
    await setLocale("zh-CN");
    render(withCatalog(<HandHints card={tradable} view={baseView({ trades: { cost: 0, left: 1 } })} />));
    expect(screen.getByRole("img", { name: "可交易" })).toHaveAttribute("data-hint", "tradable");
    expect(screen.getByRole("img", { name: "可交易" })).toHaveAttribute("title", "可交易");
  });

  it("R2574000 the Tradable pip reads card.tradable instead of printed keywords", async () => {
    // Card with tradable: true and no Tradable keyword (core-005 is a plain card) shows the pip.
    const auraLent = card({ defId: "core-005", cost: 1, tradable: true });
    const live = render(withCatalog(<HandHints card={auraLent} view={baseView({ trades: { cost: 0, left: 1 } })} />));
    const pip = live.container.querySelector('[data-hint="tradable"]');
    expect(pip).not.toBeNull();
    expect(pip).not.toHaveAttribute("data-dimmed");
    expect(screen.getByRole("img", { name: "Tradable" })).toBe(pip);
    expect(pip).toHaveAttribute("title", "Tradable");

    // Card with printed Tradable keyword but no card.tradable flag shows no pip.
    cleanup();
    const withoutFlag = card({ defId: "meditative-053", cost: 1 });
    const { container: bare } = render(withCatalog(<HandHints card={withoutFlag} view={baseView({ trades: { cost: 0, left: 1 } })} />));
    expect(bare.querySelector('[data-hint="tradable"]')).toBeNull();

    // Dims when trades.left === 0.
    cleanup();
    render(withCatalog(<HandHints card={auraLent} view={baseView({ trades: { cost: 0, left: 0 } })} />));
    const spent = screen.getByRole("img", { name: "No Trades left this turn" });
    expect(spent).toHaveAttribute("data-hint", "tradable");
    expect(spent).toHaveAttribute("data-dimmed", "true");
    expect(spent).toHaveAttribute("title", "No Trades left this turn");

    // Localizes when dimmed in zh-CN.
    cleanup();
    await setLocale("zh-CN");
    render(withCatalog(<HandHints card={auraLent} view={baseView({ trades: { cost: 0, left: 0 } })} />));
    const zh = screen.getByRole("img", { name: "本回合没有剩余交易次数" });
    expect(zh).toHaveAttribute("data-hint", "tradable");
    expect(zh).toHaveAttribute("data-dimmed", "true");
    expect(zh).toHaveAttribute("title", "本回合没有剩余交易次数");
  });

  it("#2267 handHints.css: the row takes no pointer event, sits top-left, and has no glow or motion", () => {
    const css = hintCss();
    expect(css).toMatch(/\.hand-hints \{[^}]*pointer-events: none;/);
    expect(css).toMatch(/\.hand-hints \{[^}]*top: 19%;/);
    expect(css).toMatch(/\.hand-hints \{[^}]*left: 4%;/);
    expect(css).toMatch(/\.hand-hint\[data-dimmed="true"\] \{[^}]*opacity: 0\.5;[^}]*filter: grayscale\(1\);/);
    expect(css).toMatch(/\.fx-hold-card \.hand-hints \{[^}]*display: none;/);
    expect(css).not.toMatch(/box-shadow|animation|transition/);
  });

  it("#4683 every rendered hand-hint pip carries its screen-reader label as hover text (title), including dimmed state", () => {
    const c = card({ tribute: 2, tradable: true });
    const { container } = render(
      withCatalog(<HandHints card={c} view={baseView({ trades: { cost: 0, left: 0 } })} hints={[COST, DIMMED, TRIBUTE_HINT]} />),
    );
    const pips = container.querySelectorAll(".hand-hint");
    expect(pips.length).toBeGreaterThan(0);
    for (const pip of pips) {
      const label = pip.getAttribute("aria-label");
      expect(label).toBeTruthy();
      expect(pip).toHaveAttribute("title", label);
    }
  });
});

describe("#2267 Hand.tsx draws the row on the viewer's own hand cards only", () => {
  it("#2267 each of the viewer's own hand cards wears the row inside its card", () => {
    const a = card({ instanceId: "hint-a" });
    const b = card({ instanceId: "hint-b" });
    render(<Hand side="you" view={VIEW} hand={[a, b]} hints={[COST]} />);
    for (const id of ["hint-a", "hint-b"] as const) {
      expect(within(screen.getByTestId(testid.handCard(id))).getByTestId(handHintsTestid(id))).toBeInTheDocument();
    }
  });

  it("#2267 the viewer's hand draws no row without a view, with the shipped list, or when no hint applies", () => {
    const first = render(<Hand side="you" hand={[card({ instanceId: "nv" })]} hints={[COST]} />);
    expect(first.container.querySelector(".hand-hints")).toBeNull();

    cleanup();
    const second = render(<Hand side="you" view={VIEW} hand={[card({ instanceId: "sl" })]} />);
    expect(second.container.querySelector(".hand-hints")).toBeNull();

    cleanup();
    const third = render(<Hand side="you" view={VIEW} hand={[card({ instanceId: "na" })]} hints={[NEVER]} />);
    expect(third.container.querySelector(".hand-hints")).toBeNull();
  });

  it("R434 #2267 neither the opponent's backs nor their hand revealed at the game's end wear a row", () => {
    const backs = render(<Hand side="opponent" view={VIEW} hand={{ count: 3 }} hints={[COST]} />);
    expect(backs.container.querySelector(".hand-hints")).toBeNull();

    cleanup();
    const revealed = render(
      <Hand side="opponent" view={VIEW} hand={[card({ instanceId: "r0" }), card({ instanceId: "r1" })]} hints={[COST]} />,
    );
    expect(screen.getByTestId("hand-opponent")).toHaveAttribute("data-revealed", "true");
    expect(revealed.container.querySelector(".hand-hints")).toBeNull();
  });

  it("#2267 a click on a hint row still lifts the card and reports its hand click", () => {
    const onClick = vi.fn();
    render(
      <Hand
        side="you"
        view={VIEW}
        hand={[card({ instanceId: "h1" })]}
        hints={[COST]}
        highlight={{ legal: new Set([testid.handCard("h1")]), selected: new Set() }}
        onClick={onClick}
      />,
    );
    fireEvent.click(screen.getByTestId(handHintsTestid("h1")).querySelector(".hand-hint") as Element);
    expect(screen.getByTestId(testid.handCard("h1")).closest(".hand-slot")).toHaveAttribute("data-lifted", "true");
    expect(onClick).toHaveBeenCalledWith({ on: "hand", instanceId: "h1" });
  });
});

describe("#8624 the hint row reuses its card's face", () => {
  it("#8624 a full hand crosses the face model once per hinted card, and a queue step crosses nothing again", () => {
    const hand = [card({ instanceId: "x-a", tribute: 1 }), card({ instanceId: "x-b", tribute: 2 }), card({ instanceId: "x-c", tradable: true })];
    calls.length = 0;
    const rendered = render(<Hand side="you" view={VIEW} hand={hand} />);
    const first = calls
      .filter((request) => request.call === "live")
      .map((request) => request.card.instanceId);
    for (const c of hand) expect(first.filter((id) => id === c.instanceId)).toHaveLength(1);
    // The pips still draw exactly as before.
    expect(rendered.container.querySelectorAll('[data-hint="tribute"]')).toHaveLength(2);
    expect(rendered.container.querySelectorAll('[data-hint="tradable"]')).toHaveLength(1);

    // A queue step whose keys name no card of the hand draws no card again: no new crossings,
    // and the pips stay put.
    calls.length = 0;
    rendered.rerender(<Hand side="you" view={VIEW} hand={hand} animating={new Map([["card-elsewhere", "damage"]]) as AnimatingMap} />);
    expect(calls).toHaveLength(0);
    expect(rendered.container.querySelectorAll('[data-hint="tribute"]')).toHaveLength(2);
    expect(rendered.container.querySelectorAll('[data-hint="tradable"]')).toHaveLength(1);
  });

  it("#8624 a face-reading custom hint gets the card's face through the Hand path", () => {
    const FACE_HINT: HandHint = {
      id: "test-face",
      icon: "target",
      applies: (_card, _view, face) => ({ label: face.name }),
    };
    const expected = CATALOG["core-001"]?.name ?? "core-001";
    render(withCatalog(<Hand side="you" view={VIEW} hand={[card({ instanceId: "fh", defId: "core-001" })]} hints={[FACE_HINT]} />));
    const row = screen.getByTestId(handHintsTestid("fh"));
    expect(within(row).getByRole("img", { name: expected })).toHaveAttribute("data-hint", "test-face");
  });
});

describe("R2268000 the Tribute hint reads the engine's number", () => {
  it("R2268000 a hand card whose view has tribute: 2 wears the Tribute pip showing 2", () => {
    const c = card({ tribute: 2 });
    const face = faceModel({ defId: c.defId, def: undefined, radiant: false });
    expect(hintsFor(c, VIEW, face).map(({ hint, shown }) => [hint.id, shown.n])).toEqual([["tribute", 2]]);
    const { container } = render(<HandHints card={c} view={VIEW} />);
    expect(container.querySelector('[data-hint="tribute"] .hand-hint-n')).toHaveTextContent("2");
    expect(container.querySelector('[data-hint="tribute"] img.cf-icon--altar')).not.toBeNull();
    expect(screen.getByRole("img", { name: "Tribute" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Tribute" })).toHaveAttribute("title", "Tribute");
  });

  it("R2268000 a hand card whose view has no tribute wears no Tribute pip", () => {
    const c = card();
    expect(TRIBUTE_HINT.applies(c, VIEW, faceModel({ defId: c.defId, def: undefined, radiant: false }))).toBeNull();
    const { container } = render(<HandHints card={c} view={VIEW} />);
    expect(container.querySelector('[data-hint="tribute"]')).toBeNull();
  });

  it("R2268000 the viewer's own hand card wears it with the shipped list", () => {
    render(<Hand side="you" view={VIEW} hand={[card({ instanceId: "tr", tribute: 1 })]} />);
    const pip = screen.getByTestId(testid.handCard("tr")).querySelector('[data-hint="tribute"] .hand-hint-n');
    expect(pip).toHaveTextContent("1");
  });
});

describe("R7760000 the spent Once Per Game hint reads the engine's flag", () => {
  it("R7760000 a hand card whose view has oncePerGameSpent: true wears the dimmed Once Per Game pip", async () => {
    const c = card({ oncePerGameSpent: true });
    const face = faceModel({ defId: c.defId, def: undefined, radiant: false });
    expect(hintsFor(c, VIEW, face).map(({ hint, shown }) => [hint.id, shown.dimmed])).toEqual([["oncePerGameSpent", true]]);
    const { container } = render(<HandHints card={c} view={VIEW} />);
    expect(container.querySelector('[data-hint="oncePerGameSpent"]')).toHaveAttribute("data-dimmed", "true");
    expect(container.querySelector('[data-hint="oncePerGameSpent"] img.cf-icon--once')).not.toBeNull();
    expect(screen.getByRole("img", { name: "Once Per Game: spent" })).toBeInTheDocument();

    cleanup();
    await setLocale("zh-CN");
    render(<HandHints card={c} view={VIEW} />);
    expect(screen.getByRole("img", { name: "每局一次：已用过" })).toBeInTheDocument();
  });

  it("R7760000 a hand card whose view has no oncePerGameSpent wears no Once Per Game pip", () => {
    const c = card();
    expect(ONCE_PER_GAME_SPENT_HINT.applies(c, VIEW, faceModel({ defId: c.defId, def: undefined, radiant: false }))).toBeNull();
    const { container } = render(<HandHints card={c} view={VIEW} />);
    expect(container.querySelector('[data-hint="oncePerGameSpent"]')).toBeNull();
  });
});

describe("#6988 a hint pip opens its label on a tap", () => {
  it("#6988 a hint pip opens its label and takes no tab stop, and its click still reaches the card", () => {
    const onClick = vi.fn();
    const c = card({ cost: 3 });
    const { container } = render(
      <div onClick={onClick}>
        <HandHints card={c} view={VIEW} hints={[COST, DIMMED]} />
      </div>,
    );
    const pip = container.querySelector<HTMLElement>('[data-hint="test-cost"]');
    expect(pip).not.toBeNull();
    expect(pip).not.toHaveAttribute("tabindex");
    const label = pip?.getAttribute("title") ?? "";
    expect(label).not.toBe("");
    fireEvent.click(pip as HTMLElement);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent(label);
    expect(onClick).toHaveBeenCalledTimes(1);
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("#6988 only the pip takes pointer events: the row still passes a press to its card", () => {
    const css = hintCss();
    expect(css).toMatch(/\.hand-hints \{[^}]*pointer-events: none;/);
    expect(css).toMatch(/\.hand-hint \{[^}]*pointer-events: auto;/);
    // A card mid-animation or hidden by a burst stays unclickable, pips included.
    expect(css).toMatch(/:is\(\[data-animating\], \[data-fx-concealed\], \.fx-layer\) \.hand-hint \{[^}]*pointer-events: none;/);
  });
});
