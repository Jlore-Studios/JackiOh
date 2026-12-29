// R9952003: the tavern and its fight are one motion, which holds nothing up and rests under Reduce Motion.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import { testid } from "../../game/contract.ts";
import { PASSAGE_MS } from "../config.ts";
import { bgTestid } from "../testids.ts";
import { Passage, type Whereabouts } from "./Passage.tsx";

const ends: (() => void)[] = [];
const animate = vi.fn(function (this: Element) {
  return { finished: new Promise<void>((done) => ends.push(done)) } as unknown as Animation;
});

/** Each screen with the viewer's hero and one Unit, by the names the real ones have. */
const shop = (
  <div className="bg-screen" data-testid="screen">
    <div className="bg-tavern" />
    <p className="bg-bartender__says">Evening.</p>
    <div data-testid={bgTestid.zone("units", 1)}>
      <div className="bg-card" data-testid="mine" />
    </div>
    <button className="bg-own" />
  </div>
);
const fight = (
  <main className="bg-battle" data-testid="battle">
    <div className="seat-opponent" />
    <div className="zone" data-side="opponent">
      <div className="card" data-testid="theirs" />
    </div>
    <div data-testid={testid.zone("you", "units", 1)}>
      <div className="card" />
    </div>
    <div className="seat-you">
      <button className="hero" />
    </div>
  </main>
);
const drawn = (at: Whereabouts) => <Passage at={at}>{at === "shop" ? shop : at === "other" ? <p /> : fight}</Passage>;
const picture = (): Element | null => document.querySelector(".bg-passage > *");
const go = async (view: ReturnType<typeof render>, at: Whereabouts): Promise<void> => {
  await act(async () => {
    view.rerender(drawn(at));
    await Promise.resolve();
  });
};

beforeEach(() => {
  ends.length = 0;
  animate.mockClear();
  Element.prototype.animate = animate as unknown as typeof Element.prototype.animate;
});
afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Element.prototype, "animate");
  resetFxSettingsForTests();
  vi.restoreAllMocks();
});

describe("R9952003 from the tavern to its fight and back", () => {
  it.each([
    ["shop", "fight", "bg-screen", "battle"],
    ["fight", "shop", "bg-battle", "screen"],
  ] as const)("R9952003 %s to %s: the one left is drawn over the one that comes, which is there at once", async (from, to, was, now) => {
    const view = render(drawn(from));
    await go(view, to);
    expect(picture()?.className).toBe(was);
    expect(screen.getByTestId(now)).toBeTruthy();
    const over = document.querySelector(".bg-passage");
    expect(over?.hasAttribute("inert")).toBe(true);
    expect(over?.getAttribute("aria-hidden")).toBe("true");
    // Nothing in the picture is a second card, button or board to a test or a reader.
    expect(over?.querySelector("[data-testid]")).toBeNull();
    expect(over?.textContent).toBe("");
    // The viewer's hero and Unit, on the screen that comes, each from where it stood.
    const own = to === "fight" ? [".bg-battle .hero", ".zone ~ div .card"] : [".bg-screen .bg-own", ".bg-screen .bg-card"];
    for (const part of own) expect(animate.mock.contexts).toContain(document.querySelector(part));
    await act(async () => {
      for (const end of ends) end();
      await Promise.resolve();
    });
    expect(picture()).toBeNull();
  });

  it("R9952003 a fight the host sends just after its phase still comes from the tavern, and a late one just opens", async () => {
    const clock = vi.spyOn(performance, "now").mockReturnValue(1000);
    const view = render(drawn("shop"));
    await go(view, "wait");
    expect(picture()).toBeNull();
    await go(view, "fight");
    expect(picture()?.className).toBe("bg-screen");
    await go(view, "shop");
    await go(view, "wait");
    clock.mockReturnValue(1001 + PASSAGE_MS.wait);
    animate.mockClear();
    await go(view, "fight");
    expect(animate).not.toHaveBeenCalled();
  });

  it.each(["reduced motion", "a hidden page", "another screen"])("R9952003 nothing moves under %s", async (why) => {
    if (why === "reduced motion") setFxSettings({ motion: "reduce" });
    if (why === "a hidden page") vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    const view = render(drawn("shop"));
    await go(view, why === "another screen" ? "other" : "fight");
    expect(animate).not.toHaveBeenCalled();
    expect(picture()).toBeNull();
  });
});
