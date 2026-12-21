import { afterEach, describe, expect, it, vi } from "vitest";

import { stackUnder } from "./hitStack.ts";

afterEach(() => {
  Reflect.deleteProperty(document, "elementsFromPoint");
});

function stub(impl: (x: number, y: number) => Element[]): ReturnType<typeof vi.fn> {
  const spy = vi.fn(impl);
  Object.defineProperty(document, "elementsFromPoint", { configurable: true, value: spy });
  return spy;
}

describe("stackUnder", () => {
  it("hit-tests the event's point, topmost first", () => {
    const spy = stub(() => [document.body, document.documentElement]);
    const stack = stackUnder(new MouseEvent("pointermove", { clientX: 3, clientY: 4 }));
    expect(spy).toHaveBeenCalledWith(3, 4);
    expect(stack).toEqual([document.body, document.documentElement]);
  });

  it("answers an empty stack when the hit test throws", () => {
    stub(() => {
      throw new TypeError("no hit test");
    });
    expect(stackUnder(new MouseEvent("pointermove"))).toEqual([]);
  });

  it("hit-tests once per event and again for a new one", () => {
    const spy = stub(() => [document.body]);
    const event = new MouseEvent("pointerup", { clientX: 1, clientY: 2 });
    const first = stackUnder(event);
    expect(stackUnder(event)).toBe(first);
    expect(spy).toHaveBeenCalledTimes(1);
    stackUnder(new MouseEvent("pointerup", { clientX: 1, clientY: 2 }));
    expect(spy).toHaveBeenCalledTimes(2);
  });

  it("keeps the empty stack of a throwing hit test for the event", () => {
    const spy = stub(() => {
      throw new TypeError("no hit test");
    });
    const event = new MouseEvent("pointermove");
    const first = stackUnder(event);
    expect(stackUnder(event)).toBe(first);
    expect(spy).toHaveBeenCalledTimes(1);
  });
});
