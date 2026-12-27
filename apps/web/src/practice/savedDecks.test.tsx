// R9486000 (#9486): the one loader of the saved decks the practice and Assault pickers offer.

import { cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DecksResponse } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { useSavedDecks } from "./savedDecks.ts";

const ACTIVE = { kind: "ready", token: "token-1", me: { profile: { status: "active" } } } as unknown as Account;

afterEach(cleanup);

describe("R9486000 the shared saved-deck loader", () => {
  it("R9486000 the shared loader carries each saved deck's portrait and looks", async () => {
    const load = vi.fn(() =>
      Promise.resolve({
        decks: [
          {
            id: "a",
            name: "Dressed",
            cards: ["core-001"],
            portrait: "gary",
            tableCosmetic: "table-neon-grid",
            cardBackCosmetic: "card-back-gold",
          },
          { id: "b", name: "Plain", cards: ["core-002"], portrait: null },
        ],
      } as unknown as DecksResponse),
    );
    const { result } = renderHook(() => useSavedDecks(ACTIVE, load));

    await waitFor(() => {
      expect(result.current.kind).toBe("ready");
    });
    expect(load).toHaveBeenCalledWith("token-1");
    const saved = result.current;
    if (saved.kind !== "ready") throw new Error("the decks did not load");
    expect(saved.decks[0]).toEqual({
      id: "a",
      name: "Dressed",
      cards: ["core-001"],
      portrait: "gary",
      cosmetics: { table: "table-neon-grid", field: null, cardBack: "card-back-gold" },
    });
    // A deck with no picks of its own has no `cosmetics` key.
    expect(saved.decks[1]).toEqual({ id: "b", name: "Plain", cards: ["core-002"], portrait: null });
    expect(saved.decks[1]).not.toHaveProperty("cosmetics");
  });
});
