import { describe, expect, it, vi } from "vitest";

import { engineHold, landingHold } from "./bootHold.ts";

describe("R9647000 the boot's holds", () => {
  it("R9647000 hold nothing until the boot turns them on, so every other reader runs at once", () => {
    const run = vi.fn();
    for (const hold of [engineHold, landingHold]) {
      expect(hold.held()).toBe(false);
      hold.whenReleased(run);
    }
    expect(run).toHaveBeenCalledTimes(2);
  });

  it("R9647000 a held one runs each waiter once, in order, and none it was told to forget", () => {
    const ran: string[] = [];
    engineHold.hold();
    engineHold.whenReleased(() => ran.push("first"));
    const forget = engineHold.whenReleased(() => ran.push("forgotten"));
    engineHold.whenReleased(() => ran.push(engineHold.held() ? "still held" : "last"));
    forget();
    expect(ran).toEqual([]);

    engineHold.release();
    engineHold.release();
    expect(ran).toEqual(["first", "last"]);
    expect(engineHold.held()).toBe(false);
  });
});
