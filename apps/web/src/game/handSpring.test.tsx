// #3347: the hand's fan springs where it reflows: FLIP deltas, and the hook's use of them.
// #8397: a render that keeps the hand's cards reads no place.
// #8546: a spring still in flight past its own end is ended on a timer, which runs with no frame drawn.
// #8662: the hand wears HAND_SPRINGING_MARK while a card of it is away from its place, and board.css clips its sides under it.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, render } from "@testing-library/react";
import { useRef, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { rulePairs } from "../test/cssSheet.ts";
import { HAND_SPRING_GRACE_MS, HAND_SPRING_MIN_PX } from "./config.ts";
import { HAND_SPRINGING_MARK, flipDeltas, useHandSpring } from "./handSpring.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

const places = (entries: readonly [string, number][]): Map<string, number> => new Map(entries);

describe("#3347 flipDeltas", () => {
  it("#3347 signs before − after: a card that moved right starts that far to the left of its new place", () => {
    const deltas = flipDeltas(places([["a", 10], ["b", 100]]), places([["a", 40], ["b", 70]]), HAND_SPRING_MIN_PX);
    expect(deltas.get("a")).toBe(-30);
    expect(deltas.get("b")).toBe(30);
  });

  it("#3347 ignores a move under HAND_SPRING_MIN_PX, and keeps one of exactly that size", () => {
    const deltas = flipDeltas(
      places([["a", 10], ["b", 10]]),
      places([["a", 10 + HAND_SPRING_MIN_PX - 0.5], ["b", 10 + HAND_SPRING_MIN_PX]]),
      HAND_SPRING_MIN_PX,
    );
    expect([...deltas.keys()]).toEqual(["b"]);
  });

  it("#3347 ignores a key that is new or gone", () => {
    const deltas = flipDeltas(places([["gone", 0], ["kept", 0]]), places([["kept", 50], ["new", 80]]), HAND_SPRING_MIN_PX);
    expect([...deltas.keys()]).toEqual(["kept"]);
  });
});

describe("#3347 useHandSpring", () => {
  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(HTMLElement.prototype, "offsetLeft");
  });

  function Fan({ ids }: { ids: string[] }): ReactElement {
    const ref = useRef<HTMLDivElement>(null);
    useHandSpring(ref, ids);
    return (
      <div ref={ref} data-testid="fan">
        {ids.map((id) => (
          <div key={id} className="hand-slot" data-slot={id} />
        ))}
      </div>
    );
  }

  /** jsdom lays nothing out: a slot's `offsetLeft` is its place in the row times 100. */
  function layout(): void {
    Object.defineProperty(HTMLElement.prototype, "offsetLeft", {
      configurable: true,
      get(this: HTMLElement) {
        const parent = this.parentElement;
        return parent === null ? 0 : Array.from(parent.children).indexOf(this) * 100;
      },
    });
  }

  /** Records what is written to a slot's `style.translate`, which jsdom keeps as a plain property. */
  function watch(slot: HTMLElement, writes: string[]): void {
    let held = "";
    Object.defineProperty(slot.style, "translate", {
      configurable: true,
      get: () => held,
      set: (value: string) => {
        writes.push(value);
        held = value;
      },
    });
  }

  it("#3347 a card that leaves springs the card after it from where it was, then lets go", () => {
    layout();
    const { rerender, getByTestId } = render(<Fan ids={["a", "b", "c"]} />);
    const slot = (id: string): HTMLElement => getByTestId("fan").querySelector<HTMLElement>(`[data-slot="${id}"]`) as HTMLElement;
    const aWrites: string[] = [];
    const cWrites: string[] = [];
    watch(slot("a"), aWrites);
    watch(slot("c"), cWrites);
    act(() => {
      rerender(<Fan ids={["a", "c"]} />);
    });
    // c was at 200 and is now at 100: it starts 100px to the right of its new place, then is released.
    expect(cWrites).toEqual(["100px 0", ""]);
    expect(aWrites).toEqual([]);
  });

  it("#3347 a render that moves nothing writes nothing", () => {
    layout();
    const { rerender, getByTestId } = render(<Fan ids={["a", "b"]} />);
    const writes: string[] = [];
    for (const element of Array.from(getByTestId("fan").children) as HTMLElement[]) watch(element, writes);
    act(() => {
      rerender(<Fan ids={["a", "b"]} />);
    });
    expect(writes).toEqual([]);
  });

  it("#3347 a card that arrives has no old place, and the cards it pushes aside spring from theirs", () => {
    layout();
    const { rerender, getByTestId } = render(<Fan ids={["a", "b"]} />);
    const slot = (id: string): HTMLElement => getByTestId("fan").querySelector<HTMLElement>(`[data-slot="${id}"]`) as HTMLElement;
    const bWrites: string[] = [];
    watch(slot("b"), bWrites);
    act(() => {
      rerender(<Fan ids={["a", "new", "b"]} />);
    });
    expect(bWrites).toEqual(["-100px 0", ""]);
    const newWrites: string[] = [];
    watch(slot("new"), newWrites);
    expect(newWrites).toEqual([]);
  });

  /** Counts `offsetLeft` reads, laid out as `layout` lays it. */
  function countReads(): { reads: number } {
    const counter = { reads: 0 };
    Object.defineProperty(HTMLElement.prototype, "offsetLeft", {
      configurable: true,
      get(this: HTMLElement) {
        counter.reads += 1;
        const parent = this.parentElement;
        return parent === null ? 0 : Array.from(parent.children).indexOf(this) * 100;
      },
    });
    return counter;
  }

  it("#8397 a re-render with the same hand reads no slot's place", () => {
    const counter = countReads();
    const { rerender } = render(<Fan ids={["a", "b", "c"]} />);
    expect(counter.reads).toBe(3);
    counter.reads = 0;
    act(() => {
      rerender(<Fan ids={["a", "b", "c"]} />);
    });
    act(() => {
      rerender(<Fan ids={[..."abc"]} />);
    });
    expect(counter.reads).toBe(0);
  });

  it("#8397 a card leaving after renders that read nothing still springs the rest from their places", () => {
    const counter = countReads();
    const { rerender, getByTestId } = render(<Fan ids={["a", "b", "c"]} />);
    act(() => {
      rerender(<Fan ids={["a", "b", "c"]} />);
    });
    const slot = (id: string): HTMLElement => getByTestId("fan").querySelector<HTMLElement>(`[data-slot="${id}"]`) as HTMLElement;
    const cWrites: string[] = [];
    watch(slot("c"), cWrites);
    counter.reads = 0;
    act(() => {
      rerender(<Fan ids={["a", "c"]} />);
    });
    expect(counter.reads).toBe(2);
    expect(cWrites).toEqual(["100px 0", ""]);
  });

  /** A spring as the browser lists it: a `translate` transition, or another property's, ending at `endTime`. */
  type FakeAnimation = {
    transitionProperty: string;
    playState: AnimationPlayState;
    finish: () => void;
    effect: { getComputedTiming: () => { endTime: number } };
  };

  function fakeAnimation(transitionProperty: string, playState: AnimationPlayState, endTime: number): FakeAnimation {
    const animation: FakeAnimation = {
      transitionProperty,
      playState,
      finish: vi.fn(() => {
        animation.playState = "finished";
      }),
      effect: { getComputedTiming: () => ({ endTime }) },
    };
    return animation;
  }

  /** `slot` lists `animations` as its own, as a browser lists the transitions its style started. */
  function animate(slot: HTMLElement, animations: FakeAnimation[]): void {
    Object.defineProperty(slot, "getAnimations", { configurable: true, value: () => animations });
  }

  /** Mounts a fan of a, b and c and returns its slot by id. */
  function mountFan(): { rerender: (ui: ReactElement) => void; unmount: () => void; slot: (id: string) => HTMLElement } {
    layout();
    const { rerender, unmount, getByTestId } = render(<Fan ids={["a", "b", "c"]} />);
    const slot = (id: string): HTMLElement => getByTestId("fan").querySelector<HTMLElement>(`[data-slot="${id}"]`) as HTMLElement;
    return { rerender, unmount, slot };
  }

  it("#8546 a spring still in flight past its end and HAND_SPRING_GRACE_MS is ended on a timer, with no frame drawn", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const spring = fakeAnimation("translate", "running", 250);
      const tilt = fakeAnimation("transform", "running", 150);
      animate(slot("c"), [spring, tilt]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS - 1);
      });
      expect(spring.finish).not.toHaveBeenCalled();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(spring.finish).toHaveBeenCalledTimes(1);
      expect(tilt.finish).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8546 a spring the browser ended on its own is left as it is", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const spring = fakeAnimation("translate", "running", 250);
      animate(slot("c"), [spring]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      spring.playState = "finished";
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS);
      });
      expect(spring.finish).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8546 a spring set off before the next change of the hand is still ended on time", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const spring = fakeAnimation("translate", "running", 250);
      animate(slot("c"), [spring]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      act(() => {
        rerender(<Fan ids={["a", "c", "d"]} />);
      });
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS);
      });
      expect(spring.finish).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8546 a hand that goes takes its timers with it", () => {
    vi.useFakeTimers();
    try {
      const { rerender, unmount, slot } = mountFan();
      const spring = fakeAnimation("translate", "running", 250);
      animate(slot("c"), [spring]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      expect(vi.getTimerCount()).toBe(1);
      unmount();
      expect(vi.getTimerCount()).toBe(0);
      expect(spring.finish).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8662 a hand whose card springs wears HAND_SPRINGING_MARK until the spring's timer finds every card at its place", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const fan = slot("a").parentElement as HTMLElement;
      const spring = fakeAnimation("translate", "running", 250);
      animate(slot("c"), [spring]);
      expect(fan).not.toHaveAttribute(HAND_SPRINGING_MARK);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      expect(fan).toHaveAttribute(HAND_SPRINGING_MARK);
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS - 1);
      });
      expect(fan).toHaveAttribute(HAND_SPRINGING_MARK);
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(fan).not.toHaveAttribute(HAND_SPRINGING_MARK);
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8662 a card still away from its place when the timer ends its spring keeps the hand marked", () => {
    vi.useFakeTimers();
    const computed = window.getComputedStyle.bind(window);
    const styles = vi.spyOn(window, "getComputedStyle");
    try {
      const { rerender, slot } = mountFan();
      const fan = slot("a").parentElement as HTMLElement;
      animate(slot("c"), [fakeAnimation("translate", "running", 250)]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      // The browser drew the spring's end, yet the card still stands 44px out (a spring no frame and no `finish` moved).
      const away = slot("c");
      styles.mockImplementation((element, pseudo) => {
        const style = computed(element, pseudo);
        if (element !== away) return style;
        const moved = Object.create(style) as CSSStyleDeclaration;
        moved.getPropertyValue = (property: string): string => (property === "translate" ? "44px" : style.getPropertyValue(property));
        return moved;
      });
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS);
      });
      expect(fan).toHaveAttribute(HAND_SPRINGING_MARK);
    } finally {
      styles.mockRestore();
      vi.useRealTimers();
    }
  });

  it("#8662 the mark stays while a later change's spring is still in flight, and goes with the last timer", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const fan = slot("a").parentElement as HTMLElement;
      animate(slot("c"), [fakeAnimation("translate", "running", 250)]);
      act(() => {
        rerender(<Fan ids={["a", "c"]} />);
      });
      act(() => {
        vi.advanceTimersByTime(200);
      });
      // c moves again (a card arrives before it), with a longer spring of its own.
      animate(slot("c"), [fakeAnimation("translate", "running", 400)]);
      act(() => {
        rerender(<Fan ids={["a", "d", "c"]} />);
      });
      act(() => {
        vi.advanceTimersByTime(250 + HAND_SPRING_GRACE_MS - 200);
      });
      expect(fan).toHaveAttribute(HAND_SPRINGING_MARK);
      act(() => {
        vi.advanceTimersByTime(400);
      });
      expect(fan).not.toHaveAttribute(HAND_SPRINGING_MARK);
    } finally {
      vi.useRealTimers();
    }
  });

  it("#8662 a render that moves no card never marks the hand", () => {
    vi.useFakeTimers();
    try {
      const { rerender, slot } = mountFan();
      const fan = slot("a").parentElement as HTMLElement;
      act(() => {
        rerender(<Fan ids={["a", "b", "c", "d"]} />);
      });
      expect(fan).not.toHaveAttribute(HAND_SPRINGING_MARK);
      expect(vi.getTimerCount()).toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("#8662 board.css under HAND_SPRINGING_MARK", () => {
  it("#8662 keeps the hand inside a 390px phone while a card springs: the marked hand clips its sides and nothing else", () => {
    const css = readFileSync(join(HERE, "board.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const marked = rulePairs(css)
      .filter(([selector]) => selector.split(",").some((part) => part.includes(`[${HAND_SPRINGING_MARK}]`)))
      .map(([selector, body]) => [selector.trim(), body.replace(/\s+/g, " ").trim()]);
    expect(marked).toEqual([[`.hand[${HAND_SPRINGING_MARK}]`, "overflow-x: clip;"]]);
  });
});
