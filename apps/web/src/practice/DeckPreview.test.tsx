// The practice deck preview's card list (practice/DeckPreview.tsx): it lists the deck from the page's
// catalog at once, with nothing to wait for (#6060).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { registeredCatalog } from "@jackioh/engine";

import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { DeckPreview } from "./DeckPreview.tsx";
import { practiceTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("the deck preview's card list", () => {
  it("#6060 lists the deck from the catalog it is given, with no skeleton", () => {
    const defs = registeredCatalog();
    const id = Object.keys(defs)[0];
    expect(id).toBeDefined();
    if (id === undefined) return;

    render(<DeckPreview title="Test" identity="Test" cards={[id]} defs={defs} />);
    expect(screen.getByTestId(practiceTestid.deckCard(id))).toBeInTheDocument();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });
});
