import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CounterBadge } from "./CounterBadge.tsx";

afterEach(cleanup);

describe("CounterBadge", () => {
  it("#10678 a counter badge draws the markup each site drew by hand", () => {
    const html = (badge: Parameters<typeof render>[0]): string => render(badge).container.innerHTML;

    expect(html(<CounterBadge counter="burn" note="Burn Counters">5</CounterBadge>)).toBe(
      '<span class="counter counter-burn" data-counter="burn" title="Burn Counters" data-tap-note="true">5</span>',
    );
    expect(
      html(
        <CounterBadge counter="grade" note="Grade C" data-grade={3} data-grade-letter="C">
          C
        </CounterBadge>,
      ),
    ).toBe(
      '<span class="counter counter-grade" data-counter="grade" data-grade="3" data-grade-letter="C" title="Grade C" data-tap-note="true">C</span>',
    );
    expect(
      html(
        <CounterBadge counter="plague" note="Plague Counters" aria-hidden="true">
          3
        </CounterBadge>,
      ),
    ).toBe(
      '<span class="counter counter-plague" data-counter="plague" title="Plague Counters" aria-hidden="true" data-tap-note="true">3</span>',
    );
  });
});
