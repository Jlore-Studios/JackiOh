// R10043000: which favorites count, what marking one does, and how a mark is saved: the settings hold the one pick, the
// server the list, and a refused save leaves the marks as they were.

import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { getFavorites, putFavorites } from "../net/api.ts";
import { readCosmetics, resetCosmeticsForTests, writeCosmetics } from "../cards/cosmetics.ts";
import { toggledFavorite, useFavorites, wornFavorites } from "./favorites.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getFavorites: vi.fn(), putFavorites: vi.fn() };
});

const FELT = "table-felt";
const TAVERN = "table-tavern";
const every = (): boolean => true;

beforeEach(() => {
  localStorage.clear();
  resetCosmeticsForTests();
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

describe("R10043000 an account's favorites", () => {
  it("R10043000 a kind's list counts only while its pick is in it, and an unowned one is left out", () => {
    const picks = { ...readCosmetics(), table: FELT };
    expect(wornFavorites("table", { table: [FELT, TAVERN] }, picks, every)).toEqual([TAVERN, FELT]);
    expect(wornFavorites("table", { table: [FELT, TAVERN] }, picks, (id) => id !== FELT)).toEqual([TAVERN]);
    expect(wornFavorites("table", { table: [TAVERN, "table-astral"] }, picks, every)).toEqual([FELT]);
    expect(wornFavorites("table", {}, picks, every)).toEqual([FELT]);
    expect(wornFavorites("portrait", { portrait: ["portrait-gary"] }, picks, every)).toEqual([]);
  });

  it("R10043000 the last playmat let go leaves the default, and the last hero none", () => {
    expect(toggledFavorite("table", [TAVERN], FELT)).toEqual([TAVERN, FELT]);
    expect(toggledFavorite("table", [FELT], FELT)).toEqual([TAVERN]);
    expect(toggledFavorite("portrait", ["portrait-gary"], "portrait-gary")).toEqual([]);
  });

  it("R10043000 several are saved as a list with the pick among them, and one alone empties it", async () => {
    vi.mocked(getFavorites).mockResolvedValue({ favorites: {} });
    vi.mocked(putFavorites).mockResolvedValue(undefined);
    const { result } = renderHook(() => useFavorites("token-1"));
    expect(result.current.lists).toBeNull();
    await waitFor(() => {
      expect(result.current.lists).toEqual({});
    });
    act(() => {
      result.current.wear("table", [FELT], readCosmetics());
    });
    expect(readCosmetics().table).toBe(FELT);
    expect(putFavorites).not.toHaveBeenCalled();

    act(() => {
      result.current.wear("table", [TAVERN, FELT], readCosmetics());
    });
    expect(readCosmetics().table).toBe(FELT);
    expect(result.current.lists).toEqual({ table: [TAVERN, FELT] });
    await waitFor(() => {
      expect(putFavorites).toHaveBeenLastCalledWith("token-1", "table", [TAVERN, FELT]);
    });

    act(() => {
      result.current.wear("table", [TAVERN], readCosmetics());
    });
    expect(readCosmetics().table).toBe(TAVERN);
    await waitFor(() => {
      expect(putFavorites).toHaveBeenLastCalledWith("token-1", "table", []);
    });
  });

  it("R10043000 a refused save says why and puts the marks back", async () => {
    vi.mocked(getFavorites).mockResolvedValue({ favorites: {} });
    vi.mocked(putFavorites).mockRejectedValue(new Error("you don't own that"));
    writeCosmetics({ table: FELT });
    const { result } = renderHook(() => useFavorites("token-1"));
    await waitFor(() => {
      expect(result.current.lists).toEqual({});
    });
    act(() => {
      result.current.wear("table", [TAVERN, FELT], readCosmetics());
    });
    await waitFor(() => {
      expect(result.current.refusal).toBe("you don't own that");
    });
    expect(wornFavorites("table", result.current.lists ?? {}, readCosmetics(), every)).toEqual([FELT]);
  });
});
