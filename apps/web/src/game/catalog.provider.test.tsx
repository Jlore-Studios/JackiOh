// #3633, #5873: the match's own cards keep one value while new views make and roll nothing new, so no card is
// drawn again for them; a view that does change them hands the new value down in the render that brings it.

import type { PlayerView } from "@jackioh/shared";
import { render } from "@testing-library/react";
import { useContext, type ReactElement } from "react";
import { describe, expect, it } from "vitest";

import { baseView } from "../test/fixtures.ts";
import { MatchCardsContext, MatchCardsProvider, type MatchCards } from "./catalog.ts";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

describe("#3633 MatchCardsProvider", () => {
  it("keeps its value across a fresh view that makes nothing new", () => {
    const seen: MatchCards[] = [];
    function Reader(): ReactElement | null {
      seen.push(useContext(MatchCardsContext));
      return null;
    }
    const tree = (view: PlayerView): ReactElement => (
      <MatchCardsProvider view={view}>
        <Reader />
      </MatchCardsProvider>
    );
    const view = baseView();
    const { rerender } = render(tree(view));
    rerender(tree(clone(view)));
    expect(seen.length).toBeGreaterThan(1);
    for (const value of seen) expect(value).toBe(seen[0]);
  });
});
